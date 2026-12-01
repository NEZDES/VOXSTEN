//! Bounded, synchronous Compare Mode helper.
//!
//! Runs one user-owned audio file through explicitly selected, already-verified
//! file-transcription variants, sequentially, and reports typed timings.
//!
//! Invariants:
//! * no global model switch (`model_manager::write_selection` is never called),
//! * no network or LLM work,
//! * one variant is loaded, used and dropped before the next one starts, so at
//!   most one ASR+VAD session pair is resident,
//! * cancellation is delegated to the existing `FileProcessor` contract.

use std::fmt;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::domain::{TranscriptSegment, Transcription, TranscriptionKind, TranscriptionStatus};
use crate::gpu_runtime::{self, DeviceConfig};
use crate::model_manager::{ModelVariant, variant_ready};
use crate::pipeline::NativeFileProcessor;
use crate::queue::FileProcessor;
use crate::sidecar_asr;

/// What to compare. `variants` must be non-empty; call `verified_variants`
/// first when the UI only knows the model directory.
pub struct CompareRequest<'a> {
    pub model_dir: &'a Path,
    pub audio_path: &'a Path,
    pub variants: &'a [ModelVariant],
    /// Optional human reference transcript for WER/CER scoring.
    pub reference_text: Option<&'a str>,
}

/// One model's measured pass over the shared audio file.
#[derive(Clone, Debug, serde::Serialize)]
pub struct ModelRun {
    pub variant_id: &'static str,
    pub backend: String,
    pub provider: String,
    pub device_name: String,
    pub fallback_reason: Option<String>,
    pub peak_vram_mb: Option<u64>,
    pub gpu_nodes: usize,
    pub cpu_nodes: usize,
    /// Wall time spent loading the model/session.
    pub load_seconds: f64,
    /// Wall time spent transcribing.
    pub process_seconds: f64,
    /// Decoded audio duration reported by the processor.
    pub audio_seconds: f64,
    /// `process_seconds / audio_seconds`; `None` when the file decoded to zero.
    pub real_time_factor: Option<f64>,
    pub segment_count: usize,
    /// Segments joined with single spaces; suitable for display or WER.
    pub transcript: String,
    pub word_error_rate: Option<f64>,
    pub character_error_rate: Option<f64>,
    pub scoring_skipped: bool,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct CompareReport {
    pub audio_seconds: f64,
    pub elapsed_seconds: f64,
    pub runs: Vec<ModelRun>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CompareError {
    NoVariants,
    AudioMissing(String),
    /// The variant's artifacts are not installed/verified; nothing was loaded.
    VariantNotReady(&'static str),
    /// Cancelled before or during the run (an unreadable cancel flag counts as
    /// cancellation so a stuck caller can still stop the loop).
    Cancelled,
    Load {
        variant: &'static str,
        message: String,
    },
    Process {
        variant: &'static str,
        message: String,
    },
}

impl fmt::Display for CompareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoVariants => write!(f, "compare needs at least one model variant"),
            Self::AudioMissing(path) => write!(f, "compare audio is missing: {path}"),
            Self::VariantNotReady(variant) => {
                write!(f, "model variant {variant} is not verified")
            }
            Self::Cancelled => write!(f, "comparison cancelled"),
            Self::Load { variant, message } => {
                write!(f, "failed to load {variant}: {message}")
            }
            Self::Process { variant, message } => {
                write!(f, "failed to transcribe with {variant}: {message}")
            }
        }
    }
}

impl std::error::Error for CompareError {}

/// Verified variants for `model_dir`, in stable `ModelVariant::ALL` order.
/// Hashing artifacts happens here, not inside the timed load.
pub fn verified_variants(model_dir: &Path) -> Vec<ModelVariant> {
    ModelVariant::ALL
        .into_iter()
        .filter(|variant| variant_ready(model_dir, *variant))
        .collect()
}

/// Run every requested variant over `audio_path`, one after another.
pub fn compare(
    request: &CompareRequest<'_>,
    is_cancelled: &dyn Fn() -> Result<bool, String>,
) -> Result<CompareReport, CompareError> {
    compare_with_runtime(request, DeviceConfig::default(), None, is_cancelled)
}

pub fn compare_with_runtime(
    request: &CompareRequest<'_>,
    device_config: DeviceConfig,
    app_data_dir: Option<&Path>,
    is_cancelled: &dyn Fn() -> Result<bool, String>,
) -> Result<CompareReport, CompareError> {
    if request.variants.is_empty() {
        return Err(CompareError::NoVariants);
    }
    if !request.audio_path.is_file() {
        return Err(CompareError::AudioMissing(
            request.audio_path.display().to_string(),
        ));
    }
    let started = Instant::now();
    check_cancel(is_cancelled)?;
    for variant in request.variants {
        check_cancel(is_cancelled)?;
        if variant.is_sidecar_rnnt() {
            let ready = app_data_dir.is_some_and(sidecar_asr::is_sidecar_installed);
            if !ready {
                return Err(CompareError::VariantNotReady(variant.id()));
            }
        } else if !variant_ready(request.model_dir, *variant) {
            return Err(CompareError::VariantNotReady(variant.id()));
        }
    }

    let cuda_dir = app_data_dir.map(gpu_runtime::cuda_runtime_dir);
    let mut runs = Vec::with_capacity(request.variants.len());
    for variant in request.variants {
        check_cancel(is_cancelled)?;
        let job = comparison_job(request.audio_path, *variant);

        let (
            backend,
            provider,
            device_name,
            fallback_reason,
            peak_vram_mb,
            gpu_nodes,
            cpu_nodes,
            load_seconds,
            process_seconds,
            audio_seconds,
            segment_count,
            transcript,
        ) = if variant.is_sidecar_rnnt() {
            let data_dir = app_data_dir.ok_or(CompareError::VariantNotReady(variant.id()))?;
            let sidecar_model = variant
                .sidecar_model_name()
                .ok_or(CompareError::VariantNotReady(variant.id()))?;
            let duration_hint = probe_audio_duration(request.audio_path).unwrap_or(1.0);
            let res = sidecar_asr::transcribe_with_sidecar(
                &job.id,
                data_dir,
                Some(request.model_dir),
                sidecar_model,
                None,
                request.audio_path,
                duration_hint,
                &device_config,
            )
            .map_err(|error| CompareError::Process {
                variant: variant.id(),
                message: format!("{error:#}"),
            })?;
            sidecar_asr::unload_sidecar();
            (
                "onnx-asr-sidecar".to_string(),
                res.provider.clone(),
                gpu_runtime::nvidia_smi_gpus(cuda_dir.as_deref())
                    .into_iter()
                    .next()
                    .filter(|_| res.provider != "CPUExecutionProvider")
                    .map(|g| g.name)
                    .unwrap_or_else(|| "CPU".to_string()),
                None,
                gpu_runtime::current_vram_used_mb(),
                0,
                0,
                res.cold_load_ms as f64 / 1000.0,
                res.process_ms as f64 / 1000.0,
                duration_hint,
                res.segments.len(),
                res.text,
            )
        } else {
            let load_started = Instant::now();
            let mut processor = NativeFileProcessor::load_variant_with_config(
                request.model_dir,
                *variant,
                device_config.clone(),
                cuda_dir.as_deref(),
                None,
            )
            .map_err(|error| CompareError::Load {
                variant: variant.id(),
                message: format!("{error:#}"),
            })?;
            let load_seconds = load_started.elapsed().as_secs_f64();

            check_cancel(is_cancelled)?;
            let mut transcript = String::new();
            let mut segment_count = 0usize;
            let mut set_total = |_total: usize| Ok(());
            let mut emit = |segment: TranscriptSegment| {
                segment_count += 1;
                if !segment.text.is_empty() {
                    if !transcript.is_empty() {
                        transcript.push(' ');
                    }
                    transcript.push_str(&segment.text);
                }
                Ok(())
            };

            let process_started = Instant::now();
            let audio_seconds = processor
                .process(&job, &mut set_total, &mut emit, is_cancelled)
                .map_err(|message| {
                    if cancelled(is_cancelled) {
                        CompareError::Cancelled
                    } else {
                        CompareError::Process {
                            variant: variant.id(),
                            message,
                        }
                    }
                })?;
            let process_seconds = process_started.elapsed().as_secs_f64();
            let telemetry = processor.take_last_telemetry();
            let provider = telemetry
                .as_ref()
                .map(|t| t.provider.clone())
                .unwrap_or_else(|| processor.provider().to_string());
            let device_name = telemetry
                .as_ref()
                .map(|t| t.device_name.clone())
                .unwrap_or_else(|| processor.device_name().to_string());
            let fallback_reason = telemetry
                .as_ref()
                .and_then(|t| t.fallback_reason.clone())
                .or_else(|| processor.fallback_reason().map(str::to_string));
            let peak_vram_mb = telemetry.as_ref().and_then(|t| t.peak_vram_mb);
            let gpu_nodes = telemetry.as_ref().map_or(0, |t| t.gpu_nodes);
            let cpu_nodes = telemetry.as_ref().map_or(0, |t| t.cpu_nodes);
            // Drop the sessions before the next variant is loaded.
            drop(processor);
            (
                "native-ort".to_string(),
                provider,
                device_name,
                fallback_reason,
                peak_vram_mb,
                gpu_nodes,
                cpu_nodes,
                load_seconds,
                process_seconds,
                audio_seconds,
                segment_count,
                transcript,
            )
        };

        let reference = request.reference_text.filter(|reference| {
            // Bound quadratic edit-distance work on user-supplied long text.
            !normalized_words(reference).is_empty()
                && reference.len().saturating_mul(transcript.len()) <= 40_000_000
        });
        check_cancel(is_cancelled)?;
        runs.push(ModelRun {
            variant_id: variant.id(),
            backend,
            provider,
            device_name,
            fallback_reason,
            peak_vram_mb,
            gpu_nodes,
            cpu_nodes,
            load_seconds,
            process_seconds,
            audio_seconds,
            real_time_factor: real_time_factor(process_seconds, audio_seconds),
            segment_count,
            word_error_rate: reference.map(|r| word_error_rate(r, &transcript)),
            character_error_rate: reference.map(|r| character_error_rate(r, &transcript)),
            scoring_skipped: request.reference_text.is_some() && reference.is_none(),
            transcript,
        });
    }

    check_cancel(is_cancelled)?;
    let audio_seconds = runs.first().map_or(0.0, |run| run.audio_seconds);
    Ok(CompareReport {
        audio_seconds,
        elapsed_seconds: started.elapsed().as_secs_f64(),
        runs,
    })
}

fn probe_audio_duration(audio_path: &Path) -> Option<f64> {
    let source = crate::streaming::open_audio_blocks(audio_path).ok()?;
    let rate = source.sample_rate() as f64;
    let frames = source.total_frames_hint()? as f64;
    (rate > 0.0 && frames > 0.0).then_some(frames / rate)
}

fn check_cancel(is_cancelled: &dyn Fn() -> Result<bool, String>) -> Result<(), CompareError> {
    if cancelled(is_cancelled) {
        Err(CompareError::Cancelled)
    } else {
        Ok(())
    }
}

fn cancelled(is_cancelled: &dyn Fn() -> Result<bool, String>) -> bool {
    !matches!(is_cancelled(), Ok(false))
}

fn comparison_job(audio_path: &Path, variant: ModelVariant) -> Transcription {
    let metadata = std::fs::metadata(audio_path).ok();
    Transcription {
        id: format!("compare-{}", variant.id()),
        kind: TranscriptionKind::File,
        source_filename: audio_path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        source_path: audio_path.to_string_lossy().into_owned(),
        source_size_bytes: metadata.as_ref().map_or(0, |meta| meta.len()),
        source_modified_ms: metadata
            .and_then(|meta| meta.modified().ok())
            .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |elapsed| elapsed.as_millis() as i64),
        created_ms: now_ms(),
        started_ms: None,
        completed_ms: None,
        status: TranscriptionStatus::Transcribing,
        duration_seconds: None,
        model_version: variant.id().to_string(),
        error: None,
        audio_path: None,
        completed_chunks: 0,
        total_chunks: None,
        queue_visible: false,
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}

fn real_time_factor(process_seconds: f64, audio_seconds: f64) -> Option<f64> {
    (audio_seconds > 0.0 && process_seconds.is_finite()).then(|| process_seconds / audio_seconds)
}

/// Lowercase word tokens; punctuation and symbols separate words.
pub fn normalized_words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_owned)
        .collect()
}

fn normalized_chars(text: &str) -> Vec<char> {
    text.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Levenshtein WER against whitespace-free reference tokens.
/// An empty reference scores 0.0 for an empty hypothesis and 1.0 otherwise.
pub fn word_error_rate(reference: &str, hypothesis: &str) -> f64 {
    let reference = normalized_words(reference);
    let hypothesis = normalized_words(hypothesis);
    if reference.is_empty() {
        return if hypothesis.is_empty() { 0.0 } else { 1.0 };
    }
    edit_distance(&reference, &hypothesis) as f64 / reference.len() as f64
}

/// Character-level CER over alphanumeric characters, case and punctuation
/// ignored, with the same empty-reference convention as `word_error_rate`.
pub fn character_error_rate(reference: &str, hypothesis: &str) -> f64 {
    let reference = normalized_chars(reference);
    let hypothesis = normalized_chars(hypothesis);
    if reference.is_empty() {
        return if hypothesis.is_empty() { 0.0 } else { 1.0 };
    }
    edit_distance(&reference, &hypothesis) as f64 / reference.len() as f64
}

fn edit_distance<T: PartialEq>(source: &[T], target: &[T]) -> usize {
    let mut previous: Vec<usize> = (0..=target.len()).collect();
    let mut current = vec![0usize; target.len() + 1];
    for (source_index, source_item) in source.iter().enumerate() {
        current[0] = source_index + 1;
        for (target_index, target_item) in target.iter().enumerate() {
            let substitution = previous[target_index] + usize::from(source_item != target_item);
            let insertion = current[target_index] + 1;
            let deletion = previous[target_index + 1] + 1;
            current[target_index + 1] = substitution.min(insertion).min(deletion);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[target.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn scratch_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("gigaam-asr-compare-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn word_error_rate_matches_substitutions() {
        assert_eq!(word_error_rate("привет мир", "привет мир"), 0.0);
        assert_eq!(word_error_rate("привет мир", "привет"), 0.5);
        assert_eq!(word_error_rate("a b c d", "a x c y"), 0.5);
    }

    #[test]
    fn word_error_rate_empty_reference_convention() {
        assert_eq!(word_error_rate("", ""), 0.0);
        assert_eq!(word_error_rate("   ", ""), 0.0);
        assert_eq!(word_error_rate("", "лишнее"), 1.0);
    }

    #[test]
    fn character_error_rate_ignores_case_and_punctuation() {
        assert_eq!(character_error_rate("Привет, мир!", "привет мир"), 0.0);
        assert_eq!(character_error_rate("abcd", "abxd"), 0.25);
    }

    #[test]
    fn real_time_factor_requires_positive_audio() {
        assert_eq!(real_time_factor(2.0, 4.0), Some(0.5));
        assert_eq!(real_time_factor(2.0, 0.0), None);
    }

    #[test]
    fn compare_rejects_empty_variant_list() {
        let dir = scratch_dir("empty-variants");
        let audio = dir.join("a.wav");
        fs::write(&audio, b"x").unwrap();
        let error = compare(
            &CompareRequest {
                model_dir: &dir,
                audio_path: &audio,
                variants: &[],
                reference_text: None,
            },
            &|| Ok(false),
        )
        .err()
        .expect("empty variant list must fail");
        assert_eq!(error, CompareError::NoVariants);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn compare_rejects_missing_audio() {
        let dir = scratch_dir("missing-audio");
        let audio = dir.join("absent.wav");
        let error = compare(
            &CompareRequest {
                model_dir: &dir,
                audio_path: &audio,
                variants: &[ModelVariant::V3E2eCtcInt8],
                reference_text: None,
            },
            &|| Ok(false),
        )
        .err()
        .expect("missing audio must fail");
        assert!(matches!(error, CompareError::AudioMissing(path) if path.contains("absent.wav")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn compare_rejects_unverified_variant_before_loading() {
        let dir = scratch_dir("unverified");
        let audio = dir.join("a.wav");
        fs::write(&audio, b"x").unwrap();
        let error = compare(
            &CompareRequest {
                model_dir: &dir,
                audio_path: &audio,
                variants: &[ModelVariant::V3E2eCtcFp32],
                reference_text: Some("привет"),
            },
            &|| Ok(false),
        )
        .err()
        .expect("unverified variant must fail");
        assert_eq!(error, CompareError::VariantNotReady("v3_e2e_ctc.fp32"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn compare_honours_cancellation_before_loading() {
        let dir = scratch_dir("cancelled");
        let audio = dir.join("a.wav");
        fs::write(&audio, b"x").unwrap();
        let error = compare(
            &CompareRequest {
                model_dir: &dir,
                audio_path: &audio,
                variants: &[ModelVariant::V3E2eCtcInt8],
                reference_text: None,
            },
            &|| Ok(true),
        )
        .err()
        .expect("cancelled comparison must stop");
        assert_eq!(error, CompareError::Cancelled);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "requires pinned INT8, FP32, vocabulary and VAD weights"]
    fn compares_real_native_models_on_the_same_russian_fixture() {
        use crate::model_manager::{READY_MARKER, READY_MARKER_FP32};
        let project = Path::new(env!("CARGO_MANIFEST_DIR"));
        let source = std::env::var_os("GIGAAM_TEST_MODELS")
            .map(PathBuf::from)
            .unwrap_or_else(|| project.join("target/native-test-models"));
        let dir = scratch_dir("real-inference");
        struct Cleanup<'a>(&'a Path);
        impl Drop for Cleanup<'_> {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(self.0);
            }
        }
        let _cleanup = Cleanup(&dir);
        for name in [
            "v3_e2e_ctc.int8.onnx",
            "v3_e2e_ctc.onnx",
            "v3_e2e_ctc_vocab.txt",
            "silero_vad.onnx",
        ] {
            if fs::hard_link(source.join(name), dir.join(name)).is_err() {
                fs::copy(source.join(name), dir.join(name)).unwrap();
            }
        }
        for marker in [READY_MARKER, READY_MARKER_FP32] {
            fs::write(dir.join(marker), b"verified\n").unwrap();
        }
        let audio = project.join("../tests/fixtures/besarab-clean.wav");
        let compare_pair = [ModelVariant::V3E2eCtcInt8, ModelVariant::V3E2eCtcFp32];
        let report = compare(
            &CompareRequest {
                model_dir: &dir,
                audio_path: &audio,
                variants: &compare_pair,
                reference_text: None,
            },
            &|| Ok(false),
        )
        .unwrap();
        assert_eq!(report.runs.len(), 2);
        assert!(report.audio_seconds > 1.);
        eprintln!(
            "audio={:.3}s total={:.3}s",
            report.audio_seconds, report.elapsed_seconds
        );
        for (variant, run) in compare_pair.iter().zip(&report.runs) {
            assert_eq!(run.variant_id, variant.id());
            assert_eq!(run.audio_seconds, report.audio_seconds);
            assert!(run.transcript.to_lowercase().contains("меня зовут"));
            assert!(run.word_error_rate.is_none() && run.character_error_rate.is_none());
            eprintln!(
                "{} load={:.3}s processing={:.3}s rtf={:.3} segments={}",
                run.variant_id,
                run.load_seconds,
                run.process_seconds,
                run.real_time_factor.unwrap(),
                run.segment_count
            );
        }
        assert!(!dir.join("selected_variant").exists());
    }

    #[test]
    fn verified_variants_lists_nothing_for_empty_directory() {
        let dir = scratch_dir("verified-empty");
        assert!(verified_variants(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
