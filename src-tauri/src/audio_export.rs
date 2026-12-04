//! Native audio export for finished transcriptions.
//!
//! The archived tracks under `live/<id>` are the source of truth and stay
//! immutable: this module only reads them (or the mixed render that
//! `mixed_session_audio` derives on demand), mixes them to mono 48 kHz in a
//! scratch folder and encodes the requested container. The destination is
//! written atomically, so a failed encode never leaves a truncated file behind.
//!
//! The one exception is crash recovery: a session killed (or failed) before
//! finalization only has `microphone.f32` / `system.f32`. [`recover_raw_track_archives`]
//! turns the durable samples into a lossless WAV next to them and never touches
//! the raw originals.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::live::{self, ArchiveFormat};
use crate::pipeline;

#[derive(serde::Deserialize)]
struct TrackOffset {
    file: String,
    #[serde(default)]
    offset_seconds: f64,
}

/// Raw capture files written for the whole session, by track prefix.
const RAW_TRACKS: [(&str, &str); 2] = [("microphone", "microphone.f32"), ("system", "system.f32")];

/// Extensions the app treats as an archived, playable track.
fn is_playable_archive(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("flac" | "wav" | "mp3" | "ogg")
    )
}

/// Playable archives in `directory`, sorted; a previous mixed render is never
/// treated as a source track.
fn scan_playable_tracks(directory: &Path) -> Result<Vec<PathBuf>> {
    let mut tracks: Vec<PathBuf> = std::fs::read_dir(directory)
        .with_context(|| format!("cannot read session folder {}", directory.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_playable_archive(path) && !live::is_mixed_archive(path))
        .collect();
    tracks.sort();
    Ok(tracks)
}

fn has_raw_track(directory: &Path) -> bool {
    RAW_TRACKS
        .into_iter()
        .any(|(_, name)| directory.join(name).is_file())
}

/// `microphone` or `system` for a track archive, `None` for anything else.
fn track_prefix(path: &Path) -> Option<&'static str> {
    let stem = path.file_stem()?.to_str()?;
    ["microphone", "system"].into_iter().find(|prefix| {
        stem.strip_prefix(*prefix)
            .is_some_and(|rest| rest.starts_with('-'))
    })
}

fn has_track_manifest(directory: &Path) -> bool {
    std::fs::read_dir(directory)
        .map(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .file_name()
                    .to_str()
                    .is_some_and(live::is_track_manifest)
            })
        })
        .unwrap_or(false)
}

/// What one recovery pass did. Failures are per track: one unreadable track
/// never hides the other one, and every failure leaves its raw file intact.
#[derive(Debug, Default)]
pub struct RawRecoveryReport {
    /// Archives published by this call (empty when nothing was missing).
    pub recovered: Vec<PathBuf>,
    /// Raw tracks that already had a playable archive and were left alone.
    pub already_archived: Vec<PathBuf>,
    /// Raw tracks whose trailing bytes did not form a whole f32 sample. The
    /// published archive contains every complete sample; the tail is reported
    /// here, never silently padded.
    pub truncated: Vec<(PathBuf, u64)>,
    /// Per-track failures. The raw file is retained untouched.
    pub failures: Vec<String>,
}

/// Archives every raw capture track in `directory` that has no playable
/// archive yet.
///
/// The published file is `<track>-recovered.wav` (16-bit mono 48 kHz, the same
/// lossless PCM the normal archive path writes). It is encoded by streaming the
/// raw file in bounded chunks, staged as `<track>-recovered.wav.partial`, then
/// renamed, so a failure never leaves a truncated archive under the final name.
/// The raw `.f32` originals are never modified or deleted.
///
/// Idempotent: a track that already has an archive (including one published by
/// an earlier call) is skipped, so repeated calls publish nothing new.
///
/// Offsets come from `capture.json` when a capture persisted it; without that
/// durable metadata both tracks honestly mix from zero.
///
/// **Caller guard:** this must only run for a session that is no longer being
/// captured. The in-process guard rejects a directory owned by a live
/// [`crate::live::LiveCapture`], but callers must also ensure no *other*
/// process is recording into the same session folder.
pub fn recover_raw_track_archives(directory: &Path) -> Result<RawRecoveryReport> {
    if live::is_capture_active(directory) {
        bail!("refusing to recover audio from a session that is still capturing");
    }
    let metadata = live::read_capture_metadata(directory);
    let mut report = RawRecoveryReport::default();
    for (prefix, raw_name) in RAW_TRACKS {
        let raw = directory.join(raw_name);
        if !raw.is_file() {
            continue;
        }
        if archived_track(directory, prefix)?.is_some() {
            report.already_archived.push(raw);
            continue;
        }
        let bytes = std::fs::metadata(&raw)
            .with_context(|| format!("cannot inspect raw track {}", raw.display()))?
            .len();
        if bytes / 4 == 0 {
            report
                .failures
                .push(format!("{}: no complete audio samples", raw.display()));
            continue;
        }
        let trailing = bytes % 4;
        let output = directory.join(format!("{prefix}-recovered.wav"));
        match live::encode_raw_48k(&raw, &output, ArchiveFormat::Wav) {
            Ok(()) => {
                if trailing > 0 {
                    report.truncated.push((raw, trailing));
                }
                report.recovered.push(output);
            }
            Err(error) => report
                .failures
                .push(format!("{}: {error:#}", raw.display())),
        }
    }

    let playable = scan_playable_tracks(directory)?;
    if playable.is_empty() {
        let detail = if report.failures.is_empty() {
            "no raw track audio found".to_string()
        } else {
            report.failures.join("; ")
        };
        bail!("no archived audio and raw recovery produced none: {detail}");
    }
    if !report.recovered.is_empty() || (!report.already_archived.is_empty() && metadata.is_some()) {
        publish_recovered_manifest(directory, &playable, metadata.as_ref())?;
    }
    Ok(report)
}

fn archived_track(directory: &Path, prefix: &str) -> Result<Option<PathBuf>> {
    Ok(scan_playable_tracks(directory)?
        .into_iter()
        .find(|path| track_prefix(path) == Some(prefix)))
}

/// Writes the manifest the crash prevented, using the offsets the capture
/// persisted. An existing manifest is never replaced.
fn publish_recovered_manifest(
    directory: &Path,
    tracks: &[PathBuf],
    metadata: Option<&live::CaptureMetadata>,
) -> Result<()> {
    if has_track_manifest(directory) {
        return Ok(());
    }
    let entries: Vec<serde_json::Value> = tracks
        .iter()
        .map(|path| {
            let offset = match track_prefix(path) {
                Some("microphone") => metadata.and_then(|meta| meta.microphone_offset_seconds),
                Some(_) => metadata.and_then(|meta| meta.system_offset_seconds),
                None => None,
            }
            .filter(|offset| offset.is_finite())
            .unwrap_or(0.0)
            .max(0.0);
            serde_json::json!({
                "file": path.file_name().and_then(|name| name.to_str()).unwrap_or_default(),
                "offset_seconds": offset,
            })
        })
        .collect();
    let staged = directory.join("tracks-recovered.json.partial");
    let manifest = directory.join("tracks-recovered.json");
    let result = (|| -> Result<()> {
        std::fs::write(&staged, serde_json::to_string_pretty(&entries)?)?;
        std::fs::OpenOptions::new()
            .write(true)
            .open(&staged)?
            .sync_all()?;
        std::fs::rename(&staged, &manifest)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    result
}

/// Archived per-track audio plus the `tracks.json` start offset of each one.
///
/// Mixed renders are excluded so a session is always rebuilt from its sources,
/// never from a previous mix. Shared by `mixed_session_audio` (playback) and
/// the export command so both see the same tracks in the same order.
///
/// When a session was killed or its finalization failed, only raw `.f32`
/// tracks exist; this call recovers them once into playable WAVs (see
/// [`recover_raw_track_archives`]) and then returns those.
pub fn archived_track_sources(directory: &Path) -> Result<Vec<(PathBuf, f64)>> {
    let mut inputs = scan_playable_tracks(directory)?;
    if has_raw_track(directory) {
        match recover_raw_track_archives(directory) {
            Ok(_) => inputs = scan_playable_tracks(directory)?,
            Err(error) if inputs.is_empty() => return Err(error),
            // A track that could not be recovered must not hide archives that
            // are already playable.
            Err(_) => {}
        }
    }
    if inputs.is_empty() {
        bail!("no archived audio");
    }
    let offsets: std::collections::HashMap<String, f64> = live::read_track_manifest(directory)
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<TrackOffset>>(&text).ok())
        .map(|tracks| {
            tracks
                .into_iter()
                .map(|track| (track.file, track.offset_seconds.max(0.0)))
                .collect()
        })
        .unwrap_or_default();
    Ok(inputs
        .into_iter()
        .map(|path| {
            let offset = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| offsets.get(name).copied())
                .unwrap_or(0.0);
            (path, offset)
        })
        .collect())
}

/// Containers the desktop app can write without extra dependencies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioExportFormat {
    Wav,
    Mp3,
    Ogg,
    Flac,
}

impl AudioExportFormat {
    /// Accepts the names the UI may send, case-insensitively.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "wav" | "wave" => Some(Self::Wav),
            "mp3" => Some(Self::Mp3),
            "ogg" | "opus" => Some(Self::Ogg),
            "flac" => Some(Self::Flac),
            _ => None,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Mp3 => "mp3",
            Self::Ogg => "ogg",
            Self::Flac => "flac",
        }
    }

    fn archive_format(self) -> ArchiveFormat {
        match self {
            Self::Wav => ArchiveFormat::Wav,
            Self::Mp3 => ArchiveFormat::Mp3,
            Self::Ogg => ArchiveFormat::Ogg,
            Self::Flac => ArchiveFormat::Flac,
        }
    }

    fn accepts_extension(self, extension: &str) -> bool {
        if extension.eq_ignore_ascii_case(self.extension()) {
            return true;
        }
        // Ogg Opus files are commonly saved as `.opus` as well.
        self == Self::Ogg && extension.eq_ignore_ascii_case("opus")
    }
}

/// One export job. `tracks` carry the per-track start offsets used by the
/// dual-session mixer; a single-file source simply uses offset `0.0`.
pub struct AudioExport<'a> {
    pub tracks: &'a [(PathBuf, f64)],
    pub destination: &'a Path,
    pub format: AudioExportFormat,
    pub scratch_dir: &'a Path,
    /// Archive folder that must never receive the export.
    pub protected_dir: Option<&'a Path>,
}

/// Mixes `tracks`, encodes `format` and returns the final destination path.
///
/// The destination may be missing an extension (the format's extension is
/// appended) but a different existing extension is rejected instead of being
/// silently rewritten.
pub fn export_tracks(request: AudioExport<'_>) -> Result<PathBuf> {
    if request.tracks.is_empty() {
        bail!("no audio tracks to export");
    }
    for (track, offset) in request.tracks {
        if !track.is_file() {
            bail!("audio track is missing: {}", track.display());
        }
        if !offset.is_finite() {
            bail!("audio track offset is not finite");
        }
    }

    let destination = resolve_destination(request.destination, request.format)?;
    let parent = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .context("export destination has no folder")?;
    if !parent.is_dir() {
        bail!("export folder does not exist: {}", parent.display());
    }
    if destination.is_dir() {
        bail!("export destination is a folder: {}", destination.display());
    }

    let destination_canonical = destination_canonical(&destination)?;
    for (track, _) in request.tracks {
        if canonical(track)? == destination_canonical {
            bail!("refusing to overwrite a session archive or source track");
        }
    }

    if let Some(protected) = request.protected_dir {
        let protected = canonical(protected)?;
        let parent = canonical(parent)?;
        if parent == protected || parent.starts_with(&protected) {
            bail!("refusing to write the export into the session archive folder");
        }
    }

    std::fs::create_dir_all(request.scratch_dir).with_context(|| {
        format!(
            "cannot create export scratch folder {}",
            request.scratch_dir.display()
        )
    })?;
    let token = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0)
    );
    let raw = request
        .scratch_dir
        .join(format!("audio-export-{token}.raw"));
    let partial = parent.join(format!(".voxsten-audio-export-{token}.partial"));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&partial)?;

    let result = (|| -> Result<()> {
        pipeline::mix_mono_48k_to_raw(request.tracks, &raw)
            .context("could not mix the session audio")?;
        crate::live::encode_raw_48k(&raw, &partial, request.format.archive_format())
            .with_context(|| format!("could not encode {}", request.format.extension()))?;
        let size = std::fs::metadata(&partial)?.len();
        if size == 0 {
            bail!("encoder produced an empty file");
        }
        std::fs::rename(&partial, &destination)
            .context("could not publish finished audio export")?;
        Ok(())
    })();

    let _ = std::fs::remove_file(&raw);
    if result.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    result.map(|()| destination)
}

fn resolve_destination(path: &Path, format: AudioExportFormat) -> Result<PathBuf> {
    if path.as_os_str().is_empty() {
        bail!("export destination is empty");
    }
    match path.extension().and_then(|extension| extension.to_str()) {
        None => Ok(path.with_extension(format.extension())),
        Some(extension) if format.accepts_extension(extension) => Ok(path.to_path_buf()),
        Some(extension) => bail!(
            "destination extension .{extension} does not match {} export",
            format.extension()
        ),
    }
}

fn canonical(path: &Path) -> Result<PathBuf> {
    path.canonicalize()
        .with_context(|| format!("cannot resolve {}", path.display()))
}

/// Canonical form of a destination that may not exist yet.
fn destination_canonical(path: &Path) -> Result<PathBuf> {
    if path.exists() {
        return canonical(path);
    }
    let parent = path.parent().context("destination has no folder")?;
    let name = path.file_name().context("destination has no file name")?;
    Ok(canonical(parent)?.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Fixture {
        root: PathBuf,
    }

    impl Fixture {
        fn new(label: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "voxsten-audio-export-{label}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir_all(root.join("archive")).unwrap();
            fs::create_dir_all(root.join("out")).unwrap();
            fs::create_dir_all(root.join("scratch")).unwrap();
            Self { root }
        }

        fn archive(&self, name: &str) -> PathBuf {
            self.root.join("archive").join(name)
        }

        fn track(&self, name: &str, seconds: f64, offset: f64) -> (PathBuf, f64) {
            let path = self.archive(name);
            let samples: Vec<f32> = (0..(48_000.0 * seconds) as usize)
                .map(|index| {
                    let t = index as f32 / 48_000.0;
                    (t * 440.0 * std::f32::consts::TAU).sin() * 0.25
                })
                .collect();
            pipeline::write_mono_48k_wav(&samples, &path).unwrap();
            (path, offset)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn export(
        fixture: &Fixture,
        tracks: &[(PathBuf, f64)],
        name: &str,
        format: AudioExportFormat,
    ) -> PathBuf {
        export_tracks(AudioExport {
            tracks,
            destination: &fixture.root.join("out").join(name),
            format,
            scratch_dir: &fixture.root.join("scratch"),
            protected_dir: Some(&fixture.root.join("archive")),
        })
        .unwrap()
    }

    fn magic(path: &Path) -> Vec<u8> {
        fs::read(path).unwrap()[..4].to_vec()
    }

    #[test]
    fn exports_every_container_with_real_encoder_output() {
        let fixture = Fixture::new("formats");
        let tracks = vec![fixture.track("microphone-1.wav", 0.5, 0.0)];
        let archive_before = fs::read(&tracks[0].0).unwrap();

        for (format, expected) in [
            (AudioExportFormat::Wav, b"RIFF".as_slice()),
            (AudioExportFormat::Ogg, b"OggS".as_slice()),
            (AudioExportFormat::Flac, b"fLaC".as_slice()),
        ] {
            let name = format!("recording.{}", format.extension());
            let output = export(&fixture, &tracks, &name, format);
            assert_eq!(magic(&output), expected, "{format:?} magic");
            assert!(
                fs::metadata(&output).unwrap().len() > 1024,
                "{format:?} too small"
            );
        }

        let mp3 = export(&fixture, &tracks, "recording.mp3", AudioExportFormat::Mp3);
        let header = magic(&mp3);
        assert!(
            header[0] == 0xFF || &header[..3] == b"ID3",
            "mp3 frame sync or ID3 tag, got {header:02x?}"
        );

        // Archives are never touched by an export.
        assert_eq!(fs::read(&tracks[0].0).unwrap(), archive_before);
        let leftovers: Vec<_> = fs::read_dir(fixture.root.join("out"))
            .unwrap()
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "partial"))
            .collect();
        assert!(leftovers.is_empty(), "partial files must be cleaned up");
    }

    #[test]
    fn dual_tracks_are_mixed_with_offsets() {
        let fixture = Fixture::new("dual");
        let tracks = vec![
            fixture.track("microphone-1.wav", 0.25, 0.0),
            fixture.track("system-1.wav", 0.25, 0.25),
        ];
        let output = export(&fixture, &tracks, "session.wav", AudioExportFormat::Wav);
        let mut reader = hound::WavReader::open(&output).unwrap();
        let spec = reader.spec();
        assert_eq!(spec.channels, 1);
        assert_eq!(spec.sample_rate, 48_000);
        let samples: Vec<i16> = reader.samples::<i16>().map(Result::unwrap).collect();
        // 0.5 s of timeline: the second track starts halfway through.
        assert!(
            (samples.len() as i64 - 24_000).abs() <= 1_200,
            "{}",
            samples.len()
        );
    }

    #[test]
    fn missing_extension_is_appended_and_mismatch_is_rejected() {
        let fixture = Fixture::new("extension");
        let tracks = vec![fixture.track("microphone-1.wav", 0.1, 0.0)];
        let output = export(&fixture, &tracks, "notes", AudioExportFormat::Flac);
        assert_eq!(output.extension().unwrap(), "flac");

        let error = export_tracks(AudioExport {
            tracks: &tracks,
            destination: &fixture.root.join("out").join("notes.mp3"),
            format: AudioExportFormat::Flac,
            scratch_dir: &fixture.root.join("scratch"),
            protected_dir: None,
        })
        .unwrap_err();
        assert!(error.to_string().contains("does not match"), "{error}");
        assert!(!fixture.root.join("out").join("notes.mp3").exists());
    }

    #[test]
    fn refuses_to_write_into_the_archive_folder() {
        let fixture = Fixture::new("protected");
        let tracks = vec![fixture.track("microphone-1.wav", 0.1, 0.0)];
        let destination = fixture.archive("export.ogg");
        let error = export_tracks(AudioExport {
            tracks: &tracks,
            destination: &destination,
            format: AudioExportFormat::Ogg,
            scratch_dir: &fixture.root.join("scratch"),
            protected_dir: Some(&fixture.root.join("archive")),
        })
        .unwrap_err();
        assert!(error.to_string().contains("archive folder"), "{error}");
        assert!(!destination.exists());
        assert!(fixture.archive("microphone-1.wav").exists());
    }

    #[test]
    fn refuses_to_overwrite_a_source_track() {
        let fixture = Fixture::new("source");
        let tracks = vec![fixture.track("microphone-1.wav", 0.1, 0.0)];
        let error = export_tracks(AudioExport {
            tracks: &tracks,
            destination: &tracks[0].0,
            format: AudioExportFormat::Wav,
            scratch_dir: &fixture.root.join("scratch"),
            protected_dir: None,
        })
        .unwrap_err();
        assert!(error.to_string().contains("source") || error.to_string().contains("archive"));
    }

    #[test]
    fn replaces_an_existing_destination_atomically() {
        let fixture = Fixture::new("replace");
        let tracks = vec![fixture.track("microphone-1.wav", 0.25, 0.0)];
        let destination = fixture.root.join("out").join("existing.ogg");
        fs::write(&destination, b"stale").unwrap();
        let output = export_tracks(AudioExport {
            tracks: &tracks,
            destination: &destination,
            format: AudioExportFormat::Ogg,
            scratch_dir: &fixture.root.join("scratch"),
            protected_dir: Some(&fixture.root.join("archive")),
        })
        .unwrap();
        assert_eq!(magic(&output), b"OggS");
    }

    #[test]
    fn archived_track_sources_reads_offsets_and_skips_mixed_renders() {
        let fixture = Fixture::new("discover");
        fixture.track("microphone-1.wav", 0.1, 0.0);
        fixture.track("system-1.wav", 0.1, 0.0);
        // A previous mixed render must never be treated as a source track.
        fs::write(fixture.archive("mixed-20240101-000000.ogg"), b"OggS").unwrap();
        fs::write(
            fixture.archive("tracks.json"),
            r#"[{"file":"system-1.wav","offset_seconds":1.5},{"file":"microphone-1.wav","offset_seconds":-2}]"#,
        )
        .unwrap();

        let tracks = archived_track_sources(&fixture.root.join("archive")).unwrap();
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].0.file_name().unwrap(), "microphone-1.wav");
        assert_eq!(tracks[0].1, 0.0, "negative offsets are clamped");
        assert_eq!(tracks[1].1, 1.5);

        let empty = archived_track_sources(&fixture.root.join("scratch")).unwrap_err();
        assert!(empty.to_string().contains("no archived audio"), "{empty}");
    }

    fn write_raw(path: &Path, samples: &[f32]) {
        let mut bytes = Vec::with_capacity(samples.len() * 4);
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        fs::write(path, bytes).unwrap();
    }

    fn session_dir(fixture: &Fixture) -> PathBuf {
        fixture.root.join("archive")
    }

    fn wav_sample_count(path: &Path) -> usize {
        hound::WavReader::open(path)
            .unwrap()
            .samples::<i16>()
            .count()
    }

    #[test]
    fn recovers_raw_tracks_to_wav_with_offsets_and_keeps_raw() {
        let fixture = Fixture::new("recover");
        let session = session_dir(&fixture);
        let mic: Vec<f32> = (0..4_800)
            .map(|index| if index % 2 == 0 { 0.5 } else { -0.25 })
            .collect();
        let system = vec![0.125f32; 2_400];
        write_raw(&session.join("microphone.f32"), &mic);
        write_raw(&session.join("system.f32"), &system);
        fs::write(
            session.join("capture.json"),
            r#"{"started_ms":1700000000000,"source":"system_and_microphone","archive_format":"wav","microphone_offset_seconds":0.0,"system_offset_seconds":1.5}"#,
        )
        .unwrap();
        let raw_microphone = fs::read(session.join("microphone.f32")).unwrap();
        let raw_system = fs::read(session.join("system.f32")).unwrap();

        let report = recover_raw_track_archives(&session).unwrap();
        assert!(report.failures.is_empty(), "{:?}", report.failures);
        assert_eq!(report.recovered.len(), 2);

        let microphone = session.join("microphone-recovered.wav");
        let mut reader = hound::WavReader::open(&microphone).unwrap();
        assert_eq!(reader.spec().channels, 1);
        assert_eq!(reader.spec().sample_rate, 48_000);
        assert_eq!(reader.spec().bits_per_sample, 16);
        let decoded: Vec<i16> = reader.samples::<i16>().map(Result::unwrap).collect();
        assert_eq!(decoded.len(), mic.len());
        assert_eq!(decoded[0], (0.5f32 * i16::MAX as f32) as i16);
        assert_eq!(decoded[1], (-0.25f32 * i16::MAX as f32) as i16);

        // The raw material is the recovery source of truth and is never
        // rewritten or deleted.
        assert_eq!(
            fs::read(session.join("microphone.f32")).unwrap(),
            raw_microphone
        );
        assert_eq!(fs::read(session.join("system.f32")).unwrap(), raw_system);

        let tracks = archived_track_sources(&session).unwrap();
        assert_eq!(tracks.len(), 2);
        assert_eq!(
            tracks[0].0.file_name().unwrap().to_str().unwrap(),
            "microphone-recovered.wav"
        );
        assert_eq!(tracks[0].1, 0.0);
        assert_eq!(tracks[1].1, 1.5);
    }

    #[test]
    fn repeated_recovery_publishes_nothing_new() {
        let fixture = Fixture::new("recover-again");
        let session = session_dir(&fixture);
        write_raw(&session.join("microphone.f32"), &[0.25f32; 480]);

        let first = recover_raw_track_archives(&session).unwrap();
        assert_eq!(first.recovered.len(), 1);
        let published = fs::read(&first.recovered[0]).unwrap();

        let second = recover_raw_track_archives(&session).unwrap();
        assert!(second.recovered.is_empty());
        assert_eq!(second.already_archived.len(), 1);
        assert_eq!(fs::read(&first.recovered[0]).unwrap(), published);

        let wavs = fs::read_dir(&session)
            .unwrap()
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "wav"))
            .count();
        assert_eq!(wavs, 1, "a second call must not duplicate the archive");
        assert!(session.join("microphone.f32").exists());

        // No durable offset metadata exists, so the offset is honestly zero.
        let tracks = archived_track_sources(&session).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].1, 0.0);
    }

    #[test]
    fn trailing_partial_sample_bytes_are_ignored_but_raw_is_retained() {
        let fixture = Fixture::new("recover-partial");
        let session = session_dir(&fixture);
        let mut bytes = Vec::new();
        for sample in [0.25f32; 100] {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        bytes.extend_from_slice(&[0xAA, 0xBB]);
        fs::write(session.join("microphone.f32"), &bytes).unwrap();

        let report = recover_raw_track_archives(&session).unwrap();
        assert_eq!(report.truncated.len(), 1);
        assert_eq!(report.truncated[0].1, 2);
        assert_eq!(
            wav_sample_count(&session.join("microphone-recovered.wav")),
            100
        );
        assert_eq!(
            fs::metadata(session.join("microphone.f32")).unwrap().len(),
            402
        );
    }

    #[test]
    fn empty_raw_track_never_publishes_an_empty_archive() {
        let fixture = Fixture::new("recover-empty");
        let session = session_dir(&fixture);
        fs::write(session.join("microphone.f32"), [0xAA, 0xBB]).unwrap();

        let error = recover_raw_track_archives(&session).unwrap_err();
        assert!(error.to_string().contains("no archived audio"), "{error}");
        assert!(!session.join("microphone-recovered.wav").exists());
        assert!(session.join("microphone.f32").exists());
    }

    #[test]
    fn failed_track_publish_rolls_back_staging_and_keeps_the_other_track() {
        let fixture = Fixture::new("recover-failure");
        let session = session_dir(&fixture);
        write_raw(&session.join("microphone.f32"), &[0.5f32; 480]);
        write_raw(&session.join("system.f32"), &[0.5f32; 240]);
        // Renaming the staged WAV onto a directory fails on every platform.
        fs::create_dir(session.join("microphone-recovered.wav")).unwrap();

        let report = recover_raw_track_archives(&session).unwrap();
        assert_eq!(report.recovered.len(), 1);
        assert_eq!(
            report.recovered[0].file_name().unwrap().to_str().unwrap(),
            "system-recovered.wav"
        );
        assert_eq!(report.failures.len(), 1);
        assert!(report.failures[0].contains("microphone"));
        assert!(session.join("microphone.f32").exists());
        assert!(!session.join("microphone-recovered.wav.partial").exists());

        // The failure is reported, not hidden; the playable track is still
        // offered to playback.
        let tracks = archived_track_sources(&session).unwrap();
        assert_eq!(tracks.len(), 1);
    }

    #[test]
    fn already_archived_tracks_are_never_re_encoded() {
        let fixture = Fixture::new("recover-archived");
        let session = session_dir(&fixture);
        let existing = session.join("microphone-20240101-000000.wav");
        pipeline::write_mono_48k_wav(&[0.5f32; 480], &existing).unwrap();
        let before = fs::read(&existing).unwrap();
        write_raw(&session.join("microphone.f32"), &[0.25f32; 480]);
        fs::write(
            session.join("capture.json"),
            r#"{"started_ms":1700000000000,"microphone_offset_seconds":0.0}"#,
        )
        .unwrap();

        let report = recover_raw_track_archives(&session).unwrap();
        assert!(report.recovered.is_empty());
        assert_eq!(report.already_archived.len(), 1);
        assert_eq!(fs::read(&existing).unwrap(), before);
        assert!(!session.join("microphone-recovered.wav").exists());

        // Durable metadata still fills the missing manifest so playback keeps
        // the original offset.
        let tracks = archived_track_sources(&session).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].0, existing);
        assert_eq!(tracks[0].1, 0.0);
        assert!(session.join("tracks-recovered.json").exists());
    }

    #[test]
    fn refuses_to_convert_a_session_that_is_still_capturing() {
        let fixture = Fixture::new("recover-active");
        let session = session_dir(&fixture);
        let mut capture = crate::live::LiveCapture::new(
            "active".into(),
            1_700_000_000_000,
            crate::live::LiveSource::Microphone,
            None,
            true,
            crate::live::ArchiveFormat::Wav,
            1.0,
            session.clone(),
            None,
        );
        capture.initialize_paths().unwrap();
        capture.append_timed(true, 10_000_000, vec![0.5; 4_800]);

        let error = recover_raw_track_archives(&session).unwrap_err();
        assert!(error.to_string().contains("still capturing"), "{error}");
        assert!(!session.join("microphone-recovered.wav").exists());

        drop(capture); // flushes the raw track and releases the in-process guard
        let report = recover_raw_track_archives(&session).unwrap();
        assert_eq!(report.recovered.len(), 1);
        assert_eq!(
            wav_sample_count(&session.join("microphone-recovered.wav")),
            4_800
        );
    }

    #[test]
    fn rejects_missing_tracks_before_touching_the_destination() {
        let fixture = Fixture::new("missing");
        let destination = fixture.root.join("out").join("ghost.wav");
        let error = export_tracks(AudioExport {
            tracks: &[(fixture.archive("ghost.wav"), 0.0)],
            destination: &destination,
            format: AudioExportFormat::Wav,
            scratch_dir: &fixture.root.join("scratch"),
            protected_dir: None,
        })
        .unwrap_err();
        assert!(error.to_string().contains("missing"), "{error}");
        assert!(!destination.exists());
    }
}
