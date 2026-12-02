//! Native audio export for finished transcriptions.
//!
//! The archived tracks under `live/<id>` are the source of truth and stay
//! immutable: this module only reads them (or the mixed render that
//! `mixed_session_audio` derives on demand), mixes them to mono 48 kHz in a
//! scratch folder and encodes the requested container. The destination is
//! written atomically, so a failed encode never leaves a truncated file behind.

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

/// Archived per-track audio plus the `tracks.json` start offset of each one.
///
/// Mixed renders are excluded so a session is always rebuilt from its sources,
/// never from a previous mix. Shared by `mixed_session_audio` (playback) and
/// the export command so both see the same tracks in the same order.
pub fn archived_track_sources(directory: &Path) -> Result<Vec<(PathBuf, f64)>> {
    let mut inputs: Vec<PathBuf> = std::fs::read_dir(directory)
        .with_context(|| format!("cannot read session folder {}", directory.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some("flac" | "wav" | "mp3" | "ogg")
            ) && !live::is_mixed_archive(path)
        })
        .collect();
    inputs.sort();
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
