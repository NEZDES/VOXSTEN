#![cfg(windows)]

//! Ignored Windows acceptance test: the real `VoxstenService` records the
//! public Besarab fixture through WASAPI system loopback while the service's
//! own WASAPI renderer plays it, then switches models A -> B -> A between
//! recordings.
//!
//! Requirements, enforced by the test:
//! - `VOXSTEN_PROFILE_BASE` points at a disposable isolated profile base whose
//!   `data/software.nzds.voxsten/models` contains verified `v3_e2e_ctc.int8`
//!   and `v3_ctc.int8` generations (the prepared switch profile).
//! - `VOXSTEN_REQUIRE_ISOLATED_PROFILE=1` is set by the test itself; profile
//!   resolution therefore fails closed instead of touching a live profile.
//! - an audible default WASAPI render endpoint, because system loopback is the
//!   only capture source.
//! - no microphone and no user library: the live source is `System`, the
//!   microphone name is empty, and only sessions created by this run are read.
//!
//! Run (PowerShell):
//! ```text
//! $env:VOXSTEN_PROFILE_BASE='F:\Dev\iris-builds\voxsten-harvest-qa-33db669\switch-profile'
//! $env:VOXSTEN_REQUIRE_ISOLATED_PROFILE='1'
//! cargo test --manifest-path src-tauri\Cargo.toml --test windows_live_model_switch -- --ignored --nocapture --test-threads=1
//! ```

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gigaam_desktop_lib::{
    domain::{
        SourceTrack, TranscriptSegment, Transcription, TranscriptionKind, TranscriptionStatus,
    },
    live::{ArchiveFormat, LiveSource},
    model_manager::{ModelVariant, variant_ready},
    profile_identity::{CURRENT_ID, ResolvedProfile, resolve_profile},
    service::{NoopSink, VoxstenService},
};
use serde_json::Value;

const VARIANT_A: &str = "v3_e2e_ctc.int8";
const VARIANT_B: &str = "v3_ctc.int8";
const ANCHORS: [&str; 3] = ["меня зовут", "журналистика", "науку и технологии"];
const MODEL_READY_TIMEOUT: Duration = Duration::from_secs(240);
const PLAYBACK_TIMEOUT: Duration = Duration::from_secs(120);
const TRANSCRIPT_TIMEOUT: Duration = Duration::from_secs(120);
const FINALIZE_TIMEOUT: Duration = Duration::from_secs(180);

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

fn wait_model_ready(service: &VoxstenService, session_id: &str) {
    let deadline = Instant::now() + MODEL_READY_TIMEOUT;
    loop {
        let status = service
            .live_status()
            .expect("live status must exist while recording");
        if let Some(error) = status.error {
            panic!("model load failed for {session_id}: {error}");
        }
        if status.model_ready {
            assert!(
                status.microphone_capture_state.is_empty() && status.mic_format.is_empty(),
                "system-only recording unexpectedly opened a microphone: {:?} / {:?}",
                status.microphone_capture_state,
                status.mic_format
            );
            return;
        }
        assert!(
            Instant::now() < deadline,
            "model_ready never became true for {session_id} (state: {status:?})"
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

fn wait_system_audio(service: &VoxstenService) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let status = service
            .live_status()
            .expect("live status must exist while recording");
        if let Some(error) = status.error {
            panic!("capture failed before audio arrived: {error}");
        }
        if status.system_level > 0.001 && status.system_capture_state == "capturing" {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "no WASAPI loopback audio was captured; is the default render endpoint audible? state: {status:?}"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn wait_live_text(service: &VoxstenService, session_id: &str) {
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
            panic!("live transcription failed for {session_id}: {error}");
        }
        assert!(
            Instant::now() < deadline,
            "the live model never produced text for {session_id}"
        );
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn wait_playback_finished(service: &VoxstenService) {
    let deadline = Instant::now() + PLAYBACK_TIMEOUT;
    loop {
        let status = service.playback_status().expect("playback status");
        if let Some(error) = status.error {
            panic!("WASAPI playback failed: {error}");
        }
        if !status.playing && status.position_seconds + 0.5 >= status.duration_seconds {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "WASAPI playback did not finish: {status:?}"
        );
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn wait_finalized(service: &VoxstenService, session_id: &str) -> Transcription {
    let deadline = Instant::now() + FINALIZE_TIMEOUT;
    loop {
        let session = find_session(service, session_id).expect("session must remain listed");
        match session.status {
            TranscriptionStatus::Completed => return session,
            TranscriptionStatus::Failed
            | TranscriptionStatus::Interrupted
            | TranscriptionStatus::Cancelled => {
                panic!("live finalization failed: {session:?}")
            }
            _ => {}
        }
        assert!(
            Instant::now() < deadline,
            "live finalization did not complete: {session:?}"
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
            "{leg}: system-only recording produced a non-system segment"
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

fn run_leg(
    service: &VoxstenService,
    fixture: &Path,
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

    let status = service
        .start_live(
            LiveSource::System,
            None,
            String::new(),
            Some(ArchiveFormat::Wav),
            Some(format!("qa-switch-{leg}-{variant}")),
            1.0,
        )
        .unwrap_or_else(|error| panic!("{leg}: start_live failed: {error:?}"));
    assert!(status.recording, "{leg}: live capture did not start");
    assert!(
        matches!(status.source, LiveSource::System),
        "{leg}: unexpected live source"
    );

    let session = wait_for_new_session(service, &before, variant);
    let session_id = session.id.clone();

    // The flag is only set after the selected generation actually loaded.
    wait_model_ready(service, &session_id);

    // A change must be rejected while capture is active, not silently queued.
    let other = if variant == VARIANT_A {
        VARIANT_B
    } else {
        VARIANT_A
    };
    reject_midrecord_switch(service, variant, other, &session_id);

    // Play the public fixture through the service's own WASAPI renderer; the
    // service's system loopback captures it. No microphone path is involved.
    service
        .playback_open(fixture.to_str().expect("fixture path is UTF-8"))
        .unwrap_or_else(|error| panic!("{leg}: playback_open failed: {error:?}"));
    let playback = service
        .playback_play()
        .unwrap_or_else(|error| panic!("{leg}: playback_play failed: {error:?}"));
    assert!(playback.playing, "{leg}: WASAPI playback did not start");

    wait_system_audio(service);
    wait_live_text(service, &session_id);
    wait_playback_finished(service);

    // Let the streaming scanner flush the tail chunk before finalization.
    std::thread::sleep(Duration::from_secs(3));
    runtime
        .block_on(service.stop_live())
        .unwrap_or_else(|error| panic!("{leg}: stop_live failed: {error:?}"));

    let finalized = wait_finalized(service, &session_id);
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

    let catalog: Value = service.list_asr_models();
    assert_eq!(
        catalog["selected"].as_str(),
        Some(variant),
        "{leg}: selection changed during the recording"
    );
    session_id
}

#[test]
#[ignore = "requires a disposable Windows QA profile with both verified CTC models, an audible WASAPI endpoint, and plays the public Besarab fixture three times"]
fn installed_models_record_switch_a_b_a_over_wasapi_loopback() {
    let profile = isolated_profile();
    let fixture = fixture_path();
    let service = VoxstenService::create_with_profile(profile, false, Arc::new(NoopSink))
        .expect("create VoxstenService on the isolated profile");

    assert_variants_installed(&service);
    let initial_history = service.list_history().expect("initial history").len();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");

    let legs = [("a1", VARIANT_A), ("b1", VARIANT_B), ("a2", VARIANT_A)];
    let mut sessions = Vec::new();
    for (leg, variant) in legs {
        sessions.push(run_leg(&service, &fixture, leg, variant, &runtime));
    }

    let unique: HashSet<&String> = sessions.iter().collect();
    assert_eq!(unique.len(), 3, "each leg must create its own session");
    assert_eq!(
        service.list_history().expect("final history").len(),
        initial_history + 3,
        "only this run's three sessions may be added to the isolated library"
    );

    // Final state stays on the first model, and both generations remain ready.
    let catalog: Value = service.list_asr_models();
    assert_eq!(catalog["selected"].as_str(), Some(VARIANT_A));
    assert_variants_installed(&service);
}
