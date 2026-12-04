#![cfg(windows)]

//! Opt-in native export -> external decode -> app import/playback acceptance.
//! Uses synthetic audio only; retains artifacts in an explicitly supplied QA dir.
use gigaam_desktop_lib::{
    audio_export::{AudioExport, AudioExportFormat, export_tracks},
    domain::{Transcription, TranscriptionKind, TranscriptionStatus},
    pipeline::NativeFileProcessor,
    playback::AudioPlayer,
    queue::FileProcessor,
    service::NoopSink,
};
use std::{
    path::PathBuf,
    process::Command,
    sync::Arc,
    time::{Duration, Instant},
};

#[test]
#[ignore = "requires Windows audio, ffmpeg/ffprobe, verified models and VOXSTEN_CODEC_QA_DIR"]
fn exported_codecs_decode_import_and_play_without_mutating_archive() {
    let root =
        PathBuf::from(std::env::var_os("VOXSTEN_CODEC_QA_DIR").expect("set VOXSTEN_CODEC_QA_DIR"));
    assert!(root.is_absolute());
    std::fs::create_dir(&root).expect("QA directory must be new");
    let archive = root.join("archive");
    std::fs::create_dir(&archive).unwrap();
    let source = archive.join("microphone-1.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&source, spec).unwrap();
    for i in 0..48_000 {
        let value = (std::f32::consts::TAU * 440.0 * i as f32 / 48_000.0).sin();
        writer.write_sample((value * 2500.0) as i16).unwrap();
    }
    writer.finalize().unwrap();
    let original = std::fs::read(&source).unwrap();
    let models =
        PathBuf::from(std::env::var_os("GIGAAM_TEST_MODELS").expect("set GIGAAM_TEST_MODELS"));
    let mut processor = NativeFileProcessor::load(&models).unwrap();
    let tracks = [(source, 0.0)];
    for (format, container, codec) in [
        (AudioExportFormat::Wav, "wav", "pcm_s16le"),
        (AudioExportFormat::Mp3, "mp3", "mp3"),
        (AudioExportFormat::Ogg, "ogg", "opus"),
        (AudioExportFormat::Flac, "flac", "flac"),
    ] {
        let destination = root.join(format!("export.{}", format.extension()));
        let output = export_tracks(AudioExport {
            tracks: &tracks,
            destination: &destination,
            format,
            scratch_dir: &root.join("scratch"),
            protected_dir: Some(&archive),
        })
        .unwrap();
        let probe = Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_name,codec_type,channels,sample_rate:format=format_name,duration",
                "-of",
                "json",
            ])
            .arg(&output)
            .output()
            .expect("ffprobe required");
        assert!(
            probe.status.success(),
            "{}",
            String::from_utf8_lossy(&probe.stderr)
        );
        let metadata: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();
        let streams = metadata["streams"].as_array().expect("ffprobe streams");
        assert_eq!(streams.len(), 1, "{codec}: {metadata}");
        assert_eq!(streams[0]["codec_type"], "audio");
        assert_eq!(streams[0]["codec_name"], codec);
        assert_eq!(streams[0]["channels"], 1, "{codec}: {metadata}");
        assert_eq!(metadata["format"]["format_name"], container);
        let probe_duration: f64 = metadata["format"]["duration"]
            .as_str()
            .expect("ffprobe duration")
            .parse()
            .expect("numeric ffprobe duration");
        assert!(
            (probe_duration - 1.0).abs() < 0.15,
            "{codec}: ffprobe duration {probe_duration}"
        );
        let decoded = Command::new("ffmpeg")
            .args(["-v", "error", "-xerror", "-i"])
            .arg(&output)
            .args(["-map", "0:a:0", "-f", "null", "-"])
            .output()
            .expect("ffmpeg required");
        assert!(
            decoded.status.success(),
            "{}",
            String::from_utf8_lossy(&decoded.stderr)
        );
        let job = Transcription {
            id: format!("codec-{codec}"),
            kind: TranscriptionKind::File,
            source_filename: output.file_name().unwrap().to_string_lossy().into_owned(),
            source_path: output.to_string_lossy().into_owned(),
            source_size_bytes: std::fs::metadata(&output).unwrap().len(),
            source_modified_ms: 0,
            created_ms: 0,
            started_ms: None,
            completed_ms: None,
            status: TranscriptionStatus::Transcribing,
            duration_seconds: None,
            model_version: "test".into(),
            error: None,
            audio_path: None,
            completed_chunks: 0,
            total_chunks: None,
            queue_visible: false,
        };
        let duration = processor
            .process(&job, &mut |_| Ok(()), &mut |_| Ok(()), &|| Ok(false))
            .unwrap();
        assert!(
            (duration - 1.0).abs() < 0.15,
            "{codec}: import duration {duration}"
        );
        let mut player = AudioPlayer::new(Arc::new(NoopSink));
        let opened = player.open(&output.to_string_lossy()).unwrap();
        assert!((opened.duration_seconds - 1.0).abs() < 0.15);
        assert!(player.play().unwrap().playing);
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            let status = player.status();
            assert!(status.error.is_none(), "{codec}: {:?}", status.error);
            if !status.playing && status.position_seconds + 0.05 >= status.duration_seconds {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "{codec}: playback stalled: {status:?}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(std::fs::read(&tracks[0].0).unwrap(), original);
        println!(
            "CODEC_PASS container={container} codec={codec} channels=1 probe_seconds={probe_duration:.3} import_seconds={duration:.3} file={}",
            output.display()
        );
    }
}
