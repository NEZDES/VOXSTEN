#![cfg(windows)]

//! Ignored Windows acceptance/diagnostic test: the real `VoxstenService`
//! records the public Besarab fixture with **process loopback** while an
//! isolated renderer process (the crate's own WASAPI `AudioPlayer`, re-executed
//! from this test binary) plays it. Model switching A -> B -> A happens between
//! recordings, exactly as before.
//!
//! Why a separate renderer process: the first A leg previously used the
//! service's playback plus **system** loopback and archived a WAV whose 20 ms
//! log-RMS envelope matched the fixture only up to ~21 s; the 24-33 s region
//! had no stable match at the same offset. System loopback captures the whole
//! endpoint mix and cannot distinguish render loss from capture loss. This
//! test captures only the renderer's process tree and checks, against the
//! public fixture:
//! - the renderer reports actual playback completion (position/duration);
//! - the captured PCM spans the whole fixture (alignment + tail envelope);
//! - the archived WAV is 48 kHz mono and keeps every transcript anchor.
//!
//! Requirements, enforced by the test:
//! - `VOXSTEN_PROFILE_BASE` points at a disposable isolated profile base whose
//!   `data/software.nzds.voxsten/models` contains verified `v3_e2e_ctc.int8`
//!   and `v3_ctc.int8` generations (the prepared switch profile).
//! - `VOXSTEN_REQUIRE_ISOLATED_PROFILE=1` is set by the test itself; profile
//!   resolution therefore fails closed instead of touching a live profile.
//! - an audible default WASAPI render endpoint (process loopback captures the
//!   renderer, not the microphone).
//! - the prepared profile keeps audio archives; frame/envelope verification
//!   needs the decoded `system-*.wav`.
//!
//! Run (PowerShell):
//! ```text
//! $env:VOXSTEN_PROFILE_BASE='F:\Dev\iris-builds\voxsten-harvest-qa-33db669\switch-profile'
//! $env:VOXSTEN_REQUIRE_ISOLATED_PROFILE='1'
//! cargo test --manifest-path src-tauri\Cargo.toml --test windows_live_model_switch -- --ignored --nocapture --test-threads=1
//! ```
//!
//! Bounded diagnosis of the first leg only (no A -> B -> A claim):
//! ```text
//! $env:VOXSTEN_SWITCH_LEGS='first-only'
//! ```

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gigaam_desktop_lib::{
    capture_target::CaptureIdentity,
    domain::{
        SourceTrack, TranscriptSegment, Transcription, TranscriptionKind, TranscriptionStatus,
    },
    live::{ArchiveFormat, LiveSource, LiveStatus},
    model_manager::{ModelVariant, variant_ready},
    playback::AudioPlayer,
    profile_identity::{CURRENT_ID, ResolvedProfile, resolve_profile},
    service::{NoopSink, VoxstenService},
};
use serde_json::{Value, json};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

const VARIANT_A: &str = "v3_e2e_ctc.int8";
const VARIANT_B: &str = "v3_ctc.int8";
const ANCHORS: [&str; 3] = ["меня зовут", "журналистика", "науку и технологии"];
const MODEL_READY_TIMEOUT: Duration = Duration::from_secs(240);
const PLAYBACK_TIMEOUT: Duration = Duration::from_secs(120);
const TRANSCRIPT_TIMEOUT: Duration = Duration::from_secs(120);
const FINALIZE_TIMEOUT: Duration = Duration::from_secs(180);
const CAPTURE_READY_TIMEOUT: Duration = Duration::from_secs(30);
const AUDIO_ARRIVAL_TIMEOUT: Duration = Duration::from_secs(20);

/// Child-process contract. The parent re-executes this test binary with
/// `--exact render_fixture_child --ignored` and these environment variables.
const RENDER_CHILD_TEST: &str = "render_fixture_child";
const ENV_RENDER_FIXTURE: &str = "VOXSTEN_RENDER_FIXTURE";
const ENV_RENDER_REPORT: &str = "VOXSTEN_RENDER_REPORT";
const ENV_RENDER_READY: &str = "VOXSTEN_RENDER_READY";
const ENV_RENDER_GO: &str = "VOXSTEN_RENDER_GO";
const ENV_RENDER_HOLD_MS: &str = "VOXSTEN_RENDER_HOLD_MS";

/// After EOF the child stays alive so the process-loopback capture can drain
/// its tail; the parent stops the recording inside this window.
const RENDER_HOLD_MS: u64 = 20_000;
const CAPTURE_DRAIN: Duration = Duration::from_millis(1_500);
/// Envelope window; 20 ms is the measure used in the original mismatch report.
const ENVELOPE_MS: u32 = 20;

const ENV_LEGS: &str = "VOXSTEN_SWITCH_LEGS";

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

fn fixture_path() -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/besarab-clean.wav");
    let path = std::fs::canonicalize(&path).unwrap_or(path);
    assert!(
        path.is_file(),
        "public fixture is missing: {}",
        path.display()
    );
    path
}

fn fixture_geometry(path: &Path) -> (u32, u64) {
    let reader = hound::WavReader::open(path).expect("open public fixture");
    let spec = reader.spec();
    (spec.sample_rate, reader.duration() as u64)
}

/// Resolves only an explicitly supplied, disposable, isolated profile base.
/// `resolve_profile` itself rejects bases that overlap the live per-user
/// profile trees; the extra checks below pin the resolved tree to the base.
fn isolated_profile() -> ResolvedProfile {
    let base = std::env::var_os("VOXSTEN_PROFILE_BASE")
        .map(PathBuf::from)
        .expect("set VOXSTEN_PROFILE_BASE to the disposable QA profile base");
    assert!(
        base.is_absolute(),
        "VOXSTEN_PROFILE_BASE must be absolute: {}",
        base.display()
    );
    assert!(
        base.is_dir(),
        "VOXSTEN_PROFILE_BASE must be an existing prepared profile: {}",
        base.display()
    );

    // Fail closed even if the caller forgot the flag: without a required
    // isolated base the resolver would fall back to the real user profile.
    unsafe {
        std::env::set_var("VOXSTEN_PROFILE_BASE", &base);
        std::env::set_var("VOXSTEN_REQUIRE_ISOLATED_PROFILE", "1");
    }

    let profile = resolve_profile().expect("resolve isolated QA profile");
    assert!(profile.isolated, "QA profile must be isolated");
    assert!(
        profile.data_dir.starts_with(&base) && profile.models_dir.starts_with(&base),
        "resolved profile escaped the supplied base: {} / {}",
        profile.data_dir.display(),
        profile.models_dir.display()
    );
    for live_root in [dirs::data_dir(), dirs::data_local_dir()]
        .into_iter()
        .flatten()
    {
        let live = live_root.join(CURRENT_ID);
        assert!(
            !profile.data_dir.starts_with(&live) && !live.starts_with(&profile.data_dir),
            "QA profile overlaps the live user profile at {}",
            live.display()
        );
    }
    assert!(
        profile.models_dir.is_dir(),
        "prepared profile has no models directory: {}",
        profile.models_dir.display()
    );
    profile
}

fn assert_variants_installed(service: &VoxstenService) {
    let catalog: Value = service.list_asr_models();
    let variants = catalog["variants"]
        .as_array()
        .expect("model catalog variants");
    for id in [VARIANT_A, VARIANT_B] {
        let entry = variants
            .iter()
            .find(|variant| variant["id"] == id)
            .unwrap_or_else(|| panic!("catalog is missing {id}"));
        assert_eq!(
            entry["installed"].as_bool(),
            Some(true),
            "variant {id} is not installed in the prepared profile"
        );
    }
    let models_dir = service.model_directory();
    let models = Path::new(&models_dir);
    for id in [VARIANT_A, VARIANT_B] {
        let variant = ModelVariant::parse(id).expect("known variant id");
        assert!(
            variant_ready(models, variant),
            "variant {id} is not verified ready in {}",
            models.display()
        );
    }
}

fn history_ids(service: &VoxstenService) -> HashSet<String> {
    service
        .list_history()
        .expect("list history")
        .into_iter()
        .map(|item| item.id)
        .collect()
}

fn find_session(service: &VoxstenService, id: &str) -> Option<Transcription> {
    service
        .list_history()
        .expect("list history")
        .into_iter()
        .find(|item| item.id == id)
}

fn wait_for_new_session(
    service: &VoxstenService,
    before: &HashSet<String>,
    variant: &str,
) -> Transcription {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let created: Vec<Transcription> = service
            .list_history()
            .expect("list history")
            .into_iter()
            .filter(|item| !before.contains(&item.id))
            .collect();
        if created.len() == 1 {
            let session = created.into_iter().next().unwrap();
            assert_eq!(session.kind, TranscriptionKind::Live);
            assert_eq!(
                session.model_version, variant,
                "live session was pinned to the wrong model variant"
            );
            return session;
        }
        assert!(
            Instant::now() < deadline,
            "expected exactly one new live session, found {}",
            created.len()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Process-loopback capture never spawns the microphone thread, so its state
/// stays at the initial placeholder and no capture format is ever negotiated.
/// The system side must be the application loopback client, not the endpoint
/// mix.
fn assert_process_only(status: &LiveStatus, leg: &str) {
    assert!(
        matches!(status.source, LiveSource::Application),
        "{leg}: expected an Application live source, got {:?}",
        status.source
    );
    assert!(
        status.mic_format.is_empty(),
        "{leg}: process-only recording negotiated a microphone format: {:?}",
        status.mic_format
    );
    assert!(
        matches!(status.microphone_capture_state.as_str(), "" | "starting"),
        "{leg}: process-only recording advanced the microphone capture state to {:?}",
        status.microphone_capture_state
    );
    assert!(
        status.sys_format.contains("application"),
        "{leg}: system side is not the application loopback client: {:?}",
        status.sys_format
    );
}

fn wait_model_ready(service: &VoxstenService, session_id: &str, leg: &str) {
    let deadline = Instant::now() + MODEL_READY_TIMEOUT;
    loop {
        let status = service
            .live_status()
            .expect("live status must exist while recording");
        if let Some(error) = status.error {
            panic!("{leg}: model load failed for {session_id}: {error}");
        }
        if status.model_ready {
            assert_process_only(&status, leg);
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{leg}: model_ready never became true for {session_id} (state: {status:?})"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Rejects a model change while capture is active and proves the rejection
/// did not move the selected variant or the session's pinned model.
fn reject_midrecord_switch(service: &VoxstenService, from: &str, to: &str, session_id: &str) {
    let error = service
        .select_asr_model(to)
        .expect_err("changing the ASR model during a recording must be rejected");
    assert!(
        error.message.contains("Stop the active recording"),
        "unexpected mid-record rejection: {error:?}"
    );
    let catalog: Value = service.list_asr_models();
    assert_eq!(catalog["selected"].as_str(), Some(from));
    let session = find_session(service, session_id).expect("session still listed");
    assert_eq!(session.model_version, from);
}

/// Wait until the application loopback client is actually collecting. Audio
/// level is still zero here: the renderer waits for the GO marker.
fn wait_capture_ready(service: &VoxstenService, leg: &str) {
    let deadline = Instant::now() + CAPTURE_READY_TIMEOUT;
    loop {
        let status = service
            .live_status()
            .expect("live status must exist while recording");
        if let Some(error) = status.error {
            panic!("{leg}: capture failed before audio arrived: {error}");
        }
        if status.system_capture_state == "capturing" {
            assert_process_only(&status, leg);
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{leg}: application loopback never reached capturing; state: {status:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn wait_system_audio(service: &VoxstenService, leg: &str) {
    let deadline = Instant::now() + AUDIO_ARRIVAL_TIMEOUT;
    loop {
        let status = service
            .live_status()
            .expect("live status must exist while recording");
        if let Some(error) = status.error {
            panic!("{leg}: capture failed before audio arrived: {error}");
        }
        if status.system_level > 0.001 && status.system_capture_state == "capturing" {
            assert_process_only(&status, leg);
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{leg}: no process-loopback audio was captured; is the default render endpoint audible? state: {status:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn wait_live_text(service: &VoxstenService, session_id: &str, leg: &str) {
    let deadline = Instant::now() + TRANSCRIPT_TIMEOUT;
    loop {
        let segments = service.get_segments(session_id).expect("live segments");
        if segments
            .iter()
            .any(|segment| !segment.text.trim().is_empty())
        {
            return;
        }
        let status = service
            .live_status()
            .expect("live status must exist while recording");
        if let Some(error) = status.error {
            panic!("{leg}: live transcription failed for {session_id}: {error}");
        }
        assert!(
            Instant::now() < deadline,
            "{leg}: the live model never produced text for {session_id}"
        );
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn wait_finalized(service: &VoxstenService, session_id: &str, leg: &str) -> Transcription {
    let deadline = Instant::now() + FINALIZE_TIMEOUT;
    loop {
        let session = find_session(service, session_id).expect("session must remain listed");
        match session.status {
            TranscriptionStatus::Completed => return session,
            TranscriptionStatus::Failed
            | TranscriptionStatus::Interrupted
            | TranscriptionStatus::Cancelled => {
                panic!("{leg}: live finalization failed: {session:?}")
            }
            _ => {}
        }
        assert!(
            Instant::now() < deadline,
            "{leg}: live finalization did not complete: {session:?}"
        );
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn normalized(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .collect()
}

fn assert_final_transcript(segments: &[TranscriptSegment], leg: &str) {
    assert!(!segments.is_empty(), "{leg}: no transcript segments");
    for segment in segments {
        assert_eq!(
            segment.source_track,
            SourceTrack::System,
            "{leg}: process-only recording produced a non-system segment"
        );
    }
    let joined = normalized(
        &segments
            .iter()
            .map(|segment| segment.text.as_str())
            .collect::<Vec<_>>()
            .join(" "),
    );
    for anchor in ANCHORS {
        assert!(
            joined.contains(&normalized(anchor)),
            "{leg}: missing transcript anchor {anchor:?} in {joined:?}"
        );
    }
}

/// The archive of a process-only session must contain only the system track:
/// the mic stream never opens, so no microphone file (or manifest entry) can
/// exist. Returns the archived system WAV for frame/envelope checks.
fn assert_process_only_archive(finalized: &Transcription, leg: &str) -> PathBuf {
    let audio = finalized.audio_path.as_deref().unwrap_or_else(|| {
        panic!("{leg}: prepared profile kept no audio archive; frame verification is impossible")
    });
    let audio = Path::new(audio);
    assert!(
        audio
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("system-")),
        "{leg}: process-only session archived a non-system track: {}",
        audio.display()
    );
    let directory = audio.parent().expect("archive has a parent directory");
    for entry in std::fs::read_dir(directory).expect("read archive directory") {
        let entry = entry.expect("archive directory entry");
        let name = entry.file_name();
        let name = name.to_string_lossy();
        assert!(
            !name.starts_with("microphone"),
            "{leg}: process-only session wrote a microphone archive: {}",
            entry.path().display()
        );
        if name.starts_with("tracks-") && name.ends_with(".json") {
            let manifest: Value = serde_json::from_str(
                &std::fs::read_to_string(entry.path()).expect("read track manifest"),
            )
            .expect("parse track manifest");
            for track in manifest.as_array().expect("track manifest is an array") {
                let file = track["file"].as_str().unwrap_or_default();
                assert!(
                    file.starts_with("system-"),
                    "{leg}: process-only track manifest lists a non-system track: {file:?}"
                );
            }
        }
    }
    audio.to_path_buf()
}

fn first_leg_only() -> bool {
    match std::env::var(ENV_LEGS) {
        Ok(value) => match value.trim().to_ascii_lowercase().as_str() {
            "first" | "first-only" | "a1" | "1" => true,
            "full" | "aba" | "a-b-a" | "all" => false,
            other => panic!("{ENV_LEGS} must be 'first-only' or 'full', got {other:?}"),
        },
        Err(_) => false,
    }
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The isolated renderer process plus its handshake files.
struct Renderer {
    child: Child,
    report: PathBuf,
    go: PathBuf,
    _scratch: Scratch,
}

impl Renderer {
    fn start(&self) {
        std::fs::write(&self.go, []).expect("signal renderer to start playback");
    }

    fn wait_exit(&mut self, timeout: Duration) -> std::process::ExitStatus {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = self.child.try_wait().expect("poll renderer process") {
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "isolated renderer did not exit within {timeout:?}"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn spawn_renderer(fixture: &Path) -> Renderer {
    let executable = std::env::current_exe().expect("current test executable");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let scratch = Scratch(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("isolated-render-{}-{stamp}", std::process::id())),
    );
    std::fs::create_dir_all(&scratch.0).expect("create renderer scratch directory");
    let report = scratch.0.join("render.json");
    let ready = scratch.0.join("ready");
    let go = scratch.0.join("go");
    let child = Command::new(executable)
        .args([
            "--exact",
            RENDER_CHILD_TEST,
            "--ignored",
            "--nocapture",
            "--quiet",
            "--test-threads=1",
        ])
        .env(ENV_RENDER_FIXTURE, fixture)
        .env(ENV_RENDER_REPORT, &report)
        .env(ENV_RENDER_READY, &ready)
        .env(ENV_RENDER_GO, &go)
        .env(ENV_RENDER_HOLD_MS, RENDER_HOLD_MS.to_string())
        .stdin(Stdio::null())
        .spawn()
        .expect("spawn isolated renderer process");
    let mut renderer = Renderer {
        child,
        report,
        go,
        _scratch: scratch,
    };
    let deadline = Instant::now() + Duration::from_secs(30);
    while !ready.is_file() {
        if let Some(status) = renderer.child.try_wait().expect("poll renderer process") {
            panic!("isolated renderer exited before opening the fixture: {status:?}");
        }
        assert!(
            Instant::now() < deadline,
            "isolated renderer never opened the fixture"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    renderer
}

fn renderer_identity(child: &Child) -> CaptureIdentity {
    let pid = Pid::from_u32(child.id());
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    let process = system.process(pid).expect("renderer process is visible");
    CaptureIdentity {
        pid: pid.as_u32(),
        started: process.start_time(),
        exe: process
            .exe()
            .expect("renderer executable path")
            .to_string_lossy()
            .into_owned(),
    }
}

fn wait_render_report(renderer: &mut Renderer, leg: &str) -> Value {
    let deadline = Instant::now() + PLAYBACK_TIMEOUT;
    while !renderer.report.is_file() {
        if let Some(status) = renderer.child.try_wait().expect("poll renderer process") {
            panic!("{leg}: isolated renderer exited ({status:?}) without a report");
        }
        assert!(
            Instant::now() < deadline,
            "{leg}: isolated renderer never reported playback completion"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let text = std::fs::read_to_string(&renderer.report).expect("read renderer report");
    serde_json::from_str(&text).expect("parse renderer report")
}

/// The renderer is the ground truth for "did the fixture actually finish
/// playing": position must reach the fixture duration and the frame count must
/// match the public fixture exactly.
fn assert_render_report(report: &Value, rate: u32, frames: u64, leg: &str) {
    if let Some(error) = report["error"].as_str() {
        panic!("{leg}: isolated renderer failed: {error}");
    }
    let expected_seconds = frames as f64 / f64::from(rate);
    let duration = report["duration_seconds"]
        .as_f64()
        .unwrap_or_else(|| panic!("{leg}: renderer report has no duration: {report}"));
    let position = report["position_seconds"]
        .as_f64()
        .unwrap_or_else(|| panic!("{leg}: renderer report has no position: {report}"));
    assert_eq!(
        report["fixture_frames"].as_u64(),
        Some(frames),
        "{leg}: renderer probed a different frame count than the public fixture"
    );
    assert!(
        (duration - expected_seconds).abs() < 0.05,
        "{leg}: renderer duration {duration} does not match fixture {expected_seconds}"
    );
    assert!(
        position + 0.05 >= duration,
        "{leg}: renderer stopped at {position}s of {duration}s; playback did not complete"
    );
    assert_eq!(
        report["playing"].as_bool(),
        Some(false),
        "{leg}: renderer still reports playing after completion"
    );
    let expected_capture = (frames as f64 * 48_000.0 / f64::from(rate)).round() as u64;
    assert_eq!(
        report["expected_capture_frames"].as_u64(),
        Some(expected_capture),
        "{leg}: renderer computed a different 48 kHz frame budget"
    );
    eprintln!(
        "{leg}: renderer pid={} rate={rate} frames={frames} duration={duration:.3}s position={position:.3}s expected_capture_frames={expected_capture}",
        report["pid"].as_u64().unwrap_or_default()
    );
}

fn read_wav_mono(path: &Path) -> (hound::WavSpec, Vec<f32>) {
    let mut reader =
        hound::WavReader::open(path).unwrap_or_else(|e| panic!("open {}: {e}", path.display()));
    let spec = reader.spec();
    let samples = match spec.sample_format {
        hound::SampleFormat::Int => {
            assert!(
                spec.bits_per_sample <= 16,
                "unsupported integer WAV width in {}",
                path.display()
            );
            let scale = (1_i32 << (spec.bits_per_sample.saturating_sub(1))) as f32;
            reader
                .samples::<i16>()
                .map(|sample| sample.expect("decode WAV sample") as f32 / scale)
                .collect()
        }
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .map(|sample| sample.expect("decode WAV sample"))
            .collect(),
    };
    (spec, samples)
}

/// 20 ms log-RMS envelope: the same measure that exposed the mismatch in the
/// service-playback/system-loopback archive.
fn log_rms_envelope(samples: &[f32], rate: u32) -> Vec<f64> {
    let window = (rate as usize * ENVELOPE_MS as usize / 1000).max(1);
    samples
        .chunks(window)
        .map(|chunk| {
            let energy: f64 = chunk.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
            let rms = (energy / chunk.len() as f64).sqrt();
            (rms + 1e-6).ln()
        })
        .collect()
}

fn correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n < 2 {
        return 0.0;
    }
    let a = &a[..n];
    let b = &b[..n];
    let mean_a = a.iter().sum::<f64>() / n as f64;
    let mean_b = b.iter().sum::<f64>() / n as f64;
    let mut covariance = 0.0;
    let mut variance_a = 0.0;
    let mut variance_b = 0.0;
    for (x, y) in a.iter().zip(b) {
        let dx = x - mean_a;
        let dy = y - mean_b;
        covariance += dx * dy;
        variance_a += dx * dx;
        variance_b += dy * dy;
    }
    if variance_a < 1e-12 || variance_b < 1e-12 {
        return 0.0;
    }
    covariance / (variance_a.sqrt() * variance_b.sqrt())
}

/// Best alignment of the fixture envelope inside the capture envelope.
fn best_lag(capture: &[f64], fixture: &[f64]) -> (usize, f64) {
    let max_lag = capture.len().saturating_sub(fixture.len());
    let mut best = (0usize, f64::NEG_INFINITY);
    for lag in 0..=max_lag {
        let score = correlation(&capture[lag..], fixture);
        if score > best.1 {
            best = (lag, score);
        }
    }
    best
}

/// Correlation of one source-time segment at a fixed capture lag.
fn segment_correlation(
    capture: &[f64],
    fixture: &[f64],
    lag: usize,
    start_s: f64,
    end_s: f64,
) -> f64 {
    let windows_per_second = 1000.0 / f64::from(ENVELOPE_MS);
    let start = (start_s * windows_per_second) as usize;
    let end = ((end_s * windows_per_second) as usize).min(fixture.len());
    if start >= end || lag + end > capture.len() {
        return f64::NEG_INFINITY;
    }
    correlation(&capture[lag + start..lag + end], &fixture[start..end])
}

/// Best lag for one source-time segment, independent of the global offset.
fn segment_best_lag(capture: &[f64], fixture: &[f64], start_s: f64, end_s: f64) -> (usize, f64) {
    let windows_per_second = 1000.0 / f64::from(ENVELOPE_MS);
    let start = (start_s * windows_per_second) as usize;
    let end = ((end_s * windows_per_second) as usize).min(fixture.len());
    if start >= end {
        return (0, f64::NEG_INFINITY);
    }
    let segment = &fixture[start..end];
    let max_lag = capture.len().saturating_sub(segment.len());
    let mut best = (0usize, f64::NEG_INFINITY);
    for lag in 0..=max_lag {
        let score = correlation(&capture[lag..], segment);
        if score > best.1 {
            best = (lag, score);
        }
    }
    best
}

/// Frame count and envelope checks against the public fixture. The alignment
/// check proves the captured PCM contains the whole fixture *after* the
/// detected offset; the late-segment correlation is the actual repro of the
/// 24-33 s mismatch.
fn assert_capture_matches_fixture(audio: &Path, fixture: &Path, leg: &str) {
    let (spec, captured) = read_wav_mono(audio);
    assert_eq!(spec.channels, 1, "{leg}: capture archive is not mono");
    assert_eq!(
        spec.sample_rate, 48_000,
        "{leg}: capture archive is not 48 kHz"
    );
    let (fixture_spec, fixture_samples) = read_wav_mono(fixture);
    let expected_capture = (fixture_samples.len() as f64 * 48_000.0
        / f64::from(fixture_spec.sample_rate))
    .round() as u64;
    assert!(
        captured.len() as u64 + 24_000 >= expected_capture,
        "{leg}: capture archive has {} frames, fixture needs {expected_capture}",
        captured.len()
    );

    let fixture_env = log_rms_envelope(&fixture_samples, fixture_spec.sample_rate);
    let capture_env = log_rms_envelope(&captured, spec.sample_rate);
    let (lag, full) = best_lag(&capture_env, &fixture_env);
    let offset_seconds = lag as f64 * f64::from(ENVELOPE_MS) / 1000.0;
    let early = segment_correlation(&capture_env, &fixture_env, lag, 3.0, 21.0);
    let late = segment_correlation(&capture_env, &fixture_env, lag, 24.0, 33.0);
    let early_best = segment_best_lag(&capture_env, &fixture_env, 3.0, 21.0);
    let late_best = segment_best_lag(&capture_env, &fixture_env, 24.0, 33.0);
    eprintln!(
        "{leg}: capture frames={} ({:.3}s) expected={expected_capture} offset={offset_seconds:.2}s \
         full_corr={full:.3} early_3_21={early:.3} late_24_33={late:.3} \
         early_best_lag={:.2}s/{:.3} late_best_lag={:.2}s/{:.3}",
        captured.len(),
        captured.len() as f64 / 48_000.0,
        early_best.0 as f64 * f64::from(ENVELOPE_MS) / 1000.0,
        early_best.1,
        late_best.0 as f64 * f64::from(ENVELOPE_MS) / 1000.0,
        late_best.1,
    );

    assert!(
        full >= 0.85,
        "{leg}: capture does not track the fixture (corr {full:.3})"
    );
    assert!(
        early >= 0.85,
        "{leg}: fixture 3-21 s does not match the capture at offset {offset_seconds:.2}s (corr {early:.3})"
    );
    assert!(
        late >= 0.80,
        "{leg}: fixture 24-33 s does not match the capture at offset {offset_seconds:.2}s (corr {late:.3}); \
         this reproduces the tail mismatch and points at the renderer/capture path, not the transcript"
    );
}

fn run_leg(
    service: &VoxstenService,
    fixture: &Path,
    rate: u32,
    frames: u64,
    leg: &str,
    variant: &str,
    runtime: &tokio::runtime::Runtime,
) -> String {
    let before = history_ids(service);

    service
        .select_asr_model(variant)
        .unwrap_or_else(|error| panic!("{leg}: cannot select {variant}: {error:?}"));
    let catalog: Value = service.list_asr_models();
    assert_eq!(catalog["selected"].as_str(), Some(variant));

    // The renderer is a separate process, so process loopback captures only
    // this fixture; no other endpoint audio can leak into the archive.
    let mut renderer = spawn_renderer(fixture);
    let identity = renderer_identity(&renderer.child);

    let status = service
        .start_live(
            LiveSource::Application,
            Some(identity),
            String::new(),
            Some(ArchiveFormat::Wav),
            Some(format!("qa-isolated-{leg}-{variant}")),
            1.0,
        )
        .unwrap_or_else(|error| panic!("{leg}: start_live failed: {error:?}"));
    assert!(status.recording, "{leg}: live capture did not start");
    assert!(
        matches!(status.source, LiveSource::Application),
        "{leg}: unexpected live source"
    );

    let session = wait_for_new_session(service, &before, variant);
    let session_id = session.id.clone();

    wait_capture_ready(service, leg);
    // The flag is only set after the selected generation actually loaded.
    wait_model_ready(service, &session_id, leg);

    // A change must be rejected while capture is active, not silently queued.
    let other = if variant == VARIANT_A {
        VARIANT_B
    } else {
        VARIANT_A
    };
    reject_midrecord_switch(service, variant, other, &session_id);

    // Capture is live and the model is ready: only now render the fixture.
    renderer.start();
    wait_system_audio(service, leg);

    // Text normally lands while the fixture is still playing; the renderer
    // holds its process open after EOF so a late final chunk is not cut off.
    wait_live_text(service, &session_id, leg);

    let report = wait_render_report(&mut renderer, leg);
    assert_render_report(&report, rate, frames, leg);

    // Let the capture thread drain the rendered tail while the renderer
    // process is still alive, then stop the recording.
    std::thread::sleep(CAPTURE_DRAIN);
    runtime
        .block_on(service.stop_live())
        .unwrap_or_else(|error| panic!("{leg}: stop_live failed: {error:?}"));

    let exit = renderer.wait_exit(Duration::from_secs(30));
    assert!(
        exit.success(),
        "{leg}: isolated renderer exited unsuccessfully: {exit:?}"
    );

    let finalized = wait_finalized(service, &session_id, leg);
    assert_eq!(finalized.model_version, variant);
    assert_eq!(finalized.kind, TranscriptionKind::Live);
    assert!(
        finalized.duration_seconds.unwrap_or_default() > 30.0,
        "{leg}: finalized duration is too short: {:?}",
        finalized.duration_seconds
    );
    assert_final_transcript(
        &service.get_segments(&session_id).expect("final segments"),
        leg,
    );
    let audio = assert_process_only_archive(&finalized, leg);
    assert_capture_matches_fixture(&audio, fixture, leg);

    let catalog: Value = service.list_asr_models();
    assert_eq!(
        catalog["selected"].as_str(),
        Some(variant),
        "{leg}: selection changed during the recording"
    );
    session_id
}

/// Renderer child: runs the crate's native WASAPI playback in its own process,
/// reports actual completion, then holds the process open for tail draining.
#[test]
#[ignore = "internal renderer child; started by the parent acceptance test in a separate process"]
fn render_fixture_child() {
    let Some(report_path) = std::env::var_os(ENV_RENDER_REPORT).map(PathBuf::from) else {
        eprintln!("renderer child invoked without {ENV_RENDER_REPORT}; nothing to do");
        return;
    };
    let fixture =
        PathBuf::from(std::env::var_os(ENV_RENDER_FIXTURE).expect("renderer child fixture path"));
    let ready = PathBuf::from(std::env::var_os(ENV_RENDER_READY).expect("renderer ready marker"));
    let go = PathBuf::from(std::env::var_os(ENV_RENDER_GO).expect("renderer go marker"));
    let hold = std::env::var(ENV_RENDER_HOLD_MS)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(RENDER_HOLD_MS);
    let (rate, frames) = fixture_geometry(&fixture);
    let expected_capture = (frames as f64 * 48_000.0 / f64::from(rate)).round() as u64;
    let started_ms = now_ms();

    let mut report = json!({
        "pid": std::process::id(),
        "fixture": fixture.to_string_lossy(),
        "fixture_sample_rate": rate,
        "fixture_frames": frames,
        "expected_capture_frames": expected_capture,
        "started_ms": started_ms,
        "playing": true,
        "error": Value::Null,
    });

    let result = (|| -> Result<(f64, f64), String> {
        let mut player = AudioPlayer::new(Arc::new(NoopSink));
        let opened = player.open(
            fixture
                .to_str()
                .ok_or_else(|| "fixture path is not UTF-8".to_owned())?,
        )?;
        if opened.duration_seconds <= 0.0 {
            return Err(format!("fixture has no duration: {opened:?}"));
        }
        std::fs::write(&ready, []).map_err(|e| format!("ready marker: {e}"))?;
        let deadline = Instant::now() + Duration::from_secs(60);
        while !go.is_file() {
            if Instant::now() >= deadline {
                return Err("parent never signalled playback start".into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let started = player.play()?;
        if !started.playing {
            return Err(format!("playback did not start: {started:?}"));
        }
        let deadline = Instant::now() + PLAYBACK_TIMEOUT;
        loop {
            let status = player.status();
            if let Some(error) = status.error {
                return Err(format!("WASAPI playback failed: {error}"));
            }
            if !status.playing && status.position_seconds + 0.05 >= status.duration_seconds {
                return Ok((status.position_seconds, status.duration_seconds));
            }
            if Instant::now() >= deadline {
                return Err(format!("WASAPI playback did not finish: {status:?}"));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    })();

    match result {
        Ok((position, duration)) => {
            report["position_seconds"] = json!(position);
            report["duration_seconds"] = json!(duration);
            report["playing"] = json!(false);
        }
        Err(error) => {
            report["error"] = json!(error);
            report["playing"] = json!(false);
        }
    }
    report["completed_ms"] = json!(now_ms());

    let staged = report_path.with_extension("json.partial");
    std::fs::write(
        &staged,
        serde_json::to_vec_pretty(&report).expect("serialize renderer report"),
    )
    .expect("write renderer report");
    std::fs::rename(&staged, &report_path).expect("publish renderer report");

    if let Some(error) = report["error"].as_str() {
        panic!("renderer child failed: {error}");
    }
    // Keep the renderer process alive so the process-loopback capture can
    // drain the tail; the parent stops recording inside this window.
    std::thread::sleep(Duration::from_millis(hold));
}

#[test]
#[ignore = "requires a disposable Windows QA profile with both verified CTC models, an audible WASAPI endpoint, and plays the public Besarab fixture three times through an isolated renderer process"]
fn installed_models_record_switch_a_b_a_over_isolated_render() {
    let profile = isolated_profile();
    let fixture = fixture_path();
    let (rate, frames) = fixture_geometry(&fixture);
    let service = VoxstenService::create_with_profile(profile, false, Arc::new(NoopSink))
        .expect("create VoxstenService on the isolated profile");

    assert_variants_installed(&service);
    let initial_history = service.list_history().expect("initial history").len();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");

    let first_only = first_leg_only();
    let legs: Vec<(&str, &str)> = if first_only {
        vec![("a1", VARIANT_A)]
    } else {
        vec![("a1", VARIANT_A), ("b1", VARIANT_B), ("a2", VARIANT_A)]
    };
    let mut sessions = Vec::new();
    for &(leg, variant) in &legs {
        sessions.push(run_leg(
            &service, &fixture, rate, frames, leg, variant, &runtime,
        ));
    }

    let unique: HashSet<&String> = sessions.iter().collect();
    assert_eq!(
        unique.len(),
        legs.len(),
        "each leg must create its own session"
    );
    assert_eq!(
        service.list_history().expect("final history").len(),
        initial_history + legs.len(),
        "only this run's sessions may be added to the isolated library"
    );

    if first_only {
        // Bounded diagnosis: the first leg alone localizes render vs capture.
        // It does not exercise or claim the A -> B -> A model switch.
        eprintln!(
            "first-leg-only diagnosis complete: isolated renderer capture verified; \
             A -> B -> A model switch NOT exercised and NOT claimed"
        );
        return;
    }

    // Final state stays on the first model, and both generations remain ready.
    let catalog: Value = service.list_asr_models();
    assert_eq!(catalog["selected"].as_str(), Some(VARIANT_A));
    assert_variants_installed(&service);
}
