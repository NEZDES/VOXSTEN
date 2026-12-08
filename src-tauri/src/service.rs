//! Shell-agnostic application service powering the Flutter FFI bridge (and
//! testable headless without Tauri or a window).

use std::{
    collections::HashMap,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Sender},
    },
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    asr_compare, capture_target, diarization,
    domain::{
        SourceTrack, TranscriptSegment, Transcription, TranscriptionKind, TranscriptionStatus,
        suppress_microphone_echo,
    },
    drive_outbox,
    export::{self, ExportFormat},
    external_asr, finalization, gguf_runtime, google_drive, gpu_runtime, legacy_import,
    live::{self, ArchiveFormat, LiveCapture, LiveSource, LiveStatus, clamp_gain},
    model_manager::{self, ModelManager, ModelStatus, ModelVariant, VariantInfo},
    pipeline::{LiveScanner, NativeFileProcessor},
    profile_identity::{self, ResolvedProfile},
    profiles,
    queue::{FileProcessor, process_next},
    secret_store, sidecar_asr,
    storage::Store,
    summarization, summary_profiles, webview_prefs,
};

#[cfg(windows)]
use crate::{
    playback::{AudioPlayer, PlaybackStatus},
    win_shell::{self, WinShell, WriterLock},
};

#[cfg(not(windows))]
#[derive(Clone, Debug, Default, Serialize)]
pub struct PlaybackStatus {
    pub path: Option<String>,
    pub playing: bool,
    pub position_seconds: f64,
    pub duration_seconds: f64,
    pub error: Option<String>,
}

pub trait EventSink: Send + Sync + 'static {
    fn emit(&self, event: &str, payload: Value);
}

pub struct NoopSink;
impl EventSink for NoopSink {
    fn emit(&self, _event: &str, _payload: Value) {}
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPreferences {
    pub theme: String,
    pub locale: String,
    pub archive_format: ArchiveFormat,
    pub last_capture_app: Option<String>,
    pub summary_prompt: String,
    pub advanced_mode: bool,
    pub default_home_source: String,
    pub sidebar_width: f64,
    pub migrated_from_webview: bool,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            locale: "ru".into(),
            archive_format: ArchiveFormat::Ogg,
            last_capture_app: None,
            summary_prompt: summarization::DEFAULT_PROMPT.into(),
            advanced_mode: false,
            default_home_source: "microphone".into(),
            sidebar_width: 300.0,
            migrated_from_webview: false,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ServiceError {
    pub code: &'static str,
    pub message: String,
    pub diagnostics: Option<String>,
}

impl ServiceError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            diagnostics: None,
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new("internal_error", message)
    }

    pub fn invalid_args(message: impl Into<String>) -> Self {
        Self::new("invalid_arguments", message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new("not_found", message)
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new("unsupported", message)
    }
}

impl From<String> for ServiceError {
    fn from(message: String) -> Self {
        Self::internal(message)
    }
}

#[derive(Clone)]
struct ServiceRuntime {
    app_data_dir: PathBuf,
    device_config: Arc<Mutex<gpu_runtime::DeviceConfig>>,
    settings: Arc<Mutex<profiles::WorkstationSettings>>,
    external_stt: Arc<Mutex<external_asr::ExternalSttConfig>>,
    last_run: Arc<Mutex<Option<(String, String, String, Option<String>)>>>,
    shared_processor: Arc<Mutex<Option<NativeFileProcessor>>>,
    shared_processor_gen: Arc<AtomicU64>,
}

impl ServiceRuntime {
    fn is_external_network_allowed(&self, target_url: Option<&str>) -> bool {
        let allow_external = self
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .allow_external_network;
        if allow_external {
            return true;
        }
        match target_url {
            Some(url) => summary_profiles::endpoint_is_loopback(url),
            None => false,
        }
    }

    fn unload_asr_resources(&self) {
        self.shared_processor_gen.fetch_add(1, Ordering::AcqRel);
        let mut guard = self.shared_processor.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
        sidecar_asr::unload_sidecar();
    }
}

#[derive(Default)]
struct CompareTaskState(Mutex<Option<(String, Arc<AtomicBool>)>>);

struct CompareClaim<'a>(&'a CompareTaskState);
impl Drop for CompareClaim<'_> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.0.0.lock() {
            *guard = None;
        }
    }
}

struct LiveServiceState {
    lifecycle: Mutex<()>,
    capture: Arc<Mutex<Option<Arc<Mutex<LiveCapture>>>>>,
    handle: Arc<Mutex<Option<live::platform::CaptureHandle>>>,
    inference_stop: Arc<Mutex<Option<Sender<()>>>>,
    inference_thread: Arc<Mutex<Option<std::thread::JoinHandle<()>>>>,
    error: Arc<Mutex<Option<String>>>,
    model_ready: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
    paused: Arc<AtomicBool>,
    finalizing: AtomicBool,
    finalization_cancel: Mutex<Option<(String, Arc<AtomicBool>)>>,
}

impl LiveServiceState {
    fn new() -> Self {
        Self {
            lifecycle: Mutex::new(()),
            capture: Arc::new(Mutex::new(None)),
            handle: Arc::new(Mutex::new(None)),
            inference_stop: Arc::new(Mutex::new(None)),
            inference_thread: Arc::new(Mutex::new(None)),
            error: Arc::new(Mutex::new(None)),
            model_ready: Arc::new(AtomicBool::new(false)),
            generation: Arc::new(AtomicU64::new(0)),
            paused: Arc::new(AtomicBool::new(false)),
            finalizing: AtomicBool::new(false),
            finalization_cancel: Mutex::new(None),
        }
    }

    /// Serialises model/backend reconfiguration against the live lifecycle.
    ///
    /// Holding the returned guard makes "nothing is recording or finalizing"
    /// atomic with the caller's mutation, so a start cannot slip in between the
    /// check and the write. The lock order matches `start_live`
    /// (inference gate, then lifecycle, then capture): callers of this guard
    /// must not already hold the inference gate.
    fn reconfiguration_guard(&self) -> Result<std::sync::MutexGuard<'_, ()>, ServiceError> {
        let guard = self
            .lifecycle
            .try_lock()
            .map_err(|_| ServiceError::internal("live lifecycle transition in progress"))?;
        if self.finalizing.load(Ordering::SeqCst) {
            return Err(ServiceError::internal("recording is finalizing"));
        }
        if self
            .capture
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
        {
            return Err(ServiceError::internal(
                "Stop the active recording before changing ASR settings",
            ));
        }
        Ok(guard)
    }
}

#[derive(serde::Serialize)]
struct AsrModelCatalogPayload {
    selected: &'static str,
    variants: Vec<VariantInfo>,
}

#[derive(serde::Deserialize)]
#[derive(serde::Serialize)]
struct RecordShortcutPayload {
    enabled: bool,
    accelerator: Option<String>,
    warning: Option<String>,
}

pub struct VoxstenService {
    profile: ResolvedProfile,
    sink: Arc<dyn EventSink>,
    store: Arc<Mutex<Store>>,
    models: ModelManager,
    runtime: ServiceRuntime,
    inference: Arc<Mutex<()>>,
    compare_task: Arc<CompareTaskState>,
    summary_task: Mutex<Option<(String, Arc<AtomicBool>, Option<tokio::sync::oneshot::Sender<()>>)>>,
    live: Arc<LiveServiceState>,
    worker_tx: Sender<()>,
    #[cfg(windows)]
    playback: Arc<Mutex<AudioPlayer>>,
    #[cfg(windows)]
    win_shell: Option<WinShell>,
    #[cfg(windows)]
    _writer_lock: Option<WriterLock>,
}

/// Startup decisions for one service instance, kept as pure policy so hosts can
/// prove what they ask for without opening a profile.
///
/// The exclusive Windows writer lock is tied to shell ownership alone: a host
/// that starts the engine serialises against every other writer on the same
/// profile, even when it opts out of automatic Drive uploads. The automatic
/// Drive outbox is a separate opt-in and an isolated root can never enable it:
/// interrupted jobs there would otherwise upload preview or old audio to the
/// owner's real Drive folder without consent (AGY §8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StartupPlan {
    writer_lock: bool,
    drive_outbox: bool,
}

fn plan_startup(start_shell: bool, isolated: bool, resume_drive_outbox: bool) -> StartupPlan {
    StartupPlan {
        writer_lock: start_shell,
        drive_outbox: start_shell && resume_drive_outbox && !isolated,
    }
}

/// Stable, path-free error code for an unusable caller-supplied seed. The UI
/// contract compares codes, so it must not change with the host path or the
/// failing artifact.
const ESSENTIAL_SEED_ERROR_CODE: &str = "essential_seed_invalid";
const ESSENTIAL_SEED_ERROR_MESSAGE: &str = "The bundled essential model seed is missing or failed verification; no model was marked ready.";

/// Installs the explicit essential-model seed the host handed over.
///
/// `None` means the platform staged no payload: nothing is scanned, copied or
/// marked ready, which preserves the pre-seed behaviour. A supplied seed is
/// still fully pinned-verified by the installer, which fails closed without
/// overwriting existing model files or publishing the readiness marker. The
/// detailed cause is kept in the local debug log because the UI-facing message
/// must never leak the host-private seed path.
fn install_essential_seed(
    profile: &ResolvedProfile,
    essential_seed_source: Option<&Path>,
) -> Result<(), ServiceError> {
    let Some(source) = essential_seed_source else {
        return Ok(());
    };
    if let Err(error) =
        model_manager::install_essential_seed_if_missing(source, &profile.models_dir)
    {
        crate::debug_log(
            &profile.data_dir.join("gigaam-debug.log"),
            &format!("essential model seed install failed: {error:#}"),
        );
        return Err(ServiceError::new(
            ESSENTIAL_SEED_ERROR_CODE,
            ESSENTIAL_SEED_ERROR_MESSAGE,
        ));
    }
    Ok(())
}

impl VoxstenService {
    pub fn create(start_shell: bool, sink: Arc<dyn EventSink>) -> Result<Arc<Self>, ServiceError> {
        let profile = profile_identity::resolve_profile()
            .map_err(|e| ServiceError::internal(format!("Profile resolution failed: {e}")))?;
        Self::create_with_profile(profile, start_shell, sink)
    }

    /// Creates the service on an already resolved profile. The Flutter FFI
    /// boundary passes the fail-closed preview profile here so no live lookup
    /// happens inside the service.
    pub fn create_with_profile(
        profile: ResolvedProfile,
        start_shell: bool,
        sink: Arc<dyn EventSink>,
    ) -> Result<Arc<Self>, ServiceError> {
        Self::create_with_profile_and_seed(profile, start_shell, sink, None)
    }

    /// Creates the service like [`Self::create_with_profile`] and, when the
    /// platform host supplies one, installs a trusted essential-model seed
    /// before anything else is created.
    ///
    /// This keeps the historical startup policy and is equivalent to
    /// [`Self::create_with_profile_options`] with `resume_drive_outbox = true`:
    /// a live shell still resumes the Drive outbox and an isolated root still
    /// never does.
    pub fn create_with_profile_and_seed(
        profile: ResolvedProfile,
        start_shell: bool,
        sink: Arc<dyn EventSink>,
        essential_seed_source: Option<&Path>,
    ) -> Result<Arc<Self>, ServiceError> {
        Self::create_with_profile_options(profile, start_shell, sink, essential_seed_source, true)
    }

    /// Full startup control for platform hosts that own the shell and the
    /// automatic Drive outbox independently.
    ///
    /// `start_shell` starts the engine and, on Windows, takes the same
    /// exclusive profile writer lock as every other writer, so a second shell
    /// cannot open the SQLite store or the outbox concurrently. The lock is
    /// never weakened to keep uploads stopped.
    ///
    /// `resume_drive_outbox` only controls whether this instance starts the
    /// automatic Drive upload worker. `false` keeps the shell and writer lock
    /// active while leaving interrupted queued uploads stopped, which is what
    /// the production Windows host needs; `true` preserves the old automatic
    /// resume for live profiles. An isolated root ignores `true` and never
    /// resumes the outbox (AGY §8).
    ///
    /// `seed` is an explicit host path (Android: the app's private `filesDir`);
    /// this function never searches for, defaults to or scans a payload
    /// directory, and `None` keeps the previous behaviour exactly. A supplied
    /// seed is installed while the exclusive profile writer lock is held (the
    /// Windows lock is acquired first, like any other profile write), before
    /// the SQLite store, the model manager and the pending-file worker exist,
    /// so no download, variant selection or queued transcription can observe a
    /// half-installed generation. A seed that fails pinned verification stops
    /// creation with a stable path-free error and leaves existing model assets
    /// and readiness markers untouched.
    pub fn create_with_profile_options(
        profile: ResolvedProfile,
        start_shell: bool,
        sink: Arc<dyn EventSink>,
        seed: Option<&Path>,
        resume_drive_outbox: bool,
    ) -> Result<Arc<Self>, ServiceError> {
        let plan = plan_startup(start_shell, profile.isolated, resume_drive_outbox);

        #[cfg(windows)]
        let writer_lock = if plan.writer_lock {
            Some(
                WriterLock::acquire(&profile.data_dir)
                    .map_err(|e| ServiceError::new("profile_locked", e))?,
            )
        } else {
            None
        };
        #[cfg(not(windows))]
        let _ = plan.writer_lock;

        std::fs::create_dir_all(&profile.data_dir)
            .map_err(|e| ServiceError::internal(format!("Cannot create data_dir: {e}")))?;
        std::fs::create_dir_all(&profile.logs_dir)
            .map_err(|e| ServiceError::internal(format!("Cannot create logs_dir: {e}")))?;

        install_essential_seed(&profile, seed)?;

        let mut store = Store::open(profile.data_dir.join("gigaam.sqlite3"))
            .map_err(|e| ServiceError::internal(format!("Database open failed: {e}")))?;
        store
            .recover_interrupted(crate::now_ms())
            .map_err(|e| ServiceError::internal(format!("Database recovery failed: {e}")))?;

        let device_cfg = store
            .get_setting("asr_device_config_v1")
            .map_err(|e| ServiceError::internal(e.to_string()))?
            .and_then(|s| serde_json::from_str::<gpu_runtime::DeviceConfig>(&s).ok())
            .unwrap_or_default();
        let ws_settings = store
            .get_setting("workstation_settings_v1")
            .map_err(|e| ServiceError::internal(e.to_string()))?
            .and_then(|s| serde_json::from_str::<profiles::WorkstationSettings>(&s).ok())
            .unwrap_or_default();
        let mut ext_cfg = store
            .get_setting("external_stt_config_v1")
            .map_err(|e| ServiceError::internal(e.to_string()))?
            .and_then(|s| serde_json::from_str::<external_asr::ExternalSttConfig>(&s).ok())
            .unwrap_or_default();
        ext_cfg.has_api_key = external_asr::has_api_key();

        let persisted_shortcut = store
            .get_setting("record_shortcut_v1")
            .map_err(|e| ServiceError::internal(e.to_string()))?;

        let runtime = ServiceRuntime {
            app_data_dir: profile.data_dir.clone(),
            device_config: Arc::new(Mutex::new(device_cfg)),
            settings: Arc::new(Mutex::new(ws_settings)),
            external_stt: Arc::new(Mutex::new(ext_cfg)),
            last_run: Arc::new(Mutex::new(None)),
            shared_processor: Arc::new(Mutex::new(None)),
            shared_processor_gen: Arc::new(AtomicU64::new(0)),
        };

        let store = Arc::new(Mutex::new(store));
        let model_dir = profile.models_dir.clone();
        let inference = Arc::new(Mutex::new(()));
        let worker_tx = start_service_worker(
            store.clone(),
            model_dir.clone(),
            inference.clone(),
            runtime.clone(),
            sink.clone(),
        );
        let _ = worker_tx.send(());

        if plan.drive_outbox {
            drive_outbox::start_worker_with_sink(profile.data_dir.clone(), sink.clone());
        }

        #[cfg(windows)]
        let win_shell = if start_shell {
            let shell = WinShell::start(&profile, sink.clone())
                .map_err(|e| ServiceError::internal(format!("WinShell init failed: {e}")))?;
            if let Some(raw_sc) = persisted_shortcut {
                if let Ok(v) = serde_json::from_str::<Value>(&raw_sc) {
                    let enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false);
                    let accel = v
                        .get("accelerator")
                        .and_then(|x| x.as_str())
                        .map(str::to_owned);
                    if enabled {
                        let _ = shell.shortcut_set(true, accel);
                    }
                }
            }
            Some(shell)
        } else {
            let _ = persisted_shortcut;
            None
        };

        #[cfg(not(windows))]
        let _ = persisted_shortcut;

        let log_path = profile.data_dir.join("gigaam-debug.log");
        crate::debug_log(&log_path, &format!("flutter service started {}", crate::BUILD_TAG));

        Ok(Arc::new(Self {
            profile,
            sink: sink.clone(),
            store,
            models: ModelManager::new(model_dir),
            runtime,
            inference,
            compare_task: Arc::new(CompareTaskState::default()),
            summary_task: Mutex::new(None),
            live: Arc::new(LiveServiceState::new()),
            worker_tx,
            #[cfg(windows)]
            playback: Arc::new(Mutex::new(AudioPlayer::new(sink))),
            #[cfg(windows)]
            win_shell,
            #[cfg(windows)]
            _writer_lock: writer_lock,
        }))
    }

    pub fn profile(&self) -> &ResolvedProfile {
        &self.profile
    }

    pub fn emit_event(&self, event: &str, payload: Value) {
        self.sink.emit(event, payload);
    }

    fn debug_log_path(&self) -> PathBuf {
        self.profile.data_dir.join("gigaam-debug.log")
    }

    fn lock_store(&self) -> Result<std::sync::MutexGuard<'_, Store>, ServiceError> {
        self.store
            .lock()
            .map_err(|_| ServiceError::internal("database lock is poisoned"))
    }

    fn begin_summary(&self, id: &str) -> Result<(Arc<AtomicBool>, tokio::sync::oneshot::Receiver<()>), ServiceError> {
        let mut task = self
            .summary_task
            .lock()
            .map_err(|_| ServiceError::internal("Ошибка суммаризации"))?;
        if task.is_some() {
            return Err(ServiceError::internal("Суммаризация уже выполняется"));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = tokio::sync::oneshot::channel();
        *task = Some((id.to_owned(), cancel.clone(), Some(tx)));
        Ok((cancel, rx))
    }

    fn end_summary(&self) {
        if let Ok(mut task) = self.summary_task.lock() {
            *task = None;
        }
    }

    pub fn cancel_summary(&self, id: &str) -> Result<(), ServiceError> {
        let mut task = self
            .summary_task
            .lock()
            .map_err(|_| ServiceError::internal("Ошибка суммаризации"))?;
        if let Some((active, cancel, signal)) = task.as_mut() {
            if active == id {
                cancel.store(true, Ordering::Release);
                if let Some(sig) = signal.take() {
                    let _ = sig.send(());
                }
            }
        }
        Ok(())
    }

    // ---- Bootstrap / Paths / Preferences ----

    pub fn get_app_paths(&self) -> ResolvedProfile {
        self.profile.clone()
    }

    pub fn get_ui_preferences(&self) -> Result<UiPreferences, ServiceError> {
        let existing = self
            .lock_store()?
            .get_setting("ui_preferences_v1")
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        if let Some(raw) = existing {
            if let Ok(prefs) = serde_json::from_str::<UiPreferences>(&raw) {
                return Ok(prefs);
            }
        }

        let mut prefs = UiPreferences::default();
        let migrated = webview_prefs::read_webview_prefs(&self.profile.local_data_dir);
        if !migrated.is_empty() {
            if let Some(theme) = migrated.theme {
                prefs.theme = theme;
            }
            if let Some(fmt) = migrated.archive_format {
                prefs.archive_format = match fmt.as_str() {
                    "flac" => ArchiveFormat::Flac,
                    "wav" => ArchiveFormat::Wav,
                    "mp3" => ArchiveFormat::Mp3,
                    _ => ArchiveFormat::Ogg,
                };
            }
            if let Some(app) = migrated.last_capture_app {
                prefs.last_capture_app = Some(app);
            }
            if let Some(prompt) = migrated.summary_prompt {
                prefs.summary_prompt = prompt;
            }
            prefs.migrated_from_webview = true;
            let json = serde_json::to_string(&prefs)
                .map_err(|e| ServiceError::internal(e.to_string()))?;
            self.lock_store()?
                .set_setting("ui_preferences_v1", &json)
                .map_err(|e| ServiceError::internal(e.to_string()))?;
        }
        Ok(prefs)
    }

    pub fn save_ui_preferences(&self, prefs: UiPreferences) -> Result<UiPreferences, ServiceError> {
        if !matches!(prefs.theme.as_str(), "system" | "dark" | "light") {
            return Err(ServiceError::invalid_args("Invalid theme"));
        }
        if !matches!(prefs.locale.as_str(), "ru" | "en") {
            return Err(ServiceError::invalid_args("Invalid locale"));
        }
        let json = serde_json::to_string(&prefs)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        self.lock_store()?
            .set_setting("ui_preferences_v1", &json)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        Ok(prefs)
    }

    // ---- History / Queue / Folders ----

    pub fn enqueue_files(&self, paths: Vec<String>) -> Result<Vec<Transcription>, ServiceError> {
        let ext = self
            .runtime
            .external_stt
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let model_id = if ext.enabled {
            format!("external:{}", ext.model)
        } else {
            self.models.selected().id().to_owned()
        };
        let mut queued = Vec::with_capacity(paths.len());
        for path_str in paths {
            let path = PathBuf::from(path_str);
            let metadata = std::fs::metadata(&path)
                .map_err(|e| ServiceError::invalid_args(e.to_string()))?;
            if !metadata.is_file() {
                return Err(ServiceError::invalid_args(format!(
                    "not a file: {}",
                    path.display()
                )));
            }
            let created_ms = crate::now_ms();
            let source_filename = path
                .file_name()
                .and_then(|v| v.to_str())
                .ok_or_else(|| ServiceError::invalid_args("source filename is not valid UTF-8"))?
                .to_owned();
            let path_str = path.to_string_lossy().into_owned();
            queued.push(Transcription {
                id: crate::new_id(),
                kind: TranscriptionKind::File,
                source_filename,
                source_path: path_str.clone(),
                source_size_bytes: metadata.len(),
                source_modified_ms: metadata
                    .modified()
                    .ok()
                    .and_then(|v| v.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|v| v.as_millis() as i64)
                    .unwrap_or(created_ms),
                created_ms,
                started_ms: None,
                completed_ms: None,
                status: TranscriptionStatus::Queued,
                duration_seconds: None,
                model_version: model_id.clone(),
                error: None,
                audio_path: Some(path_str),
                completed_chunks: 0,
                total_chunks: None,
                queue_visible: true,
            });
        }
        self.lock_store()?
            .enqueue_batch(&queued)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        Ok(queued)
    }

    pub fn start_transcription(&self, id: &str) -> Result<(), ServiceError> {
        self.lock_store()?
            .request_start(id)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        self.worker_tx
            .send(())
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn list_queue(&self) -> Result<Vec<Transcription>, ServiceError> {
        self.lock_store()?
            .list_queue()
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn list_history(&self) -> Result<Vec<Transcription>, ServiceError> {
        self.lock_store()?
            .list_history()
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn search_history(&self, query: &str) -> Result<Vec<Transcription>, ServiceError> {
        self.lock_store()?
            .search(query)
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn get_segments(&self, id: &str) -> Result<Vec<TranscriptSegment>, ServiceError> {
        let segments = self
            .lock_store()?
            .segments(id)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        Ok(suppress_microphone_echo(segments))
    }

    pub async fn cancel_transcription(&self, id: String) -> Result<(), ServiceError> {
        self.lock_store()?
            .request_cancel(&id, crate::now_ms())
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        if let Some((session, cancel)) = self
            .live
            .finalization_cancel
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            if session == &id {
                cancel.store(true, Ordering::Release);
            }
        }
        let active_capture = self
            .live
            .capture
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .cloned();
        let active_live = active_capture.is_some_and(|c| {
            c.lock().unwrap_or_else(|e| e.into_inner()).id == id
        });
        if active_live && !self.live.finalizing.load(Ordering::SeqCst) {
            let _ = self.stop_live().await?;
        }
        Ok(())
    }

    pub fn retry_transcription(&self, id: &str) -> Result<(), ServiceError> {
        let is_live = self
            .lock_store()?
            .get(id)
            .map_err(|e| ServiceError::internal(e.to_string()))?
            .is_some_and(|r| r.kind == TranscriptionKind::Live);
        if is_live {
            let mixed = self.mixed_session_audio(id)?;
            self.lock_store()?
                .set_audio_path(id, Some(&mixed))
                .map_err(|e| ServiceError::internal(e.to_string()))?;
        }
        self.lock_store()?
            .reset_for_retry(id)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        self.worker_tx
            .send(())
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn remove_queue_item(&self, id: &str) -> Result<(), ServiceError> {
        self.lock_store()?
            .remove_from_queue(id, crate::now_ms())
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn delete_history(&self, id: &str) -> Result<(), ServiceError> {
        if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") {
            return Err(ServiceError::invalid_args("invalid transcription ID"));
        }
        let directory = self.profile.data_dir.join("live").join(id);
        // Validate and delete the row while holding the store lock. A worker
        // cannot move the row to an active state between the two steps, and a
        // rejected DB delete leaves the archived audio untouched.
        {
            let mut store = self.lock_store()?;
            let record = store
                .get(id)
                .map_err(|e| ServiceError::internal(e.to_string()))?
                .ok_or_else(|| ServiceError::not_found("transcription not found"))?;
            if matches!(
                record.status,
                TranscriptionStatus::Queued
                    | TranscriptionStatus::Preparing
                    | TranscriptionStatus::Transcribing
            ) {
                return Err(ServiceError::invalid_args(
                    "active transcription cannot be deleted",
                ));
            }
            store
                .delete_history(id)
                .map_err(|e| ServiceError::internal(e.to_string()))?;
        }
        // The row is committed as deleted, so the directory is now unreferenced.
        // A cleanup failure must not resurrect or orphan a surviving row; it is
        // logged and the delete still succeeds.
        if directory.exists() {
            if let Err(error) = std::fs::remove_dir_all(&directory) {
                crate::debug_log(
                    &self.debug_log_path(),
                    &format!("delete_history: could not remove {}: {error}", directory.display()),
                );
            }
        }
        Ok(())
    }

    pub fn load_organization(&self) -> Result<Value, ServiceError> {
        self.lock_store()?
            .load_organization()
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn save_organization(&self, nodes: Value, previous: Value) -> Result<(), ServiceError> {
        self.lock_store()?
            .save_organization_if_unchanged(previous, nodes)
            .map_err(ServiceError::internal)
    }

    // ---- Live capture & shell controls ----

    pub fn list_microphones(&self) -> Result<Vec<String>, ServiceError> {
        live::platform::microphones().map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn supports_application_capture(&self) -> bool {
        cfg!(windows)
    }

    pub fn list_capture_apps(&self) -> Result<Vec<capture_target::CaptureApp>, ServiceError> {
        capture_target::applications().map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn start_live(
        &self,
        source: LiveSource,
        application: Option<capture_target::CaptureIdentity>,
        microphone: String,
        archive_format: Option<ArchiveFormat>,
        live_name: Option<String>,
        mic_gain: f32,
    ) -> Result<LiveStatus, ServiceError> {
        let _inference = self
            .inference
            .try_lock()
            .map_err(|_| ServiceError::internal("Another ASR task is active"))?;
        let _lifecycle = self
            .live
            .lifecycle
            .try_lock()
            .map_err(|_| ServiceError::internal("live lifecycle transition in progress"))?;
        if self.live.finalizing.load(Ordering::SeqCst) {
            return Err(ServiceError::internal("previous recording is finalizing"));
        }
        if self
            .live
            .capture
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
        {
            return Err(ServiceError::internal("recording already active"));
        }
        *self.live.error.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.live.model_ready.store(false, Ordering::Relaxed);
        let log_path = self.debug_log_path();
        if std::fs::metadata(&log_path).map(|m| m.len()).unwrap_or(0) > 512 * 1024 {
            let _ = std::fs::remove_file(&log_path);
        }
        crate::debug_log(&log_path, "start_live begin");

        if self
            .lock_store()?
            .has_active()
            .map_err(|e| ServiceError::internal(e.to_string()))?
        {
            return Err(ServiceError::internal("another transcription is active"));
        }

        let mut variant = self.models.selected();
        if variant.is_sidecar_rnnt() {
            if model_manager::variant_ready(&self.models.directory(), ModelVariant::V3E2eCtcInt8) {
                variant = ModelVariant::V3E2eCtcInt8;
            } else {
                return Err(ServiceError::internal(
                    "Live-транскрибация требует локальной CTC-модели (установите v3_e2e_ctc.int8)",
                ));
            }
        } else if !self.models.status().installed {
            return Err(ServiceError::internal(format!(
                "Model {} is not installed",
                variant.id()
            )));
        }

        let selected_application = if source.needs_application() {
            let target = application.ok_or_else(|| {
                ServiceError::invalid_args("Select a running application before recording")
            })?;
            capture_target::verify(&target).map_err(|e| ServiceError::internal(e.to_string()))?;
            Some(target)
        } else {
            None
        };

        // Every acceptance check above has passed, so this start will not be
        // rejected: only now is it safe to drop the shared ASR resources.
        self.runtime.unload_asr_resources();

        let started_ms = crate::now_ms();
        let id = crate::new_live_id(started_ms);
        let directory = self.profile.data_dir.join("live").join(&id);
        let keep_audio = self
            .runtime
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keep_audio;
        let mut capture_state = LiveCapture::new(
            id.clone(),
            started_ms,
            source,
            (!microphone.is_empty()).then_some(microphone),
            keep_audio,
            archive_format.unwrap_or_default(),
            mic_gain,
            directory,
            Some(log_path.clone()),
        );
        capture_state.target_application = selected_application;
        capture_state
            .initialize_paths()
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        let capture = Arc::new(Mutex::new(capture_state));
        let source_filename = live_name
            .filter(|name| {
                !name.trim().is_empty()
                    && name.chars().count() <= 240
                    && !name.contains(['\r', '\n'])
            })
            .unwrap_or_else(|| format!("Live session {}", crate::live_timestamp(started_ms)));
        let transcription = Transcription {
            id,
            kind: TranscriptionKind::Live,
            source_filename,
            source_path: String::new(),
            source_size_bytes: 0,
            source_modified_ms: started_ms,
            created_ms: started_ms,
            started_ms: Some(started_ms),
            completed_ms: None,
            status: TranscriptionStatus::Transcribing,
            duration_seconds: None,
            model_version: variant.id().into(),
            error: None,
            audio_path: None,
            completed_chunks: 0,
            total_chunks: None,
            queue_visible: true,
        };
        self.lock_store()?
            .insert_live_session(&transcription)
            .map_err(|e| ServiceError::internal(e.to_string()))?;

        let handle = match live::platform::start(capture.clone()) {
            Ok(handle) => handle,
            Err(error) => {
                let mut store = self.lock_store()?;
                let _ = store.fail_if_not_cancelled(
                    &transcription.id,
                    &error.to_string(),
                    crate::now_ms(),
                );
                return Err(ServiceError::internal(error.to_string()));
            }
        };
        let status = capture.lock().unwrap_or_else(|e| e.into_inner()).status();
        *self.live.capture.lock().unwrap_or_else(|e| e.into_inner()) = Some(capture.clone());
        *self.live.handle.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);
        crate::debug_log(&log_path, "capture threads spawned");

        let store = self.store.clone();
        let model_dir = self.models.directory();
        let (stop_tx, stop_rx) = mpsc::channel();
        let live_id = transcription.id.clone();
        let live_error = self.live.error.clone();
        let live_ready = self.live.model_ready.clone();
        let live_gen = self.live.generation.clone();
        let my_gen = self.live.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let runtime_for_live = self.runtime.clone();

        let inference_thread = std::thread::spawn(move || {
            let log = |message: &str| crate::debug_log(&log_path, message);
            let mut mic_scanner = match LiveScanner::new() {
                Ok(scanner) => scanner,
                Err(error) => {
                    *live_error.lock().unwrap() = Some(error.to_string());
                    log("inference thread: scanner init failed");
                    return;
                }
            };
            let mut system_scanner = match LiveScanner::new() {
                Ok(scanner) => scanner,
                Err(error) => {
                    *live_error.lock().unwrap() = Some(error.to_string());
                    log("inference thread: scanner init failed");
                    return;
                }
            };
            log("model load begin");
            let load_started = std::time::Instant::now();
            let device_cfg = runtime_for_live.device_config.lock().unwrap().clone();
            let settings_snap = runtime_for_live.settings.lock().unwrap().clone();
            let cuda_dir = gpu_runtime::cuda_runtime_dir(&runtime_for_live.app_data_dir);
            let mut processor = match NativeFileProcessor::load_live_with_config(
                &model_dir,
                variant,
                device_cfg,
                Some(&cuda_dir),
            ) {
                Ok(p) => p,
                Err(err) => {
                    *live_error.lock().unwrap() =
                        Some(format!("Ошибка загрузки ASR-модели: {err}"));
                    log(&format!("model load FAILED: {err:#}"));
                    return;
                }
            };
            processor.set_punctuation_mode(settings_snap.punctuation);
            *runtime_for_live.last_run.lock().unwrap() = Some((
                "native-ort".to_string(),
                processor.provider().to_string(),
                processor.device_name().to_string(),
                processor.fallback_reason().map(str::to_string),
            ));
            log(&format!(
                "model load done in {}s on {}",
                load_started.elapsed().as_secs(),
                processor.provider()
            ));
            live_ready.store(true, Ordering::Relaxed);
            if live_gen.load(Ordering::Relaxed) != my_gen {
                log("stale generation after load, exit");
                return;
            }
            let mut mic_emitted = 0.0;
            let mut system_emitted = 0.0;
            let mut mic_quiet = 0.0;
            let mut system_quiet = 0.0;
            let mut previous_fed = (0_usize, 0_usize);
            loop {
                if live_gen.load(Ordering::Relaxed) != my_gen {
                    break;
                }
                let stopping = stop_rx.try_recv().is_ok();
                if store
                    .lock()
                    .unwrap()
                    .is_cancelled(&live_id)
                    .unwrap_or(false)
                {
                    break;
                }
                let (mic_tail, sys_tail, mic_from, sys_from, mic_empty, sys_empty) = {
                    let capture = capture.lock().unwrap();
                    let mic_end = capture.microphone_base_sample + capture.microphone.len();
                    let sys_end = capture.system_base_sample + capture.system.len();
                    let mic_from = mic_scanner
                        .fed_input()
                        .max(capture.microphone_base_sample)
                        .min(mic_end);
                    let sys_from = system_scanner
                        .fed_input()
                        .max(capture.system_base_sample)
                        .min(sys_end);
                    let mic_tail = capture.microphone
                        [mic_from - capture.microphone_base_sample..]
                        .to_vec();
                    let sys_tail = capture.system
                        [sys_from - capture.system_base_sample..]
                        .to_vec();
                    let mic_empty = capture.microphone.is_empty();
                    let sys_empty = capture.system.is_empty();
                    (mic_tail, sys_tail, mic_from, sys_from, mic_empty, sys_empty)
                };
                if let Err(error) = mic_scanner.push(&mic_tail, mic_from) {
                    *live_error.lock().unwrap() = Some(error.to_string());
                    return;
                }
                if let Err(error) = system_scanner.push(&sys_tail, sys_from) {
                    *live_error.lock().unwrap() = Some(error.to_string());
                    return;
                }
                let fed = (mic_scanner.fed_input(), system_scanner.fed_input());
                if stopping {
                    if let Err(error) = mic_scanner.finish().and_then(|()| system_scanner.finish())
                    {
                        *live_error.lock().unwrap() = Some(error.to_string());
                        return;
                    }
                } else if fed == previous_fed {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    continue;
                }
                previous_fed = fed;
                for (scanner, track, emitted, quiet) in [
                    (
                        &mut mic_scanner,
                        SourceTrack::Microphone,
                        &mut mic_emitted,
                        &mut mic_quiet,
                    ),
                    (
                        &mut system_scanner,
                        SourceTrack::System,
                        &mut system_emitted,
                        &mut system_quiet,
                    ),
                ] {
                    if (track == SourceTrack::Microphone && mic_empty)
                        || (track == SourceTrack::System && sys_empty)
                    {
                        continue;
                    }
                    let next_index = match store.lock().unwrap().segments(&live_id) {
                        Ok(value) => value.len(),
                        Err(error) => {
                            *live_error.lock().unwrap() = Some(error.to_string());
                            return;
                        }
                    };
                    match processor.transcribe_live_ready(
                        scanner, &live_id, track, next_index, *emitted, *quiet, stopping,
                    ) {
                        Ok((segments, next_emitted, next_quiet)) => {
                            let mut storage = store.lock().unwrap();
                            for segment in segments {
                                if let Err(error) = storage.append_segment(&segment) {
                                    *live_error.lock().unwrap() = Some(error.to_string());
                                    return;
                                }
                            }
                            *emitted = next_emitted;
                            *quiet = next_quiet;
                        }
                        Err(error) => {
                            *live_error.lock().unwrap() = Some(error.to_string());
                            return;
                        }
                    }
                }
                if stopping {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1000));
            }
            log("inference loop exit");
        });
        *self
            .live
            .inference_stop
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(stop_tx);
        *self
            .live
            .inference_thread
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(inference_thread);
        Ok(status)
    }

    pub fn live_status(&self) -> Option<LiveStatus> {
        let capture = self
            .live
            .capture
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .cloned()?;
        let mut status = capture.lock().unwrap_or_else(|e| e.into_inner()).status();
        if let Some(error) = self
            .live
            .error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        {
            status.error = Some(error);
        }
        status.model_ready = self.live.model_ready.load(Ordering::Relaxed);
        status.paused = self.live.paused.load(Ordering::Relaxed);
        Some(status)
    }

    pub fn pause_live(&self) -> Result<(), ServiceError> {
        let _lifecycle = self
            .live
            .lifecycle
            .try_lock()
            .map_err(|_| ServiceError::internal("live lifecycle transition in progress"))?;
        if self.live.finalizing.load(Ordering::SeqCst) {
            return Err(ServiceError::internal("recording is finalizing"));
        }
        if self
            .live
            .capture
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_none()
        {
            return Err(ServiceError::internal("no active recording"));
        }
        if let Some(handle) = self
            .live
            .handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            handle.stop();
            self.live.paused.store(true, Ordering::Relaxed);
        }
        Ok(())
    }

    pub fn resume_live(&self) -> Result<(), ServiceError> {
        let _lifecycle = self
            .live
            .lifecycle
            .try_lock()
            .map_err(|_| ServiceError::internal("live lifecycle transition in progress"))?;
        if self.live.finalizing.load(Ordering::SeqCst) {
            return Err(ServiceError::internal("recording is finalizing"));
        }
        if self
            .live
            .handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
        {
            return Ok(());
        }
        let capture = self
            .live
            .capture
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .cloned()
            .ok_or_else(|| ServiceError::internal("no active recording"))?;
        let handle =
            live::platform::start(capture).map_err(|e| ServiceError::internal(e.to_string()))?;
        *self.live.handle.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);
        self.live.paused.store(false, Ordering::Relaxed);
        Ok(())
    }

    pub fn set_mic_gain(&self, mic_gain: f32) -> Result<(), ServiceError> {
        let gain = clamp_gain(mic_gain);
        if let Some(capture) = self
            .live
            .capture
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            capture
                .lock()
                .map_err(|_| ServiceError::internal("capture lock is poisoned"))?
                .mic_gain = gain;
        }
        // Persist the chosen gain in the workstation settings so it survives a
        // restart and is applied to the next capture session. Without this the
        // slider was a silent no-op whenever no live capture was running.
        let mut settings = self
            .runtime
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if (settings.mic_gain - gain).abs() > f32::EPSILON {
            settings.mic_gain = gain;
            let json = serde_json::to_string(&settings)
                .map_err(|e| ServiceError::internal(e.to_string()))?;
            self.lock_store()?
                .set_setting("workstation_settings_v1", &json)
                .map_err(|e| ServiceError::internal(e.to_string()))?;
            *self
                .runtime
                .settings
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = settings;
        }
        Ok(())
    }

    pub fn live_finalizing(&self) -> bool {
        self.live.finalizing.load(Ordering::SeqCst)
    }

    pub async fn stop_live(&self) -> Result<Vec<String>, ServiceError> {
        let stop_requested = std::time::Instant::now();
        let (acknowledge, acknowledgement) = tokio::sync::oneshot::channel();
        let store = self.store.clone();
        let live = self.live.clone();
        let runtime = self.runtime.clone();
        let worker_tx = self.worker_tx.clone();
        let sink = self.sink.clone();
        let log_path = self.debug_log_path();

        tokio::task::spawn_blocking(move || {
            let mut acknowledge = Some(acknowledge);
            let result = (|| -> Result<Vec<String>, String> {
                let lifecycle = live
                    .lifecycle
                    .try_lock()
                    .map_err(|_| "live lifecycle transition in progress")?;
                let _guard = finalization::FinalizationClaim::acquire(&live.finalizing)
                    .ok_or("recording is already finalizing")?;
                let capture = live
                    .capture
                    .lock()
                    .map_err(|_| "capture lock poisoned")?
                    .as_ref()
                    .cloned()
                    .ok_or("no active recording")?;
                let id = capture
                    .lock()
                    .map_err(|_| "capture lock poisoned")?
                    .id
                    .clone();
                let cancel = capture
                    .lock()
                    .map_err(|_| "capture lock poisoned")?
                    .finalization_cancel
                    .clone();
                *live.finalization_cancel.lock().unwrap() = Some((id.clone(), cancel.clone()));
                if store
                    .lock()
                    .map_err(|_| "store lock poisoned")?
                    .is_cancelled(&id)
                    .map_err(|e| e.to_string())?
                {
                    cancel.store(true, Ordering::Release);
                }
                drop(lifecycle);
                if let Some(handle) = live.handle.lock().unwrap().as_ref() {
                    handle.request_stop();
                }
                let persistence_start = store
                    .lock()
                    .map_err(|_| "store lock poisoned")?
                    .begin_live_finalization(&id, crate::now_ms())
                    .map_err(|e| e.to_string());

                let result = finalization::finish_after_acknowledgement(
                    || {
                        crate::debug_log(
                            &log_path,
                            &format!(
                                "stop_ack_ms={} session={id} persistence_started={}",
                                stop_requested.elapsed().as_millis(),
                                persistence_start.is_ok()
                            ),
                        );
                        if let Some(sender) = acknowledge.take() {
                            let _ = sender.send(Ok(Vec::new()));
                        }
                    },
                    || {
                        stop_live_blocking(
                            &store,
                            &live,
                            &worker_tx,
                            &runtime,
                            &sink,
                            &log_path,
                        )
                    },
                );
                if let Err(error) = &result {
                    {
                        let mut slot = live
                            .capture
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        if slot.as_ref().is_some_and(|c| {
                            c.lock().unwrap_or_else(|p| p.into_inner()).id == id
                        }) {
                            slot.take();
                        }
                    }
                    live.capture.clear_poison();
                    *live.error.lock().unwrap_or_else(|p| p.into_inner()) = Some(error.clone());
                    if let Ok(mut db) = store.lock() {
                        let _ = db.fail_if_not_cancelled(&id, error, crate::now_ms());
                    }
                }
                let status_result = store
                    .lock()
                    .map_err(|_| "store lock poisoned")?
                    .finish_live_finalization(&id, result.is_ok(), crate::now_ms())
                    .map_err(|e| e.to_string());
                *live.finalization_cancel.lock().unwrap() = None;
                status_result?;
                crate::debug_log(
                    &log_path,
                    &format!(
                        "stop_finalization_ms={} session={id}",
                        stop_requested.elapsed().as_millis()
                    ),
                );
                persistence_start?;
                result
            })();
            if let Some(sender) = acknowledge.take() {
                let _ = sender.send(result.clone());
            }
            if let Err(error) = result {
                crate::debug_log(&log_path, &format!("Live finalization failed: {error}"));
            }
        });

        acknowledgement
            .await
            .map_err(|_| {
                ServiceError::internal(
                    "Live finalizer stopped before acknowledging capture shutdown",
                )
            })?
            .map_err(ServiceError::internal)
    }

    pub fn record_shortcut_status(&self) -> Result<Value, ServiceError> {
        #[cfg(windows)]
        if let Some(shell) = &self.win_shell {
            let st = shell
                .shortcut_status()
                .map_err(ServiceError::internal)?;
            return Ok(json!({
                "enabled": st.enabled,
                "accelerator": st.accelerator,
                "warning": Value::Null,
            }));
        }
        Ok(json!({
            "enabled": false,
            "accelerator": Value::Null,
            "warning": Value::Null,
        }))
    }

    pub fn record_shortcut_set(
        &self,
        enabled: bool,
        accelerator: Option<String>,
    ) -> Result<Value, ServiceError> {
        #[cfg(windows)]
        {
            let shell = self.win_shell.as_ref().ok_or_else(|| {
                ServiceError::unsupported("Win32 shell not started in headless mode")
            })?;
            let status = shell
                .shortcut_set(enabled, accelerator)
                .map_err(ServiceError::internal)?;
            let persisted = json!({
                "enabled": status.enabled,
                "accelerator": status.accelerator,
            })
            .to_string();
            let _ = self
                .lock_store()?
                .set_setting("record_shortcut_v1", &persisted);
            return serde_json::to_value(RecordShortcutPayload {
                enabled: status.enabled,
                accelerator: status.accelerator,
                warning: status.warning,
            })
            .map_err(|e| ServiceError::internal(e.to_string()));
        }
        #[cfg(not(windows))]
        {
            let _ = (enabled, accelerator);
            Err(ServiceError::unsupported(
                "the record shortcut is only available on Windows",
            ))
        }
    }

    pub fn show_main_window(&self) -> Result<(), ServiceError> {
        #[cfg(windows)]
        win_shell::restore_and_focus_window(win_shell::get_main_hwnd());
        Ok(())
    }

    // ---- Transcript editing, playback, diarization & export ----

    pub fn session_audio_files(&self, id: &str) -> Result<Vec<String>, ServiceError> {
        if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") {
            return Err(ServiceError::invalid_args("invalid transcription ID"));
        }
        let record = self
            .lock_store()?
            .get(id)
            .map_err(|e| ServiceError::internal(e.to_string()))?
            .ok_or_else(|| ServiceError::not_found("transcription not found"))?;
        let mut files = Vec::new();
        let directory = self.profile.data_dir.join("live").join(id);
        if let Ok(entries) = std::fs::read_dir(&directory) {
            for entry in entries.flatten() {
                let path = entry.path();
                if matches!(
                    path.extension().and_then(|ext| ext.to_str()),
                    Some("flac" | "wav" | "mp3" | "ogg")
                ) && !live::is_mixed_archive(&path)
                {
                    files.push(path.to_string_lossy().into_owned());
                }
            }
            files.sort();
        }
        if files.is_empty() {
            if let Some(audio) = record.audio_path.clone().filter(|p| !p.is_empty()) {
                files.push(audio);
            }
        }
        if files.is_empty()
            && !record.source_path.is_empty()
            && Path::new(&record.source_path).exists()
        {
            files.push(record.source_path);
        }
        Ok(files)
    }

    pub fn mixed_session_audio(&self, id: &str) -> Result<String, ServiceError> {
        if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") {
            return Err(ServiceError::invalid_args("invalid transcription ID"));
        }
        // Mixing reads archives that an active capture/finalization may still be
        // publishing. Refuse before touching the folder, mirroring the other
        // playback/export guards.
        let record = self
            .lock_store()?
            .get(id)
            .map_err(|e| ServiceError::internal(e.to_string()))?
            .ok_or_else(|| ServiceError::not_found("transcription not found"))?;
        if matches!(
            record.status,
            TranscriptionStatus::Queued
                | TranscriptionStatus::Preparing
                | TranscriptionStatus::Transcribing
        ) {
            return Err(ServiceError::invalid_args(
                "recording is active; stop it before mixing",
            ));
        }
        let directory = self.profile.data_dir.join("live").join(id);
        // Shared with the export command: reads the timestamped manifest and
        // skips every previous mixed render, so a session is always rebuilt
        // from its archived sources in timeline order.
        let tracks = crate::audio_export::archived_track_sources(&directory)
            .map_err(|error| ServiceError::not_found(error.to_string()))?;
        if tracks.len() == 1 {
            return Ok(tracks[0].0.to_string_lossy().into_owned());
        }
        let extension = tracks
            .first()
            .and_then(|(path, _)| path.extension())
            .and_then(|extension| extension.to_str())
            .unwrap_or("wav")
            .to_ascii_lowercase();
        let output = directory.join(format!("mixed.{extension}"));
        let newest_input = tracks
            .iter()
            .filter_map(|(path, _)| std::fs::metadata(path).ok()?.modified().ok())
            .max();
        let output_fresh = std::fs::metadata(&output)
            .ok()
            .and_then(|metadata| metadata.modified().ok());
        let rebuild = match (newest_input, output_fresh) {
            (Some(input), Some(output)) => input > output,
            _ => true,
        };
        if rebuild {
            let format = match extension.as_str() {
                "flac" => ArchiveFormat::Flac,
                "mp3" => ArchiveFormat::Mp3,
                "ogg" => ArchiveFormat::Ogg,
                _ => ArchiveFormat::Wav,
            };
            let raw = output.with_extension("mix.raw.partial");
            let result = crate::pipeline::mix_mono_48k_to_raw(&tracks, &raw)
                .and_then(|_| live::encode_raw_48k(&raw, &output, format));
            let _ = std::fs::remove_file(&raw);
            if let Err(error) = result {
                crate::debug_log(
                    &self.debug_log_path(),
                    &format!("mixed_session_audio failed for {id}: {error}"),
                );
                return Err(ServiceError::internal(error.to_string()));
            }
            crate::debug_log(&self.debug_log_path(), &format!("mixed_session_audio ok for {id}"));
        }
        Ok(output.to_string_lossy().into_owned())
    }

    pub fn update_segment_text(
        &self,
        transcription_id: &str,
        index: usize,
        text: &str,
    ) -> Result<(), ServiceError> {
        let text = text.trim();
        if text.is_empty() || text.len() > 4000 {
            return Err(ServiceError::invalid_args(
                "segment text is empty or too long",
            ));
        }
        self.lock_store()?
            .update_segment_text(transcription_id, index, text)
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn update_segment_group(
        &self,
        transcription_id: &str,
        segments: Vec<(usize, String)>,
        text: &str,
    ) -> Result<(), ServiceError> {
        if text.trim().is_empty() {
            return Err(ServiceError::invalid_args("Текст не может быть пустым"));
        }
        if !self
            .lock_store()?
            .update_segment_group(transcription_id, &segments, text.trim())
            .map_err(|e| ServiceError::internal(e.to_string()))?
        {
            return Err(ServiceError::internal(
                "Текст изменился, повторите редактирование",
            ));
        }
        Ok(())
    }

    pub fn rename_transcription(&self, id: &str, name: &str) -> Result<(), ServiceError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 240 || name.contains(['\r', '\n']) {
            return Err(ServiceError::invalid_args("name is empty or too long"));
        }
        self.lock_store()?
            .rename(id, name)
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn clear_transcript(&self, id: &str) -> Result<(), ServiceError> {
        self.lock_store()?
            .clear_transcript(id)
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn rename_speaker(
        &self,
        transcription_id: &str,
        track: SourceTrack,
        old_name: Option<String>,
        new_name: &str,
    ) -> Result<(), ServiceError> {
        let name = new_name.trim();
        if name.chars().count() > 100 {
            return Err(ServiceError::invalid_args("Некорректное имя говорящего"));
        }
        self.lock_store()?
            .rename_speaker(
                transcription_id,
                track,
                old_name.as_deref(),
                (!name.is_empty()).then_some(name),
            )
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn diarize_recording(
        &self,
        id: &str,
        model_path: &str,
        speaker_count: Option<usize>,
    ) -> Result<(), ServiceError> {
        diarization::verify_speaker_model(Path::new(model_path)).map_err(|_| {
            ServiceError::invalid_args(
                "Модель говорящих не прошла проверку; загрузите поддерживаемую модель",
            )
        })?;
        let (record, segments) = {
            let db = self.lock_store()?;
            let record = db
                .get(id)
                .map_err(|_| ServiceError::internal("recording unavailable"))?
                .ok_or_else(|| ServiceError::not_found("recording not found"))?;
            if record.status != TranscriptionStatus::Completed {
                return Err(ServiceError::invalid_args(
                    "Дождитесь завершения распознавания",
                ));
            }
            let segments = db
                .segments(id)
                .map_err(|_| ServiceError::internal("transcript unavailable"))?;
            (record, segments)
        };
        let path = record.audio_path.as_deref().unwrap_or(&record.source_path);
        let speakers = diarization::analyze_file_with_count(
            Path::new(path),
            Path::new(model_path),
            &segments,
            speaker_count,
        )
        .map_err(|e| ServiceError::internal(format!("Диаризация не выполнена: {e}")))?;
        let mut db = self.lock_store()?;
        if !db
            .set_speakers_if_unchanged(&segments, &speakers)
            .map_err(|_| ServiceError::internal("could not save speaker labels"))?
        {
            return Err(ServiceError::internal(
                "Транскрипт изменился во время обработки; повторите попытку",
            ));
        }
        Ok(())
    }

    pub fn installed_diarization_model(&self) -> Option<String> {
        let path = self
            .profile
            .data_dir
            .join("diarization")
            .join("wespeaker-resnet34.onnx");
        diarization::verify_speaker_model(&path)
            .is_ok()
            .then(|| path.to_string_lossy().into_owned())
    }

    pub fn download_diarization_model(&self) -> Result<String, ServiceError> {
        let directory = self.profile.data_dir.join("diarization");
        diarization::download_speaker_model(&directory)
            .map(|p| p.to_string_lossy().into_owned())
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn get_phrase_recognition(&self) -> Result<bool, ServiceError> {
        self.lock_store()?
            .phrase_recognition()
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn set_phrase_recognition(&self, enabled: bool) -> Result<(), ServiceError> {
        self.lock_store()?
            .set_phrase_recognition(enabled)
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn export_transcription(&self, id: &str, format: &str) -> Result<String, ServiceError> {
        let segments = self
            .lock_store()?
            .segments(id)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        let segments = suppress_microphone_echo(segments);
        let format = match format {
            "txt" => ExportFormat::Txt,
            "md" | "markdown" => ExportFormat::Markdown,
            "srt" => ExportFormat::Srt,
            "vtt" => ExportFormat::Vtt,
            "json" => ExportFormat::Json,
            _ => return Err(ServiceError::invalid_args("unsupported export format")),
        };
        export::export(&segments, format).map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn save_export(&self, id: &str, format: &str, path: &str) -> Result<(), ServiceError> {
        let contents = self.export_transcription(id, format)?;
        std::fs::write(path, contents).map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn copy_to_clipboard(&self, text: &str) -> Result<(), ServiceError> {
        crate::copy_text_to_windows_clipboard(text).map_err(ServiceError::internal)
    }

    // ---- Native Playback ----

    pub fn playback_open(&self, path: &str) -> Result<PlaybackStatus, ServiceError> {
        #[cfg(windows)]
        {
            self.playback
                .lock()
                .map_err(|_| ServiceError::internal("playback lock poisoned"))?
                .open(path)
                .map_err(ServiceError::internal)
        }
        #[cfg(not(windows))]
        {
            let _ = path;
            Err(ServiceError::unsupported("WASAPI playback requires Windows"))
        }
    }

    pub fn playback_play(&self) -> Result<PlaybackStatus, ServiceError> {
        #[cfg(windows)]
        {
            self.playback
                .lock()
                .map_err(|_| ServiceError::internal("playback lock poisoned"))?
                .play()
                .map_err(ServiceError::internal)
        }
        #[cfg(not(windows))]
        Err(ServiceError::unsupported("WASAPI playback requires Windows"))
    }

    pub fn playback_pause(&self) -> Result<PlaybackStatus, ServiceError> {
        #[cfg(windows)]
        {
            self.playback
                .lock()
                .map_err(|_| ServiceError::internal("playback lock poisoned"))?
                .pause()
                .map_err(ServiceError::internal)
        }
        #[cfg(not(windows))]
        Err(ServiceError::unsupported("WASAPI playback requires Windows"))
    }

    pub fn playback_seek(&self, seconds: f64) -> Result<PlaybackStatus, ServiceError> {
        #[cfg(windows)]
        {
            self.playback
                .lock()
                .map_err(|_| ServiceError::internal("playback lock poisoned"))?
                .seek(seconds)
                .map_err(ServiceError::internal)
        }
        #[cfg(not(windows))]
        {
            let _ = seconds;
            Err(ServiceError::unsupported("WASAPI playback requires Windows"))
        }
    }

    pub fn playback_stop(&self) -> Result<PlaybackStatus, ServiceError> {
        #[cfg(windows)]
        {
            self.playback
                .lock()
                .map_err(|_| ServiceError::internal("playback lock poisoned"))?
                .stop()
                .map_err(ServiceError::internal)
        }
        #[cfg(not(windows))]
        Err(ServiceError::unsupported("WASAPI playback requires Windows"))
    }

    pub fn playback_status(&self) -> Result<PlaybackStatus, ServiceError> {
        #[cfg(windows)]
        {
            Ok(self
                .playback
                .lock()
                .map_err(|_| ServiceError::internal("playback lock poisoned"))?
                .status())
        }
        #[cfg(not(windows))]
        Err(ServiceError::unsupported("WASAPI playback requires Windows"))
    }

    // ---- Models, Device, GPU, Sidecar, Telemetry ----

    pub fn model_status(&self) -> ModelStatus {
        self.models.status()
    }

    pub fn list_asr_models(&self) -> Value {
        serde_json::to_value(AsrModelCatalogPayload {
            selected: self.models.selected().id(),
            variants: self.models.variants(),
        })
        .unwrap_or_default()
    }

    pub fn select_asr_model(&self, variant: &str) -> Result<(), ServiceError> {
        let variant =
            ModelVariant::parse(variant).map_err(|e| ServiceError::invalid_args(e.to_string()))?;
        let _guard = self.live.reconfiguration_guard()?;
        self.models
            .select(variant)
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn download_model(&self, variant: Option<String>) -> Result<(), ServiceError> {
        let variant = variant
            .as_deref()
            .map(ModelVariant::parse)
            .transpose()
            .map_err(|e| ServiceError::invalid_args(e.to_string()))?
            .unwrap_or_else(|| self.models.selected());
        let sender = self.worker_tx.clone();
        let (completion_tx, completion_rx) = mpsc::channel();
        self.models
            .start_variant(variant, Some(completion_tx))
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        std::thread::spawn(move || {
            if matches!(completion_rx.recv(), Ok(true)) {
                let _ = sender.send(());
            }
        });
        Ok(())
    }

    pub fn cancel_model_download(&self) {
        self.models.cancel();
    }

    pub fn model_directory(&self) -> String {
        self.models.directory().to_string_lossy().into_owned()
    }

    pub fn gpu_status(&self) -> gpu_runtime::GpuStatusReport {
        let cfg = self
            .runtime
            .device_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let last = self
            .runtime
            .last_run
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let (backend, provider, device, fallback) = match last {
            Some((b, p, d, f)) => (Some(b), Some(p), Some(d), f),
            None => (None, None, None, None),
        };
        gpu_runtime::build_gpu_status_report(
            &cfg,
            &self.runtime.app_data_dir,
            backend,
            provider,
            device,
            fallback,
        )
    }

    pub fn get_device_config(&self) -> gpu_runtime::DeviceConfig {
        self.runtime
            .device_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn set_device_config(
        &self,
        config: gpu_runtime::DeviceConfig,
    ) -> Result<gpu_runtime::DeviceConfig, ServiceError> {
        let _guard = self.live.reconfiguration_guard()?;
        let json =
            serde_json::to_string(&config).map_err(|e| ServiceError::internal(e.to_string()))?;
        self.lock_store()?
            .set_setting("asr_device_config_v1", &json)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        *self
            .runtime
            .device_config
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = config.clone();
        gpu_runtime::invalidate_probe_cache();
        self.runtime.unload_asr_resources();
        Ok(config)
    }

    pub fn install_cuda_runtime(&self) -> Result<gpu_runtime::CudaRuntimeInstallResult, ServiceError> {
        let dir = gpu_runtime::cuda_runtime_dir(&self.runtime.app_data_dir);
        let device_id = self.get_device_config().cuda_device_id;
        let sink = self.sink.clone();
        let res = gpu_runtime::install_cuda_runtime(&dir, |stage, downloaded, total| {
            sink.emit(
                "cuda-runtime-progress",
                json!({
                    "stage": stage,
                    "downloaded": downloaded,
                    "total": total,
                }),
            );
        })
        .map_err(|e| ServiceError::internal(format!("{e:#}")))?;
        sink.emit(
            "cuda-runtime-progress",
            json!({
                "stage": "Проверка CUDA реальным GPU-инференсом…",
                "downloaded": 0,
                "total": 0,
            }),
        );
        gpu_runtime::verify_cuda_runtime(&dir, device_id)
            .map_err(|e| ServiceError::internal(format!("{e:#}")))?;
        self.runtime.unload_asr_resources();
        Ok(res)
    }

    pub fn unload_asr_model(&self) {
        self.runtime.unload_asr_resources();
    }

    pub fn get_transcription_telemetry(
        &self,
        id: &str,
    ) -> Result<Option<gpu_runtime::AsrRunTelemetry>, ServiceError> {
        let raw = self
            .lock_store()?
            .load_telemetry(id)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        raw.map(|s| serde_json::from_str(&s).map_err(|e| ServiceError::internal(e.to_string())))
            .transpose()
    }

    pub fn get_sidecar_status(&self) -> sidecar_asr::SidecarStatus {
        sidecar_asr::sidecar_status(&self.runtime.app_data_dir)
    }

    pub fn install_asr_sidecar(&self) -> Result<sidecar_asr::SidecarStatus, ServiceError> {
        let sink = self.sink.clone();
        sidecar_asr::install_sidecar(&self.runtime.app_data_dir, |stage| {
            sink.emit("sidecar-install-progress", json!({ "stage": stage }));
        })
        .map_err(|e| ServiceError::internal(e.to_string()))
    }

    // ---- Compare ----

    pub fn load_asr_comparison(&self, id: &str) -> Result<Option<Value>, ServiceError> {
        self.lock_store()?
            .load_asr_comparison(id)
            .map_err(|e| ServiceError::internal(e.to_string()))?
            .map(|report| {
                serde_json::from_str(&report).map_err(|e| ServiceError::internal(e.to_string()))
            })
            .transpose()
    }

    pub fn compare_asr_models(
        &self,
        id: &str,
        variants: Vec<String>,
        reference_text: Option<String>,
    ) -> Result<asr_compare::CompareReport, ServiceError> {
        if variants.len() < 2 || variants.len() > ModelVariant::ALL.len() {
            return Err(ServiceError::invalid_args(
                "Select at least two different models",
            ));
        }
        let mut models = Vec::with_capacity(variants.len());
        for v in variants {
            let parsed = ModelVariant::parse(&v)
                .map_err(|e| ServiceError::invalid_args(e.to_string()))?;
            if models.contains(&parsed) {
                return Err(ServiceError::invalid_args("Select different models"));
            }
            models.push(parsed);
        }
        let reference = reference_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if reference.is_some_and(|t| t.chars().count() > 6000) {
            return Err(ServiceError::invalid_args(
                "Reference exceeds 6000 characters",
            ));
        }
        let reference = reference.map(str::to_owned);

        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut running = self
                .compare_task
                .0
                .lock()
                .map_err(|_| ServiceError::internal("Comparison state unavailable"))?;
            if running.is_some() {
                return Err(ServiceError::internal("Comparison already running"));
            }
            *running = Some((id.to_owned(), cancel.clone()));
        }
        let _claim = CompareClaim(&self.compare_task);
        let _inference = self
            .inference
            .try_lock()
            .map_err(|_| ServiceError::internal("Another ASR task is active"))?;
        if self.live.finalizing.load(Ordering::Acquire)
            || self
                .live
                .capture
                .lock()
                .map_err(|_| ServiceError::internal("Capture state unavailable"))?
                .is_some()
        {
            return Err(ServiceError::internal(
                "Stop the active recording before comparing models",
            ));
        }
        let item = {
            let store = self.lock_store()?;
            if store
                .has_active()
                .map_err(|e| ServiceError::internal(e.to_string()))?
            {
                return Err(ServiceError::internal("Another ASR task is active"));
            }
            store
                .get(id)
                .map_err(|e| ServiceError::internal(e.to_string()))?
                .ok_or_else(|| ServiceError::not_found("Recording not found"))?
        };
        if item.status != TranscriptionStatus::Completed {
            return Err(ServiceError::invalid_args(
                "Comparison requires a completed recording",
            ));
        }
        let path = if item.kind == TranscriptionKind::Live {
            self.mixed_session_audio(id)?
        } else {
            item.source_path
        };
        let directory = self.models.directory();
        self.runtime.unload_asr_resources();
        let device_cfg = self
            .runtime
            .device_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let report = asr_compare::compare_with_runtime(
            &asr_compare::CompareRequest {
                model_dir: &directory,
                audio_path: Path::new(&path),
                variants: &models,
                reference_text: reference.as_deref(),
            },
            device_cfg,
            Some(&self.runtime.app_data_dir),
            &|| Ok(cancel.load(Ordering::Acquire)),
        )
        .map_err(|e| ServiceError::internal(e.to_string()))?;
        let json = serde_json::to_string(&report)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        if cancel.load(Ordering::Acquire) {
            return Err(ServiceError::internal("Comparison cancelled"));
        }
        self.lock_store()?
            .save_asr_comparison(id, &json)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        Ok(report)
    }

    pub fn cancel_asr_comparison(&self, id: &str) -> Result<(), ServiceError> {
        if let Some((running_id, cancel)) = self
            .compare_task
            .0
            .lock()
            .map_err(|_| ServiceError::internal("Comparison state unavailable"))?
            .as_ref()
        {
            if running_id == id {
                cancel.store(true, Ordering::Release);
            }
        }
        Ok(())
    }

    // ---- Profiles, Workstation settings & External STT ----

    pub fn list_profiles(&self) -> Vec<profiles::WorkstationProfile> {
        profiles::builtin_profiles()
    }

    pub fn get_workstation_settings(&self) -> profiles::WorkstationSettings {
        self.runtime
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn save_workstation_settings(
        &self,
        settings: profiles::WorkstationSettings,
    ) -> Result<profiles::WorkstationSettings, ServiceError> {
        let json =
            serde_json::to_string(&settings).map_err(|e| ServiceError::internal(e.to_string()))?;
        self.lock_store()?
            .set_setting("workstation_settings_v1", &json)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        *self
            .runtime
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = settings.clone();
        Ok(settings)
    }

    /// Restores the workstation settings to their documented defaults and
    /// persists them, so a "Reset" action changes both the live engine and the
    /// next launch. The active model variant is intentionally left untouched
    /// (model management is a separate workstream).
    pub fn reset_workstation_settings(
        &self,
    ) -> Result<profiles::WorkstationSettings, ServiceError> {
        let defaults = profiles::WorkstationSettings::default();
        let json = serde_json::to_string(&defaults)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        self.lock_store()?
            .set_setting("workstation_settings_v1", &json)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        *self
            .runtime
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = defaults.clone();
        Ok(defaults)
    }

    pub fn apply_profile(
        &self,
        profile_id: profiles::ProfileId,
    ) -> Result<profiles::WorkstationSettings, ServiceError> {
        let profile = profiles::builtin_profiles()
            .into_iter()
            .find(|p| p.id == profile_id)
            .ok_or_else(|| ServiceError::not_found("Профиль не найден"))?;
        let mut current = self
            .runtime
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        current.active_profile = profile.id;
        if profile.id != profiles::ProfileId::Custom {
            current.punctuation = profile.punctuation;
            current.auto_copy = profile.auto_copy;
            current.auto_summarize = profile.auto_summarize;
            current.default_diarize = profile.diarize;
            current.allow_external_network = profile.allow_external_network;
            if let Ok(variant) = ModelVariant::parse(&profile.model_variant) {
                if model_manager::variant_ready(&self.models.directory(), variant) {
                    let _ = self.models.select(variant);
                }
            }
        }
        let json =
            serde_json::to_string(&current).map_err(|e| ServiceError::internal(e.to_string()))?;
        let store = self.lock_store()?;
        store
            .set_setting("workstation_settings_v1", &json)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        let _ = store.set_phrase_recognition(profile.phrase_recognition);
        *self
            .runtime
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = current.clone();
        Ok(current)
    }

    pub fn get_external_stt_config(&self) -> external_asr::ExternalSttConfig {
        let mut cfg = self
            .runtime
            .external_stt
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        cfg.has_api_key = external_asr::has_api_key();
        cfg
    }

    pub fn save_external_stt_config(
        &self,
        mut config: external_asr::ExternalSttConfig,
        api_key: Option<String>,
    ) -> Result<external_asr::ExternalSttConfig, ServiceError> {
        if let Some(key) = api_key {
            external_asr::set_api_key(&key).map_err(|e| ServiceError::internal(e.to_string()))?;
        }
        config.has_api_key = external_asr::has_api_key();
        let json =
            serde_json::to_string(&config).map_err(|e| ServiceError::internal(e.to_string()))?;
        self.lock_store()?
            .set_setting("external_stt_config_v1", &json)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        *self
            .runtime
            .external_stt
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = config.clone();
        Ok(config)
    }

    pub fn test_external_stt(
        &self,
        config: Option<external_asr::ExternalSttConfig>,
    ) -> Result<Vec<String>, ServiceError> {
        let cfg = config.unwrap_or_else(|| {
            self.runtime
                .external_stt
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        });
        let private_mode = !self
            .runtime
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .allow_external_network;
        external_asr::list_models(&cfg, private_mode)
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    // ---- Summarization & Proofread ----

    pub async fn summarize_ollama(
        &self,
        id: String,
        model: Option<String>,
        prompt: String,
        temperature: Option<f64>,
        max_tokens: Option<u32>,
        timeout_secs: Option<u64>,
    ) -> Result<String, ServiceError> {
        self.runtime.unload_asr_resources();
        let text = self
            .lock_store()?
            .segments(&id)
            .map_err(|_| ServiceError::internal("Не удалось прочитать расшифровку"))?
            .into_iter()
            .map(|s| s.text)
            .collect::<Vec<_>>()
            .join("\n");
        let (_, rx) = self.begin_summary(&id)?;
        let result = tokio::select! {
            res = summarization::summarize_http_configured_async(
                &text,
                "",
                model.as_deref().unwrap_or("qwen3.5:4b"),
                &prompt,
                true,
                temperature.unwrap_or(0.2),
                max_tokens.unwrap_or(1200),
                timeout_secs.unwrap_or(300),
            ) => res,
            _ = rx => Err("Суммаризация остановлена".into()),
        };
        self.end_summary();
        result.map_err(ServiceError::internal)
    }

    pub async fn summarize_gguf(
        &self,
        id: String,
        model_path: String,
        prompt: String,
    ) -> Result<String, ServiceError> {
        self.runtime.unload_asr_resources();
        let text = self
            .lock_store()?
            .segments(&id)
            .map_err(|_| ServiceError::internal("Расшифровка недоступна"))?
            .into_iter()
            .map(|s| s.text)
            .collect::<Vec<_>>()
            .join("\n");
        let root = self.profile.data_dir.clone();
        let (cancel, _) = self.begin_summary(&id)?;
        let result = tokio::task::spawn_blocking(move || {
            gguf_runtime::summarize_cancellable(
                &root,
                Path::new(&model_path),
                &text,
                &prompt,
                &cancel,
            )
        })
        .await
        .map_err(|_| "GGUF task failed".to_owned());
        self.end_summary();
        result.map_err(ServiceError::internal)?.map_err(ServiceError::internal)
    }

    pub async fn summarize_api(
        &self,
        id: String,
        endpoint: String,
        model: String,
        prompt: String,
        temperature: Option<f64>,
        max_tokens: Option<u32>,
        timeout_secs: Option<u64>,
    ) -> Result<String, ServiceError> {
        self.summarize_api_with_key(
            id,
            endpoint,
            model,
            prompt,
            temperature,
            max_tokens,
            timeout_secs,
            None,
        )
        .await
    }

    /// `summarize_api` with a pre-resolved credential (legacy proofread).
    #[allow(clippy::too_many_arguments)]
    async fn summarize_api_with_key(
        &self,
        id: String,
        endpoint: String,
        model: String,
        prompt: String,
        temperature: Option<f64>,
        max_tokens: Option<u32>,
        timeout_secs: Option<u64>,
        api_key: Option<String>,
    ) -> Result<String, ServiceError> {
        if !self.runtime.is_external_network_allowed(Some(&endpoint)) {
            return Err(ServiceError::new(
                "privacy_blocked",
                "Профиль «Приватный»: отправка расшифровки во внешний API заблокирована",
            ));
        }
        let text = self
            .lock_store()?
            .segments(&id)
            .map_err(|_| ServiceError::internal("Расшифровка недоступна"))?
            .into_iter()
            .map(|s| s.text)
            .collect::<Vec<_>>()
            .join("\n");
        let (_, rx) = self.begin_summary(&id)?;
        let result = tokio::select! {
            res = summarization::summarize_http_configured_with_key_async(
                &text,
                &endpoint,
                &model,
                &prompt,
                false,
                temperature.unwrap_or(0.2),
                max_tokens.unwrap_or(1200),
                timeout_secs.unwrap_or(300),
                api_key.as_deref(),
            ) => res,
            _ = rx => Err("Суммаризация остановлена".into()),
        };
        self.end_summary();
        result.map_err(ServiceError::internal)
    }

    pub fn list_summary_models(&self) -> Result<Vec<String>, ServiceError> {
        summarization::local_ollama_models().map_err(ServiceError::internal)
    }

    pub fn list_summary_api_models(
        &self,
        endpoint: &str,
        key: &str,
    ) -> Result<Vec<String>, ServiceError> {
        if !self.runtime.is_external_network_allowed(Some(endpoint)) {
            return Err(ServiceError::new(
                "privacy_blocked",
                "Профиль «Приватный»: внешний запрос заблокирован",
            ));
        }
        summarization::list_api_models(endpoint, key).map_err(ServiceError::internal)
    }

    pub fn set_summary_api_key(&self, key: &str, endpoint: &str) -> Result<(), ServiceError> {
        let url = summarization::api_url(endpoint).map_err(ServiceError::invalid_args)?;
        let account = format!("summary-api:{}", url.origin().ascii_serialization());
        if key.is_empty() {
            secret_store::delete("com.voxtrace.desktop", &account).map_err(ServiceError::internal)
        } else {
            secret_store::set("com.voxtrace.desktop", &account, key).map_err(ServiceError::internal)
        }
    }

    pub fn install_summary_runtime(&self) -> Result<(), ServiceError> {
        gguf_runtime::install(&self.profile.data_dir).map_err(ServiceError::internal)
    }

    pub fn download_summary_model(&self) -> Result<String, ServiceError> {
        let sink = self.sink.clone();
        gguf_runtime::download_model(&self.profile.data_dir, |downloaded, total| {
            sink.emit(
                "summary-model-progress",
                json!({"downloaded": downloaded, "total": total}),
            );
        })
        .map_err(ServiceError::internal)
    }

    pub fn installed_summary_model(&self) -> Option<String> {
        gguf_runtime::managed_model(&self.profile.data_dir)
    }

    pub fn load_summary(&self, id: &str) -> Result<String, ServiceError> {
        self.lock_store()?
            .load_summary(id)
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn save_summary(&self, id: &str, text: &str) -> Result<(), ServiceError> {
        self.lock_store()?
            .save_summary(id, text)
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn save_summary_export(&self, id: &str, path: &str) -> Result<(), ServiceError> {
        let text = self.load_summary(id)?;
        std::fs::write(path, text).map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn load_proofread(&self, id: &str) -> Result<String, ServiceError> {
        self.lock_store()?
            .load_proofread(id)
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    pub fn save_proofread(&self, id: &str, text: &str) -> Result<(), ServiceError> {
        self.lock_store()?
            .save_proofread(id, text)
            .map_err(|e| ServiceError::internal(e.to_string()))
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn proofread_transcription(
        &self,
        id: String,
        source: String,
        endpoint: String,
        model: String,
        model_path: String,
        temperature: Option<f64>,
        max_tokens: Option<u32>,
        timeout_secs: Option<u64>,
    ) -> Result<String, ServiceError> {
        let prompt = "Выполни аккуратную корректуру текста расшифровки: расставь знаки препинания, исправь явные опечатки и распознанные сбои, сохраняя смысл, термины и исходный язык. НЕ пересказывай и НЕ сокращай текст. Верни только вычитанный текст.";
        let out = match source.as_str() {
            "ollama" => {
                self.summarize_ollama(
                    id.clone(),
                    (!model.trim().is_empty()).then_some(model),
                    prompt.to_string(),
                    temperature,
                    max_tokens,
                    timeout_secs,
                )
                .await?
            }
            "api" => {
                // The old screen sends only endpoint+model; resolve the
                // credential from the profile matching both.
                let key = {
                    let store = self.lock_store()?;
                    Some(summary_profiles::legacy_endpoint_model_key(&store, &endpoint, &model))
                };
                self.summarize_api_with_key(
                    id.clone(),
                    endpoint,
                    model,
                    prompt.to_string(),
                    temperature,
                    max_tokens,
                    timeout_secs,
                    key,
                )
                .await?
            }
            "gguf" => {
                self.summarize_gguf(id.clone(), model_path, prompt.to_string())
                    .await?
            }
            other => {
                return Err(ServiceError::invalid_args(format!(
                    "Неизвестный источник корректуры: {other}"
                )));
            }
        };
        self.lock_store()?
            .save_proofread(&id, &out)
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        Ok(out)
    }

    pub fn load_summary_settings(&self) -> Result<Option<Value>, ServiceError> {
        let store = self.lock_store()?;
        let settings = summary_profiles::load_settings(&store).map_err(ServiceError::internal)?;
        Ok(Some(settings.to_client_json()))
    }

    pub fn save_summary_settings(
        &self,
        settings: Value,
    ) -> Result<summary_profiles::SummarySettings, ServiceError> {
        let store = self.lock_store()?;
        summary_profiles::save_settings(&store, settings).map_err(ServiceError::invalid_args)
    }

    pub fn summary_prompt_presets(&self) -> Vec<summary_profiles::PromptPreset> {
        summary_profiles::builtin_presets()
    }

    pub fn set_summary_profile_key(&self, profile_id: &str, key: &str) -> Result<(), ServiceError> {
        summary_profiles::set_profile_key(profile_id, key).map_err(ServiceError::invalid_args)
    }

    pub fn list_summary_profile_models(&self, profile_id: &str) -> Result<Vec<String>, ServiceError> {
        let profile = {
            let store = self.lock_store()?;
            let settings =
                summary_profiles::load_settings(&store).map_err(ServiceError::internal)?;
            settings
                .profiles
                .iter()
                .find(|profile| profile.id == profile_id)
                .cloned()
                .ok_or_else(|| ServiceError::invalid_args("Профиль суммаризации не найден"))?
        };
        // Every profile that talks to a remote host needs the external network
        // permission — including a remote Ollama endpoint.
        if summary_profiles::profile_is_remote(&profile)
            && !self.runtime.is_external_network_allowed(Some(&profile.endpoint))
        {
            return Err(ServiceError::new(
                "privacy_blocked",
                "Профиль «Приватный»: внешний запрос заблокирован",
            ));
        }
        summary_profiles::list_profile_models(&profile).map_err(ServiceError::internal)
    }

    /// Run the summarization pipeline for one recording. The summary is never
    /// written here, so a cancelled or failed run keeps the previous one.
    pub async fn summarize_recording(
        &self,
        id: String,
        profile_id: Option<String>,
        prompt: Option<String>,
        stream: Option<bool>,
        model: Option<String>,
    ) -> Result<String, ServiceError> {
        let (settings, profile) = {
            let store = self.lock_store()?;
            let settings =
                summary_profiles::load_settings(&store).map_err(ServiceError::internal)?;
            let profile = settings
                .profile(profile_id.as_deref())
                .cloned()
                .ok_or_else(|| ServiceError::invalid_args("Профиль суммаризации не найден"))?;
            (settings, profile)
        };
        let transcript = self
            .lock_store()?
            .segments(&id)
            .map_err(|_| ServiceError::internal("Расшифровка недоступна"))?
            .into_iter()
            .map(|segment| segment.text)
            .collect::<Vec<_>>()
            .join("\n");
        if transcript.trim().is_empty() {
            return Err(ServiceError::invalid_args("Нет текста для суммаризации"));
        }
        // Every profile that talks to a remote host needs the external network
        // permission — including a remote Ollama endpoint.
        if summary_profiles::profile_is_remote(&profile)
            && !self.runtime.is_external_network_allowed(Some(&profile.endpoint))
        {
            return Err(ServiceError::new(
                "privacy_blocked",
                "Профиль «Приватный»: отправка расшифровки во внешний API заблокирована",
            ));
        }
        if profile.kind == "gguf" {
            self.runtime.unload_asr_resources();
        }
        let resolved_prompt = summary_profiles::resolve_prompt(&settings, prompt.as_deref());
        let request = summary_profiles::PipelineRequest::new(
            &profile,
            &id,
            &transcript,
            &resolved_prompt,
            model.as_deref(),
            stream.unwrap_or(false),
            Some(self.profile.data_dir.clone()),
        );
        let (cancel, rx) = self.begin_summary(&id)?;
        let sink = self.sink.clone();
        let emit: summary_profiles::EventFn = Arc::new(move |payload| {
            sink.emit(summary_profiles::SUMMARY_EVENT, payload);
        });
        // The pipeline owns the cancellation: on cancel it raises the flag and
        // joins the local worker before returning, so the summary slot is only
        // released once nothing is running anymore.
        let result = summary_profiles::run_pipeline(&request, cancel, emit, rx).await;
        self.end_summary();
        result.map_err(ServiceError::internal)
    }

    // ---- Google Drive & Legacy Upstream Import ----

    pub fn google_drive_connect(&self) -> Result<(), ServiceError> {
        google_drive::connect(|url| {
            #[cfg(windows)]
            {
                win_shell::open_external_url(&url)
            }
            #[cfg(not(windows))]
            {
                let _ = url;
                Err("Could not open system browser".into())
            }
        })
        .map_err(ServiceError::internal)?;
        drive_outbox::resume(&self.profile.data_dir).map_err(ServiceError::internal)
    }

    pub fn google_drive_disconnect(&self) -> Result<(), ServiceError> {
        google_drive::disconnect().map_err(ServiceError::internal)
    }

    pub fn google_drive_connected(&self) -> bool {
        google_drive::connected()
    }

    pub fn google_drive_queue_status(&self) -> Result<drive_outbox::QueueStatus, ServiceError> {
        let path = self.profile.data_dir.join("drive-outbox.sqlite");
        drive_outbox::Outbox::open(&path)
            .and_then(|q| q.status())
            .map_err(|_| ServiceError::internal("Drive queue status unavailable"))
    }

    pub fn google_drive_prepare_folder(&self) -> Result<String, ServiceError> {
        google_drive::ensure_folder().map_err(ServiceError::internal)
    }

    pub fn google_drive_upload(&self, id: &str) -> Result<(), ServiceError> {
        if self
            .lock_store()?
            .get(id)
            .map_err(|e| ServiceError::internal(e.to_string()))?
            .is_some_and(|r| matches!(r.kind, TranscriptionKind::Live))
        {
            self.mixed_session_audio(id)?;
        }
        self.queue_drive_snapshot(id, None)
    }

    pub fn google_drive_resolve(&self, id: &str, parents: Vec<String>) -> Result<(), ServiceError> {
        if parents.len() < 2 || parents.len() > 32 {
            return Err(ServiceError::invalid_args(
                "Select two or more conflicting revisions",
            ));
        }
        self.queue_drive_snapshot(id, Some(parents))
    }

    fn queue_drive_snapshot(
        &self,
        id: &str,
        merge_parents: Option<Vec<String>>,
    ) -> Result<(), ServiceError> {
        if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") {
            return Err(ServiceError::invalid_args("Invalid recording ID"));
        }
        let (record, segments, organization) = {
            let store = self.lock_store()?;
            (
                store
                    .get(id)
                    .map_err(|e| ServiceError::internal(e.to_string()))?
                    .ok_or_else(|| ServiceError::not_found("Recording not found"))?,
                store
                    .segments(id)
                    .map_err(|e| ServiceError::internal(e.to_string()))?,
                store
                    .load_organization()
                    .map_err(|e| ServiceError::internal(e.to_string()))?,
            )
        };
        if matches!(
            record.status,
            TranscriptionStatus::Transcribing | TranscriptionStatus::Preparing
        ) {
            return Err(ServiceError::invalid_args(
                "Wait until recording/recognition completes",
            ));
        }
        let root = &self.profile.data_dir;
        let mut paths = Vec::new();
        if let Ok(entries) = std::fs::read_dir(root.join("live").join(id)) {
            for entry in entries.flatten() {
                let path = entry.path();
                if matches!(
                    path.extension().and_then(|s| s.to_str()),
                    Some("ogg" | "wav" | "flac" | "mp3" | "webm" | "m4a")
                ) {
                    paths.push(path);
                }
            }
        }
        paths.sort();
        if paths.is_empty() {
            let path = PathBuf::from(record.audio_path.as_ref().unwrap_or(&record.source_path));
            if path.is_file() {
                paths.push(path);
            }
        }
        let offsets = std::fs::read(root.join("live").join(id).join("tracks.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        let mut manifest = json!({
            "version": 1,
            "recording": record,
            "segments": segments,
            "tracks": offsets,
            "organization": organization,
        });
        if let Some(parents) = merge_parents {
            let lineage = drive_outbox::snapshot_lineage(root, id)
                .map_err(ServiceError::internal)?
                .ok_or_else(|| {
                    ServiceError::invalid_args("Restore a conflict version before resolving")
                })?;
            let branches = google_drive::discover_branches().map_err(ServiceError::internal)?;
            google_drive::validate_merge_selection(&lineage.original_id, &parents, &branches)
                .map_err(ServiceError::internal)?;
            manifest["merge_parents"] = serde_json::to_value(parents)
                .map_err(|_| ServiceError::invalid_args("Merge parents invalid"))?;
        }
        drive_outbox::enqueue_recording(root, id, manifest, &paths).map_err(ServiceError::internal)
    }

    pub fn google_drive_snapshots(&self) -> Result<Vec<google_drive::RemoteFile>, ServiceError> {
        google_drive::list_snapshots().map_err(ServiceError::internal)
    }

    pub fn google_drive_branches(&self) -> Result<Vec<google_drive::SnapshotBranch>, ServiceError> {
        google_drive::discover_branches().map_err(ServiceError::internal)
    }

    pub fn google_drive_tree(&self) -> Result<google_drive::SnapshotTree, ServiceError> {
        google_drive::discover_snapshot_tree().map_err(ServiceError::internal)
    }

    pub fn google_drive_selection(&self) -> Result<Value, ServiceError> {
        let value = self
            .lock_store()?
            .drive_selection()
            .map_err(|_| ServiceError::internal("Drive selection unavailable"))?;
        serde_json::from_str(&value)
            .map_err(|_| ServiceError::internal("Drive selection invalid"))
    }

    pub fn google_drive_save_selection(
        &self,
        local: Vec<String>,
        remote: Vec<String>,
    ) -> Result<(), ServiceError> {
        if local.len() > 10000
            || remote.len() > 10000
            || local
                .iter()
                .chain(remote.iter())
                .any(|id| id.is_empty() || id.len() > 512)
        {
            return Err(ServiceError::invalid_args("Invalid Drive selection"));
        }
        let value = json!({"local": local, "remote": remote}).to_string();
        self.lock_store()?
            .save_drive_selection(&value)
            .map_err(|_| ServiceError::internal("Could not save Drive selection"))
    }

    pub fn google_drive_trash_snapshot(&self, file_id: &str) -> Result<(), ServiceError> {
        google_drive::trash_snapshot(file_id).map_err(ServiceError::internal)
    }

    pub fn google_drive_restored_ids(
        &self,
        file_ids: Vec<String>,
    ) -> Result<HashMap<String, String>, ServiceError> {
        if file_ids.len() > 10000 {
            return Err(ServiceError::invalid_args("Too many snapshots"));
        }
        let store = self.lock_store()?;
        let mut result = HashMap::new();
        for file_id in file_ids {
            if let Some(local_id) = store
                .restored_snapshot(&file_id)
                .map_err(|_| ServiceError::internal("Restore lookup failed"))?
            {
                result.insert(file_id, local_id);
            }
        }
        Ok(result)
    }

    pub fn google_drive_local_lineage(
        &self,
        ids: Vec<String>,
    ) -> Result<HashMap<String, Value>, ServiceError> {
        if ids.len() > 10000 {
            return Err(ServiceError::invalid_args("Too many recordings"));
        }
        let mut result = HashMap::new();
        for id in ids {
            if let Some(lineage) = drive_outbox::snapshot_lineage(&self.profile.data_dir, &id)
                .map_err(ServiceError::internal)?
            {
                result.insert(
                    id,
                    json!({"original_id": lineage.original_id, "revision": lineage.revision}),
                );
            }
        }
        Ok(result)
    }

    pub fn google_drive_restore(&self, file_id: &str) -> Result<String, ServiceError> {
        if let Some(id) = self
            .lock_store()?
            .restored_snapshot(file_id)
            .map_err(|_| ServiceError::internal("Restore lookup failed"))?
        {
            return Ok(id);
        }
        let root = &self.profile.data_dir;
        let id = crate::new_id();
        let directory = root.join("live").join(&id);
        std::fs::create_dir_all(&directory)
            .map_err(|_| ServiceError::internal("Restore directory unavailable"))?;
        let manifest = directory.join("manifest.json");
        google_drive::download_file(file_id, &manifest, 8 * 1024 * 1024)
            .map_err(ServiceError::internal)?;
        let mut value: Value = serde_json::from_slice(
            &std::fs::read(&manifest)
                .map_err(|_| ServiceError::internal("Manifest unavailable"))?,
        )
        .map_err(|_| ServiceError::internal("Invalid backup manifest"))?;
        let mappings = drive_outbox::local_folder_mappings(root).map_err(ServiceError::internal)?;
        value["local_folder_mappings"] = serde_json::to_value(mappings)
            .map_err(|_| ServiceError::internal("Folder mapping serialization failed"))?;
        google_drive::validate_manifest(&value).map_err(ServiceError::internal)?;
        if value["version"] != 1 {
            return Err(ServiceError::invalid_args("Unsupported backup version"));
        }
        let mut recording: Transcription = serde_json::from_value(value["recording"].clone())
            .map_err(|_| ServiceError::internal("Invalid recording metadata"))?;
        let segments: Vec<TranscriptSegment> = serde_json::from_value(value["segments"].clone())
            .map_err(|_| ServiceError::internal("Invalid transcript"))?;
        let audio = value["audio"]
            .as_array()
            .ok_or_else(|| ServiceError::internal("Backup audio missing"))?;
        if audio.is_empty() || audio.len() > 8 {
            return Err(ServiceError::internal("Invalid backup track count"));
        }
        let mut paths = Vec::new();
        for (index, track) in audio.iter().enumerate() {
            let name = track["original_filename"]
                .as_str()
                .ok_or_else(|| ServiceError::internal("Track filename missing"))?;
            if name.contains(['/', '\\']) || name.contains("..") || name.len() > 240 {
                return Err(ServiceError::internal("Unsafe backup filename"));
            }
            let extension = Path::new(name)
                .extension()
                .and_then(|s| s.to_str())
                .ok_or_else(|| ServiceError::internal("Track extension missing"))?;
            if !["ogg", "wav", "flac", "mp3", "webm", "m4a"].contains(&extension) {
                return Err(ServiceError::internal("Unsupported backup audio"));
            }
            let path = directory.join(format!("restored-{index}.{extension}"));
            let sink = self.sink.clone();
            let snapshot_id = file_id.to_owned();
            let total_tracks = audio.len();
            google_drive::download_file_with_progress(
                track["file_id"]
                    .as_str()
                    .ok_or_else(|| ServiceError::internal("Track ID missing"))?,
                &path,
                512 * 1024 * 1024,
                move |downloaded, total| {
                    sink.emit(
                        "drive-download-progress",
                        json!({
                            "snapshot": snapshot_id,
                            "track": index,
                            "tracks": total_tracks,
                            "downloaded": downloaded,
                            "total": total,
                            "phase": "downloading",
                        }),
                    );
                },
            )
            .map_err(ServiceError::internal)?;

            use sha2::{Digest, Sha256};
            use std::io::Read;
            let expected = track["sha256"].as_str().ok_or_else(|| {
                ServiceError::internal("Legacy backup has no integrity hash; cannot safely restore")
            })?;
            let mut file = std::fs::File::open(&path)
                .map_err(|_| ServiceError::internal("Downloaded audio unavailable"))?;
            let mut hash = Sha256::new();
            let mut buffer = [0u8; 65536];
            let mut size = 0u64;
            loop {
                let n = file
                    .read(&mut buffer)
                    .map_err(|_| ServiceError::internal("Restore checksum failed"))?;
                if n == 0 {
                    break;
                }
                size += n as u64;
                hash.update(&buffer[..n]);
            }
            let integrity_ok =
                track["bytes"].as_u64() == Some(size) && format!("{:x}", hash.finalize()) == expected;
            self.sink.emit(
                "drive-download-progress",
                json!({
                    "snapshot": file_id,
                    "track": index,
                    "tracks": audio.len(),
                    "downloaded": size,
                    "total": size,
                    "phase": "verifying",
                }),
            );
            if !integrity_ok {
                return Err(ServiceError::internal("Restored audio integrity mismatch"));
            }
            self.sink.emit(
                "drive-download-progress",
                json!({
                    "snapshot": file_id,
                    "track": index,
                    "tracks": audio.len(),
                    "downloaded": size,
                    "total": size,
                    "phase": "verified",
                }),
            );
            paths.push(path);
        }
        if let Some(tracks) = value["tracks"].as_array() {
            let mut restored = Vec::new();
            for track in tracks {
                let name = track["file"]
                    .as_str()
                    .ok_or_else(|| ServiceError::internal("Invalid track offset filename"))?;
                let offset = track["offset_seconds"]
                    .as_f64()
                    .ok_or_else(|| ServiceError::internal("Invalid track offset"))?;
                if !offset.is_finite() || offset < 0.0 {
                    return Err(ServiceError::internal("Invalid track offset"));
                }
                let index = audio
                    .iter()
                    .position(|item| item["original_filename"].as_str() == Some(name))
                    .ok_or_else(|| ServiceError::internal("Offset references missing track"))?;
                restored.push(json!({
                    "file": paths[index].file_name().and_then(|s| s.to_str()),
                    "offset_seconds": offset,
                }));
            }
            std::fs::write(
                directory.join("tracks.json"),
                serde_json::to_vec(&restored)
                    .map_err(|_| ServiceError::internal("Offset serialization failed"))?,
            )
            .map_err(|_| ServiceError::internal("Offset restore failed"))?;
        }
        recording.id = id.clone();
        recording.source_filename = format!("{} (Drive)", recording.source_filename);
        recording.source_path = paths[0].to_string_lossy().into();
        recording.audio_path = Some(recording.source_path.clone());
        recording.status = TranscriptionStatus::Completed;
        recording.queue_visible = false;
        let mut store = self.lock_store()?;
        let segments: Vec<_> = segments
            .into_iter()
            .enumerate()
            .map(|(index, mut segment)| {
                segment.transcription_id = id.clone();
                segment.id = format!("{id}:{index}");
                segment.index = index;
                segment
            })
            .collect();
        store
            .restore_snapshot_organized(file_id, &recording, &segments, &value)
            .map_err(|_| ServiceError::internal("Could not atomically restore recording"))
    }

    pub fn legacy_import_status(
        &self,
        source: Option<String>,
    ) -> legacy_import::LegacyImportStatus {
        if self.profile.isolated && source.is_none() {
            return legacy_import::LegacyImportStatus::default();
        }
        let legacy = source
            .map(PathBuf::from)
            .or_else(legacy_import::default_legacy_root);
        match legacy {
            Some(root) => legacy_import::inspect(&root, &self.profile.data_dir),
            None => legacy_import::LegacyImportStatus::default(),
        }
    }

    pub fn legacy_import_apply(
        &self,
        source: Option<String>,
    ) -> Result<legacy_import::ImportReport, ServiceError> {
        if self.profile.isolated && source.is_none() {
            return Err(ServiceError::invalid_args("Select a fixture source explicitly in an isolated profile."));
        }
        let legacy = source
            .map(PathBuf::from)
            .or_else(legacy_import::default_legacy_root)
            .ok_or_else(|| ServiceError::not_found("Legacy library location is unknown"))?;
        legacy_import::import(&legacy, &self.profile.data_dir).map_err(ServiceError::internal)
    }

    // ---- Native Desktop Shell Helpers ----

    pub fn pick_media_files(&self) -> Result<Vec<String>, ServiceError> {
        #[cfg(windows)]
        {
            win_shell::pick_media_files(win_shell::get_main_hwnd()).map_err(ServiceError::internal)
        }
        #[cfg(not(windows))]
        Err(ServiceError::unsupported("Native picker requires Windows"))
    }

    pub fn pick_gguf_file(&self) -> Result<Option<String>, ServiceError> {
        #[cfg(windows)]
        {
            win_shell::pick_gguf_file(win_shell::get_main_hwnd()).map_err(ServiceError::internal)
        }
        #[cfg(not(windows))]
        Err(ServiceError::unsupported("Native picker requires Windows"))
    }

    pub fn save_file_dialog(
        &self,
        default_name: &str,
        filters: &[(String, Vec<String>)],
    ) -> Result<Option<String>, ServiceError> {
        #[cfg(windows)]
        {
            win_shell::save_file_dialog(win_shell::get_main_hwnd(), default_name, filters)
                .map_err(ServiceError::internal)
        }
        #[cfg(not(windows))]
        {
            let _ = (default_name, filters);
            Err(ServiceError::unsupported("Native save dialog requires Windows"))
        }
    }

    pub fn reveal_in_explorer(&self, path: &str) -> Result<(), ServiceError> {
        #[cfg(windows)]
        {
            win_shell::reveal_in_explorer(path).map_err(ServiceError::internal)
        }
        #[cfg(not(windows))]
        {
            let _ = path;
            Err(ServiceError::unsupported("Reveal in Explorer requires Windows"))
        }
    }

    pub fn open_external_url(&self, url: &str) -> Result<(), ServiceError> {
        #[cfg(windows)]
        {
            win_shell::open_external_url(url).map_err(ServiceError::internal)
        }
        #[cfg(not(windows))]
        {
            let _ = url;
            Err(ServiceError::unsupported("Shell open requires Windows"))
        }
    }

    // ---- JSON Command Dispatch ----

    pub async fn dispatch_async(
        self: &Arc<Self>,
        method: &str,
        params: Value,
    ) -> Result<Value, ServiceError> {
        match method {
            // Async LLM / Live operations directly on tokio
            "cancel_transcription" => {
                let id = req_str(&params, "id")?;
                self.cancel_transcription(id).await?;
                Ok(Value::Null)
            }
            "stop_live" => {
                let files = self.stop_live().await?;
                to_val(files)
            }
            "summarize_ollama" => {
                let id = req_str(&params, "id")?;
                let model = opt_str(&params, "model");
                let prompt = req_str(&params, "prompt")?;
                let temperature = params.get("temperature").and_then(|v| v.as_f64());
                let max_tokens = params
                    .get("max_tokens")
                    .and_then(|v| v.as_u64())
                    .map(|n| n as u32);
                let timeout_secs = params.get("timeout_secs").and_then(|v| v.as_u64());
                let out = self
                    .summarize_ollama(id, model, prompt, temperature, max_tokens, timeout_secs)
                    .await?;
                Ok(Value::String(out))
            }
            "summarize_gguf" => {
                let id = req_str(&params, "id")?;
                let model_path = req_str(&params, "model_path")?;
                let prompt = req_str(&params, "prompt")?;
                let out = self.summarize_gguf(id, model_path, prompt).await?;
                Ok(Value::String(out))
            }
            "summarize_api" => {
                let id = req_str(&params, "id")?;
                let endpoint = req_str(&params, "endpoint")?;
                let model = req_str(&params, "model")?;
                let prompt = req_str(&params, "prompt")?;
                let temperature = params.get("temperature").and_then(|v| v.as_f64());
                let max_tokens = params
                    .get("max_tokens")
                    .and_then(|v| v.as_u64())
                    .map(|n| n as u32);
                let timeout_secs = params.get("timeout_secs").and_then(|v| v.as_u64());
                let out = self
                    .summarize_api(
                        id,
                        endpoint,
                        model,
                        prompt,
                        temperature,
                        max_tokens,
                        timeout_secs,
                    )
                    .await?;
                Ok(Value::String(out))
            }
            "summarize_recording" => {
                let id = req_str(&params, "id")?;
                let profile_id = opt_str(&params, "profileId")
                    .or_else(|| opt_str(&params, "profile_id"));
                let prompt = opt_str(&params, "prompt");
                let stream = params.get("stream").and_then(|v| v.as_bool());
                let model = opt_str(&params, "model");
                let out = self
                    .summarize_recording(id, profile_id, prompt, stream, model)
                    .await?;
                Ok(Value::String(out))
            }
            "proofread_transcription" => {
                let id = req_str(&params, "id")?;
                let source = req_str(&params, "source")?;
                let endpoint = opt_str(&params, "endpoint").unwrap_or_default();
                let model = opt_str(&params, "model").unwrap_or_default();
                let model_path = opt_str(&params, "model_path").unwrap_or_default();
                let temperature = params.get("temperature").and_then(|v| v.as_f64());
                let max_tokens = params
                    .get("max_tokens")
                    .and_then(|v| v.as_u64())
                    .map(|n| n as u32);
                let timeout_secs = params.get("timeout_secs").and_then(|v| v.as_u64());
                let out = self
                    .proofread_transcription(
                        id,
                        source,
                        endpoint,
                        model,
                        model_path,
                        temperature,
                        max_tokens,
                        timeout_secs,
                    )
                    .await?;
                Ok(Value::String(out))
            }
            _ => {
                let svc = self.clone();
                let method_owned = method.to_owned();
                tokio::task::spawn_blocking(move || svc.dispatch_sync(&method_owned, params))
                    .await
                    .map_err(|e| ServiceError::internal(format!("Worker join error: {e}")))?
            }
        }
    }

    pub fn dispatch_sync(&self, method: &str, params: Value) -> Result<Value, ServiceError> {
        match method {
            // Bootstrap / Paths / Preferences
            "get_app_paths" => to_val(self.get_app_paths()),
            "get_ui_preferences" => to_val(self.get_ui_preferences()?),
            "save_ui_preferences" => {
                let prefs: UiPreferences = parse_field(&params, "prefs")?;
                to_val(self.save_ui_preferences(prefs)?)
            }

            // History / Queue / Folders
            "enqueue_files" => {
                let paths: Vec<String> = parse_field(&params, "paths")?;
                to_val(self.enqueue_files(paths)?)
            }
            "start_transcription" => {
                self.start_transcription(&req_str(&params, "id")?)?;
                Ok(Value::Null)
            }
            "list_queue" => to_val(self.list_queue()?),
            "list_history" => to_val(self.list_history()?),
            "search_history" => to_val(self.search_history(&req_str(&params, "query")?)?),
            "get_segments" => to_val(self.get_segments(&req_str(&params, "id")?)?),
            "retry_transcription" => {
                self.retry_transcription(&req_str(&params, "id")?)?;
                Ok(Value::Null)
            }
            "remove_queue_item" => {
                self.remove_queue_item(&req_str(&params, "id")?)?;
                Ok(Value::Null)
            }
            "delete_history" => {
                self.delete_history(&req_str(&params, "id")?)?;
                Ok(Value::Null)
            }
            "load_organization" => self.load_organization(),
            "save_organization" => {
                let nodes = params
                    .get("nodes")
                    .cloned()
                    .ok_or_else(|| ServiceError::invalid_args("missing nodes"))?;
                let previous = params
                    .get("previous")
                    .cloned()
                    .ok_or_else(|| ServiceError::invalid_args("missing previous"))?;
                self.save_organization(nodes, previous)?;
                Ok(Value::Null)
            }

            // Live capture & shell controls
            "list_microphones" => to_val(self.list_microphones()?),
            "supports_application_capture" => Ok(Value::Bool(self.supports_application_capture())),
            "list_capture_apps" => to_val(self.list_capture_apps()?),
            "start_live" => {
                let source: LiveSource = parse_field(&params, "source")?;
                let application: Option<capture_target::CaptureIdentity> =
                    parse_opt_field(&params, "application")?;
                let microphone = opt_str(&params, "microphone").unwrap_or_default();
                let archive_format: Option<ArchiveFormat> =
                    parse_opt_field(&params, "archive_format")?;
                let live_name = opt_str(&params, "live_name");
                let mic_gain = params
                    .get("mic_gain")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1.0) as f32;
                to_val(self.start_live(
                    source,
                    application,
                    microphone,
                    archive_format,
                    live_name,
                    mic_gain,
                )?)
            }
            "live_status" => to_val(self.live_status()),
            "pause_live" => {
                self.pause_live()?;
                Ok(Value::Null)
            }
            "resume_live" => {
                self.resume_live()?;
                Ok(Value::Null)
            }
            "set_mic_gain" => {
                let gain = params
                    .get("mic_gain")
                    .and_then(|v| v.as_f64())
                    .ok_or_else(|| ServiceError::invalid_args("missing mic_gain"))?
                    as f32;
                self.set_mic_gain(gain)?;
                Ok(Value::Null)
            }
            "live_finalizing" => Ok(Value::Bool(self.live_finalizing())),
            "record_shortcut_status" => self.record_shortcut_status(),
            "record_shortcut_set" => {
                let enabled = params
                    .get("enabled")
                    .and_then(|v| v.as_bool())
                    .ok_or_else(|| ServiceError::invalid_args("missing enabled"))?;
                let accelerator = opt_str(&params, "accelerator");
                self.record_shortcut_set(enabled, accelerator)
            }
            "show_main_window" => {
                self.show_main_window()?;
                Ok(Value::Null)
            }

            // Transcript editing, audio playback, diarization & export
            "session_audio_files" => to_val(self.session_audio_files(&req_str(&params, "id")?)?),
            "mixed_session_audio" => Ok(Value::String(
                self.mixed_session_audio(&req_str(&params, "id")?)?,
            )),
            "update_segment_text" => {
                let tid = req_str(&params, "transcription_id")?;
                let index = params
                    .get("index")
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| ServiceError::invalid_args("missing index"))?
                    as usize;
                let text = req_str(&params, "text")?;
                self.update_segment_text(&tid, index, &text)?;
                Ok(Value::Null)
            }
            "update_segment_group" => {
                let tid = req_str(&params, "transcription_id")?;
                let segments: Vec<(usize, String)> = parse_field(&params, "segments")?;
                let text = req_str(&params, "text")?;
                self.update_segment_group(&tid, segments, &text)?;
                Ok(Value::Null)
            }
            "rename_transcription" => {
                let id = req_str(&params, "id")?;
                let name = req_str(&params, "name")?;
                self.rename_transcription(&id, &name)?;
                Ok(Value::Null)
            }
            "clear_transcript" => {
                self.clear_transcript(&req_str(&params, "id")?)?;
                Ok(Value::Null)
            }
            "rename_speaker" => {
                let tid = req_str(&params, "transcription_id")?;
                let track: SourceTrack = parse_field(&params, "track")?;
                let old_name = opt_str(&params, "old").or_else(|| opt_str(&params, "old_name"));
                let new_name = req_str_or_empty(&params, "name")
                    .or_else(|| req_str_or_empty(&params, "new_name"))
                    .unwrap_or_default();
                self.rename_speaker(&tid, track, old_name, &new_name)?;
                Ok(Value::Null)
            }
            "diarize_recording" => {
                let id = req_str(&params, "id")?;
                let model_path = req_str(&params, "model_path")?;
                let speaker_count = params
                    .get("speaker_count")
                    .and_then(|v| v.as_u64())
                    .map(|n| n as usize);
                self.diarize_recording(&id, &model_path, speaker_count)?;
                Ok(Value::Null)
            }
            "installed_diarization_model" => to_val(self.installed_diarization_model()),
            "download_diarization_model" => {
                Ok(Value::String(self.download_diarization_model()?))
            }
            "get_phrase_recognition" => Ok(Value::Bool(self.get_phrase_recognition()?)),
            "set_phrase_recognition" => {
                let enabled = params
                    .get("enabled")
                    .and_then(|v| v.as_bool())
                    .ok_or_else(|| ServiceError::invalid_args("missing enabled"))?;
                self.set_phrase_recognition(enabled)?;
                Ok(Value::Null)
            }
            "export_transcription" => {
                let id = req_str(&params, "id")?;
                let format = req_str(&params, "format")?;
                Ok(Value::String(self.export_transcription(&id, &format)?))
            }
            "save_export" => {
                let id = req_str(&params, "id")?;
                let format = req_str(&params, "format")?;
                let path = req_str(&params, "path")?;
                self.save_export(&id, &format, &path)?;
                Ok(Value::Null)
            }
            "copy_to_clipboard" => {
                self.copy_to_clipboard(&req_str(&params, "text")?)?;
                Ok(Value::Null)
            }

            // Native audio playback
            "playback_open" => to_val(self.playback_open(&req_str(&params, "path")?)?),
            "playback_play" => to_val(self.playback_play()?),
            "playback_pause" => to_val(self.playback_pause()?),
            "playback_seek" => {
                let seconds = params
                    .get("seconds")
                    .and_then(|v| v.as_f64())
                    .ok_or_else(|| ServiceError::invalid_args("missing seconds"))?;
                to_val(self.playback_seek(seconds)?)
            }
            "playback_stop" => to_val(self.playback_stop()?),
            "playback_status" => to_val(self.playback_status()?),

            // Models, Device, GPU, Sidecar, Telemetry
            "model_status" => to_val(self.model_status()),
            "list_asr_models" => Ok(self.list_asr_models()),
            "select_asr_model" => {
                self.select_asr_model(&req_str(&params, "variant")?)?;
                Ok(Value::Null)
            }
            "download_model" => {
                self.download_model(opt_str(&params, "variant"))?;
                Ok(Value::Null)
            }
            "cancel_model_download" => {
                self.cancel_model_download();
                Ok(Value::Null)
            }
            "model_directory" => Ok(Value::String(self.model_directory())),
            "gpu_status" => to_val(self.gpu_status()),
            "get_device_config" => to_val(self.get_device_config()),
            "set_device_config" => {
                let config: gpu_runtime::DeviceConfig = parse_field(&params, "config")?;
                to_val(self.set_device_config(config)?)
            }
            "install_cuda_runtime" => to_val(self.install_cuda_runtime()?),
            "unload_asr_model" => {
                self.unload_asr_model();
                Ok(Value::Null)
            }
            "get_transcription_telemetry" => {
                to_val(self.get_transcription_telemetry(&req_str(&params, "id")?)?)
            }
            "get_sidecar_status" => to_val(self.get_sidecar_status()),
            "install_asr_sidecar" => to_val(self.install_asr_sidecar()?),

            // Compare
            "load_asr_comparison" => to_val(self.load_asr_comparison(&req_str(&params, "id")?)?),
            "compare_asr_models" => {
                let id = req_str(&params, "id")?;
                let variants: Vec<String> = parse_field(&params, "variants")?;
                let reference_text = opt_str(&params, "reference_text");
                to_val(self.compare_asr_models(&id, variants, reference_text)?)
            }
            "cancel_asr_comparison" => {
                self.cancel_asr_comparison(&req_str(&params, "id")?)?;
                Ok(Value::Null)
            }

            // Profiles, Workstation settings & External STT
            "list_profiles" => to_val(self.list_profiles()),
            "get_workstation_settings" => to_val(self.get_workstation_settings()),
            "save_workstation_settings" => {
                let settings: profiles::WorkstationSettings = parse_field(&params, "settings")?;
                to_val(self.save_workstation_settings(settings)?)
            }
            "reset_workstation_settings" => to_val(self.reset_workstation_settings()?),
            "apply_profile" => {
                let profile_id: profiles::ProfileId = parse_field(&params, "profile_id")?;
                to_val(self.apply_profile(profile_id)?)
            }
            "get_external_stt_config" => to_val(self.get_external_stt_config()),
            "save_external_stt_config" => {
                let config: external_asr::ExternalSttConfig = parse_field(&params, "config")?;
                let api_key = opt_str(&params, "api_key");
                to_val(self.save_external_stt_config(config, api_key)?)
            }
            "test_external_stt" => {
                let config: Option<external_asr::ExternalSttConfig> =
                    parse_opt_field(&params, "config")?;
                to_val(self.test_external_stt(config)?)
            }

            // Summarization & Proofread (sync parts)
            "cancel_summary" => {
                self.cancel_summary(&req_str(&params, "id")?)?;
                Ok(Value::Null)
            }
            "list_summary_models" => to_val(self.list_summary_models()?),
            "list_summary_api_models" => {
                let endpoint = req_str(&params, "endpoint")?;
                let key = req_str_or_empty(&params, "key").unwrap_or_default();
                to_val(self.list_summary_api_models(&endpoint, &key)?)
            }
            "set_summary_api_key" => {
                let key = req_str_or_empty(&params, "key").unwrap_or_default();
                let endpoint = req_str(&params, "endpoint")?;
                self.set_summary_api_key(&key, &endpoint)?;
                Ok(Value::Null)
            }
            "summary_prompt_presets" => to_val(self.summary_prompt_presets()),
            "set_summary_profile_key" => {
                let profile_id = req_str(&params, "profileId")
                    .or_else(|_| req_str(&params, "profile_id"))?;
                let key = req_str_or_empty(&params, "key").unwrap_or_default();
                self.set_summary_profile_key(&profile_id, &key)?;
                Ok(Value::Null)
            }
            "list_summary_profile_models" => {
                let profile_id = req_str(&params, "profileId")
                    .or_else(|_| req_str(&params, "profile_id"))?;
                to_val(self.list_summary_profile_models(&profile_id)?)
            }
            "install_summary_runtime" => {
                self.install_summary_runtime()?;
                Ok(Value::Null)
            }
            "download_summary_model" => Ok(Value::String(self.download_summary_model()?)),
            "installed_summary_model" => to_val(self.installed_summary_model()),
            "load_summary" => Ok(Value::String(self.load_summary(&req_str(&params, "id")?)?)),
            "save_summary" => {
                let id = req_str(&params, "id")?;
                let text = req_str_or_empty(&params, "text").unwrap_or_default();
                self.save_summary(&id, &text)?;
                Ok(Value::Null)
            }
            "save_summary_export" => {
                let id = req_str(&params, "id")?;
                let path = req_str(&params, "path")?;
                self.save_summary_export(&id, &path)?;
                Ok(Value::Null)
            }
            "load_proofread" => Ok(Value::String(self.load_proofread(&req_str(&params, "id")?)?)),
            "save_proofread" => {
                let id = req_str(&params, "id")?;
                let text = req_str_or_empty(&params, "text").unwrap_or_default();
                self.save_proofread(&id, &text)?;
                Ok(Value::Null)
            }
            "load_summary_settings" => to_val(self.load_summary_settings()?),
            "save_summary_settings" => {
                let settings = params
                    .get("settings")
                    .cloned()
                    .ok_or_else(|| ServiceError::invalid_args("missing settings"))?;
                to_val(self.save_summary_settings(settings)?)
            }

            // Google Drive & Legacy Upstream Import
            "google_drive_connect" => {
                self.google_drive_connect()?;
                Ok(Value::Null)
            }
            "google_drive_disconnect" => {
                self.google_drive_disconnect()?;
                Ok(Value::Null)
            }
            "google_drive_connected" => Ok(Value::Bool(self.google_drive_connected())),
            "google_drive_queue_status" => to_val(self.google_drive_queue_status()?),
            "google_drive_prepare_folder" => {
                Ok(Value::String(self.google_drive_prepare_folder()?))
            }
            "google_drive_upload" => {
                self.google_drive_upload(&req_str(&params, "id")?)?;
                Ok(Value::Null)
            }
            "google_drive_resolve" => {
                let id = req_str(&params, "id")?;
                let parents: Vec<String> = parse_field(&params, "parents")?;
                self.google_drive_resolve(&id, parents)?;
                Ok(Value::Null)
            }
            "google_drive_snapshots" => to_val(self.google_drive_snapshots()?),
            "google_drive_branches" => to_val(self.google_drive_branches()?),
            "google_drive_tree" => to_val(self.google_drive_tree()?),
            "google_drive_selection" => self.google_drive_selection(),
            "google_drive_save_selection" => {
                let local: Vec<String> = parse_field(&params, "local")?;
                let remote: Vec<String> = parse_field(&params, "remote")?;
                self.google_drive_save_selection(local, remote)?;
                Ok(Value::Null)
            }
            "google_drive_trash_snapshot" => {
                self.google_drive_trash_snapshot(&req_str(&params, "file_id")?)?;
                Ok(Value::Null)
            }
            "google_drive_restored_ids" => {
                let file_ids: Vec<String> = parse_field(&params, "file_ids")?;
                to_val(self.google_drive_restored_ids(file_ids)?)
            }
            "google_drive_local_lineage" => {
                let ids: Vec<String> = parse_field(&params, "ids")?;
                to_val(self.google_drive_local_lineage(ids)?)
            }
            "google_drive_restore" => Ok(Value::String(
                self.google_drive_restore(&req_str(&params, "file_id")?)?,
            )),
            "legacy_import_status" => {
                to_val(self.legacy_import_status(opt_str(&params, "source")))
            }
            "legacy_import_apply" => {
                to_val(self.legacy_import_apply(opt_str(&params, "source"))?)
            }

            // Native Desktop Shell Helpers
            "pick_media_files" => to_val(self.pick_media_files()?),
            "pick_gguf_file" => to_val(self.pick_gguf_file()?),
            "save_file_dialog" => {
                let default_name = opt_str(&params, "default_name").unwrap_or_default();
                let filters: Vec<(String, Vec<String>)> =
                    parse_opt_field(&params, "filters")?.unwrap_or_default();
                to_val(self.save_file_dialog(&default_name, &filters)?)
            }
            "reveal_in_explorer" => {
                self.reveal_in_explorer(&req_str(&params, "path")?)?;
                Ok(Value::Null)
            }
            "open_external_url" => {
                self.open_external_url(&req_str(&params, "url")?)?;
                Ok(Value::Null)
            }

            other => Err(ServiceError::new(
                "unknown_method",
                format!("Unknown method: {other}"),
            )),
        }
    }
}

fn to_val<T: Serialize>(v: T) -> Result<Value, ServiceError> {
    serde_json::to_value(v).map_err(|e| ServiceError::internal(e.to_string()))
}

fn req_str(params: &Value, key: &str) -> Result<String, ServiceError> {
    params
        .get(key)
        .and_then(|v| v.as_str())
        .map(str::to_owned)
        .ok_or_else(|| ServiceError::invalid_args(format!("missing string field `{key}`")))
}

fn req_str_or_empty(params: &Value, key: &str) -> Option<String> {
    params.get(key).and_then(|v| v.as_str()).map(str::to_owned)
}

fn opt_str(params: &Value, key: &str) -> Option<String> {
    params
        .get(key)
        .and_then(|v| if v.is_null() { None } else { v.as_str() })
        .map(str::to_owned)
}

fn parse_field<T: for<'de> Deserialize<'de>>(params: &Value, key: &str) -> Result<T, ServiceError> {
    let val = params
        .get(key)
        .cloned()
        .ok_or_else(|| ServiceError::invalid_args(format!("missing field `{key}`")))?;
    serde_json::from_value(val)
        .map_err(|e| ServiceError::invalid_args(format!("invalid `{key}`: {e}")))
}

fn parse_opt_field<T: for<'de> Deserialize<'de>>(
    params: &Value,
    key: &str,
) -> Result<Option<T>, ServiceError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v.clone())
            .map(Some)
            .map_err(|e| ServiceError::invalid_args(format!("invalid `{key}`: {e}"))),
    }
}

// ---- Background file queue worker ----

struct ServiceQueueProcessor {
    directory: PathBuf,
    runtime: ServiceRuntime,
    store: Arc<Mutex<Store>>,
    loaded_config: Option<(ModelVariant, gpu_runtime::DeviceConfig)>,
    phrase_recognition: bool,
    sink: Arc<dyn EventSink>,
}

impl FileProcessor for ServiceQueueProcessor {
    fn set_phrase_recognition(&mut self, enabled: bool) {
        self.phrase_recognition = enabled;
    }

    fn process(
        &mut self,
        job: &Transcription,
        set_total: &mut dyn FnMut(usize) -> Result<(), String>,
        emit: &mut dyn FnMut(TranscriptSegment) -> Result<(), String>,
        is_cancelled: &dyn Fn() -> Result<bool, String>,
    ) -> Result<f64, String> {
        if is_cancelled()? {
            return Err("transcription cancelled".into());
        }
        let settings = self.runtime.settings.lock().unwrap().clone();
        let device_config = self.runtime.device_config.lock().unwrap().clone();
        let cuda_dir = gpu_runtime::cuda_runtime_dir(&self.runtime.app_data_dir);

        if job.model_version.starts_with("external:") {
            *self.runtime.shared_processor.lock().unwrap() = None;
            sidecar_asr::unload_sidecar();
            let ext_cfg = self.runtime.external_stt.lock().unwrap().clone();
            let cancel_flag = Arc::new(AtomicBool::new(false));
            let audio_path = Path::new(&job.source_path);
            let dur_hint = crate::streaming::open_audio_blocks(audio_path)
                .ok()
                .and_then(|s| {
                    let r = s.sample_rate() as f64;
                    let f = s.total_frames_hint()? as f64;
                    (r > 0.0 && f > 0.0).then_some(f / r)
                })
                .unwrap_or(1.0);
            set_total(1)?;
            let res = external_asr::transcribe_file(
                &job.id,
                audio_path,
                dur_hint,
                &ext_cfg,
                !settings.allow_external_network,
                &cancel_flag,
            )
            .map_err(|e| e.to_string())?;
            for mut seg in res.segments {
                seg.text = profiles::format_segment_text(&seg.text, settings.punctuation, true);
                if !seg.text.trim().is_empty() {
                    emit(seg)?;
                }
            }
            set_total(1)?;
            let rtf = if res.duration_seconds > 0.0 {
                (res.latency_ms as f64 / 1000.0) / res.duration_seconds
            } else {
                0.0
            };
            let telemetry = gpu_runtime::AsrRunTelemetry {
                transcription_id: Some(job.id.clone()),
                variant_id: job.model_version.clone(),
                backend: "external-openai".into(),
                provider: res.provider_label.clone(),
                device_name: "External HTTP".into(),
                precision: "Remote".into(),
                device_mode: device_config.mode,
                fallback_reason: res
                    .timestamps_estimated
                    .then(|| "Таймкоды оценены сервером без посегментной разбивки".into()),
                audio_duration_s: res.duration_seconds,
                cold_load_ms: 0,
                process_ms: res.latency_ms,
                rtf,
                peak_vram_mb: None,
                peak_ram_mb: gpu_runtime::current_process_ram_mb(),
                gpu_nodes: 0,
                cpu_nodes: 0,
                hybrid_execution: false,
                vad_provider: "Remote".into(),
                profile_path: None,
                created_at_ms: crate::now_ms(),
            };
            record_telemetry(&self.runtime, &self.store, &job.id, &telemetry);
            maybe_auto_copy_and_notify_sink(&self.sink, &self.store, &job.id, &settings);
            return Ok(res.duration_seconds);
        }

        let variant = ModelVariant::parse(&job.model_version).map_err(|e| e.to_string())?;
        if variant.is_sidecar_rnnt() {
            *self.runtime.shared_processor.lock().unwrap() = None;
            self.loaded_config = None;
            let sidecar_name = variant
                .sidecar_model_name()
                .ok_or("Sidecar model name missing")?;
            let audio_path = Path::new(&job.source_path);
            let dur_hint = crate::streaming::open_audio_blocks(audio_path)
                .ok()
                .and_then(|s| {
                    let r = s.sample_rate() as f64;
                    let f = s.total_frames_hint()? as f64;
                    (r > 0.0 && f > 0.0).then_some(f / r)
                })
                .unwrap_or(1.0);
            set_total(1)?;
            let res = sidecar_asr::transcribe_with_sidecar_cancellable(
                &job.id,
                &self.runtime.app_data_dir,
                Some(&self.directory),
                sidecar_name,
                None,
                audio_path,
                dur_hint,
                &device_config,
                is_cancelled,
            )
            .map_err(|e| e.to_string())?;
            for mut seg in res.segments {
                seg.text = profiles::format_segment_text(
                    &seg.text,
                    settings.punctuation,
                    variant.has_native_punctuation(),
                );
                if !seg.text.trim().is_empty() {
                    emit(seg)?;
                }
            }
            set_total(1)?;
            let dev_name = gpu_runtime::nvidia_smi_gpus(Some(&cuda_dir))
                .into_iter()
                .next()
                .filter(|_| res.provider != "CPUExecutionProvider")
                .map(|g| g.name)
                .unwrap_or_else(|| "CPU".into());
            let rtf = if dur_hint > 0.0 {
                (res.process_ms as f64 / 1000.0) / dur_hint
            } else {
                0.0
            };
            let telemetry = gpu_runtime::AsrRunTelemetry {
                transcription_id: Some(job.id.clone()),
                variant_id: variant.id().into(),
                backend: "onnx-asr-sidecar".into(),
                provider: res.provider.clone(),
                device_name: dev_name,
                precision: variant.precision().to_ascii_uppercase(),
                device_mode: device_config.mode,
                fallback_reason: None,
                audio_duration_s: dur_hint,
                cold_load_ms: res.cold_load_ms,
                process_ms: res.process_ms,
                rtf,
                peak_vram_mb: gpu_runtime::current_vram_used_mb(),
                peak_ram_mb: gpu_runtime::current_process_ram_mb(),
                gpu_nodes: 0,
                cpu_nodes: 0,
                hybrid_execution: false,
                vad_provider: "Sidecar".into(),
                profile_path: None,
                created_at_ms: crate::now_ms(),
            };
            record_telemetry(&self.runtime, &self.store, &job.id, &telemetry);
            maybe_auto_copy_and_notify_sink(&self.sink, &self.store, &job.id, &settings);
            return Ok(dur_hint);
        }

        sidecar_asr::unload_sidecar();
        let gen_snapshot = self.runtime.shared_processor_gen.load(Ordering::Acquire);
        let mut proc_slot = self
            .runtime
            .shared_processor
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let needs_reload = proc_slot.is_none()
            || self.loaded_config.as_ref() != Some(&(variant, device_config.clone()));
        if needs_reload {
            *proc_slot = None;
            self.loaded_config = None;
            let loaded = NativeFileProcessor::load_variant_with_config(
                &self.directory,
                variant,
                device_config.clone(),
                Some(&cuda_dir),
                None,
            )
            .map_err(|e| format!("{}: {e}", variant.id()))?;
            *proc_slot = Some(loaded);
            self.loaded_config = Some((variant, device_config));
        }
        let mut processor = proc_slot.take().expect("queue model loaded above");
        drop(proc_slot);
        processor.set_phrase_recognition(self.phrase_recognition);
        processor.set_punctuation_mode(settings.punctuation);
        let process_result = processor.process(job, set_total, emit, is_cancelled);
        if let Some(tel) = processor.take_last_telemetry() {
            record_telemetry(&self.runtime, &self.store, &job.id, &tel);
        }
        {
            let mut slot = self
                .runtime
                .shared_processor
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if gen_snapshot == self.runtime.shared_processor_gen.load(Ordering::Acquire) {
                *slot = Some(processor);
            }
        }
        let duration = process_result?;
        maybe_auto_copy_and_notify_sink(&self.sink, &self.store, &job.id, &settings);
        Ok(duration)
    }
}

fn record_telemetry(
    runtime: &ServiceRuntime,
    store: &Arc<Mutex<Store>>,
    job_id: &str,
    tel: &gpu_runtime::AsrRunTelemetry,
) {
    *runtime.last_run.lock().unwrap() = Some((
        tel.backend.clone(),
        tel.provider.clone(),
        tel.device_name.clone(),
        tel.fallback_reason.clone(),
    ));
    if let Ok(json) = serde_json::to_string(tel) {
        if let Ok(guard) = store.lock() {
            let _ = guard.save_telemetry(job_id, &json);
        }
    }
}

fn maybe_auto_copy_and_notify_sink(
    sink: &Arc<dyn EventSink>,
    store: &Arc<Mutex<Store>>,
    id: &str,
    settings: &profiles::WorkstationSettings,
) {
    let mut copied_kind: Option<&'static str> = None;
    let mut copied_preview: Option<String> = None;
    if settings.auto_copy == profiles::AutoCopyMode::Transcript {
        if let Ok(guard) = store.lock() {
            if let Ok(segs) = guard.segments(id) {
                let joined = suppress_microphone_echo(segs)
                    .into_iter()
                    .map(|s| s.text)
                    .collect::<Vec<_>>()
                    .join(" ");
                let trimmed = joined.trim();
                if !trimmed.is_empty() && crate::copy_text_to_windows_clipboard(trimmed).is_ok() {
                    copied_kind = Some("transcript");
                    copied_preview = Some(trimmed.chars().take(120).collect());
                }
            }
        }
    }
    sink.emit(
        "transcription-finished",
        json!({
            "id": id,
            "copied_kind": copied_kind,
            "copied_preview": copied_preview,
        }),
    );
}

fn start_service_worker(
    store: Arc<Mutex<Store>>,
    model_dir: PathBuf,
    inference: Arc<Mutex<()>>,
    runtime: ServiceRuntime,
    sink: Arc<dyn EventSink>,
) -> Sender<()> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut processor = ServiceQueueProcessor {
            directory: model_dir,
            runtime: runtime.clone(),
            store: store.clone(),
            loaded_config: None,
            phrase_recognition: true,
            sink,
        };
        while receiver.recv().is_ok() {
            loop {
                let outcome = {
                    let _gate = inference.lock().unwrap_or_else(|e| e.into_inner());
                    catch_unwind(AssertUnwindSafe(|| {
                        process_next(&store, &mut processor, crate::now_ms())
                    }))
                };
                match outcome {
                    Ok(Ok(true)) => {}
                    Ok(Ok(false)) | Ok(Err(_)) => break,
                    Err(panic) => {
                        let message = if let Some(text) = panic.downcast_ref::<&str>() {
                            (*text).to_string()
                        } else if let Some(text) = panic.downcast_ref::<String>() {
                            text.clone()
                        } else {
                            "unknown panic payload".to_string()
                        };
                        let store_poisoned = store.is_poisoned();
                        eprintln!(
                            "queue worker panic recovered: {message} (store_poisoned={store_poisoned})"
                        );
                        {
                            let mut guard = store.lock().unwrap_or_else(|e| e.into_inner());
                            if let Err(error) = guard.recover_interrupted(crate::now_ms()) {
                                eprintln!("queue recover_interrupted failed: {error}");
                            }
                        }
                        {
                            let mut slot = runtime
                                .shared_processor
                                .lock()
                                .unwrap_or_else(|e| e.into_inner());
                            *slot = None;
                        }
                        runtime.shared_processor_gen.fetch_add(1, Ordering::AcqRel);
                        processor.loaded_config = None;
                    }
                }
            }
        }
    });
    sender
}

fn stop_live_blocking(
    store_arc: &Arc<Mutex<Store>>,
    live: &LiveServiceState,
    worker_tx: &Sender<()>,
    runtime: &ServiceRuntime,
    sink: &Arc<dyn EventSink>,
    log_path: &Path,
) -> Result<Vec<String>, String> {
    struct NotifyWorkerOnExit(Sender<()>);
    impl Drop for NotifyWorkerOnExit {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }
    let _notify = NotifyWorkerOnExit(worker_tx.clone());
    crate::debug_log(log_path, "stop_live begin");
    live.paused.store(false, Ordering::Relaxed);
    if let Some(handle) = live.handle.lock().unwrap().take() {
        handle.stop();
    }
    crate::debug_log(log_path, "capture stopped");
    if let Some(stop) = live.inference_stop.lock().unwrap().take() {
        let _ = stop.send(());
    }
    if let Some(thread) = live.inference_thread.lock().unwrap().take() {
        let waited = std::time::Instant::now();
        if thread.join().is_err() {
            *live.error.lock().unwrap() =
                Some("Live inference worker panicked; audio archive preserved".into());
        }
        crate::debug_log(
            log_path,
            &format!("inference final flush joined in {}ms", waited.elapsed().as_millis()),
        );
    }
    let live_error = live.error.lock().unwrap().take();
    let capture = live
        .capture
        .lock()
        .unwrap()
        .take()
        .ok_or("no active recording")?;
    let mut capture = capture.lock().map_err(|_| "capture lock is poisoned")?;
    let id = capture.id.clone();
    let capture_error = capture.error.clone();
    let duration = (crate::now_ms() - capture.started_ms) as f64 / 1000.0;
    let files: Vec<String> = match capture.finish() {
        Ok(files) => files,
        Err(error) => {
            let mut store = store_arc.lock().map_err(|_| "database lock is poisoned")?;
            if store.is_cancelled(&id).unwrap_or(false) {
                let _ = store.acknowledge_cancel(&id, crate::now_ms());
            } else {
                let _ = store.fail_if_not_cancelled(&id, &error.to_string(), crate::now_ms());
            }
            drop(capture);
            *live.capture.lock().unwrap() = None;
            let _ = worker_tx.send(());
            return Err(error.to_string());
        }
    }
    .into_iter()
    .map(|p| p.to_string_lossy().into_owned())
    .collect();

    let mut store = store_arc.lock().map_err(|_| "database lock is poisoned")?;
    let target_exited_note = capture_error
        .as_deref()
        .is_some_and(|e| e.contains("Selected application exited"))
        .then(|| "Целевое приложение закрыто; уже записанный звук и расшифровка сохранены.".to_string());
    let has_archived_or_segments =
        !files.is_empty() || !store.segments(&id).unwrap_or_default().is_empty();
    if target_exited_note.is_some() && has_archived_or_segments {
        if store.is_cancelled(&id).unwrap_or(false) {
            let _ = store.acknowledge_cancel(&id, crate::now_ms());
            drop(capture);
            *live.capture.lock().unwrap() = None;
            let _ = worker_tx.send(());
            return Ok(files);
        }
        if let Err(error) = store.complete_live_archive(
            &id,
            duration,
            files.first().map(String::as_str),
            crate::now_ms(),
        ) {
            let message = format!("Audio archive saved but final metadata commit failed: {error}");
            if !store
                .fail_live_archive(
                    &id,
                    &message,
                    Some(duration),
                    files.first().map(String::as_str),
                    crate::now_ms(),
                )
                .unwrap_or(false)
            {
                let _ = store.fail_if_not_cancelled(&id, &message, crate::now_ms());
            }
            let _ = worker_tx.send(());
            return Err(message);
        }
        let settings = runtime.settings.lock().unwrap().clone();
        if !settings.keep_audio {
            let _ = capture.cleanup_committed_raw();
        }
        drop(capture);
        *live.capture.lock().unwrap() = None;
        let _ = worker_tx.send(());
        sink.emit(
            "live-process-exited",
            json!({
                "id": id,
                "message": target_exited_note.unwrap_or_default(),
            }),
        );
        return Ok(files);
    }
    if let Some(error) = live_error.or(capture_error) {
        if store.is_cancelled(&id).unwrap_or(false) {
            let _ = store.acknowledge_cancel(&id, crate::now_ms());
        } else if !store
            .fail_live_archive(
                &id,
                &error,
                Some(duration),
                files.first().map(String::as_str),
                crate::now_ms(),
            )
            .unwrap_or(false)
        {
            let _ = store.fail_if_not_cancelled(&id, &error, crate::now_ms());
        }
        drop(capture);
        *live.capture.lock().unwrap() = None;
        let _ = worker_tx.send(());
        return Err(error);
    }
    if store.is_cancelled(&id).unwrap_or(false) {
        let _ = store.acknowledge_cancel(&id, crate::now_ms());
        drop(capture);
        *live.capture.lock().unwrap() = None;
        let _ = worker_tx.send(());
        return Ok(files);
    }
    if let Err(error) = store.complete_live_archive(
        &id,
        duration,
        files.first().map(String::as_str),
        crate::now_ms(),
    ) {
        let message = format!("Audio archive saved but final metadata commit failed: {error}");
        if !store
            .fail_live_archive(
                &id,
                &message,
                Some(duration),
                files.first().map(String::as_str),
                crate::now_ms(),
            )
            .unwrap_or(false)
        {
            let _ = store.fail_if_not_cancelled(&id, &message, crate::now_ms());
        }
        let _ = worker_tx.send(());
        return Err(message);
    }
    if let Err(error) = capture.cleanup_committed_raw() {
        crate::debug_log(
            log_path,
            &format!("committed archive raw cleanup deferred: {error}"),
        );
    }
    let settings = runtime.settings.lock().unwrap().clone();
    drop(store);
    maybe_auto_copy_and_notify_sink(sink, store_arc, &id, &settings);
    drop(capture);
    *live.capture.lock().unwrap() = None;
    let _ = worker_tx.send(());
    crate::debug_log(log_path, "stop_live completed");
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn isolated_roots_never_auto_start_the_drive_outbox() {
        assert!(
            !plan_startup(true, true, true).drive_outbox,
            "isolated preview must not resume the outbox"
        );
        assert!(plan_startup(true, false, true).drive_outbox);
        assert!(!plan_startup(false, false, true).drive_outbox);
        assert!(!plan_startup(false, true, true).drive_outbox);
    }

    #[test]
    fn production_shell_keeps_writer_lock_while_disabling_drive_outbox() {
        // The production host starts its own shell with the automatic Drive
        // outbox explicitly off; the shared exclusive writer lock must remain.
        let production = plan_startup(true, false, false);
        assert!(
            production.writer_lock,
            "production shell must hold the same writer lock as any other writer"
        );
        assert!(
            !production.drive_outbox,
            "production must not auto-resume queued Drive uploads"
        );
        // The lock follows shell ownership only: requesting the outbox does
        // not change it, and outbox policy alone cannot grant a lock.
        assert_eq!(
            plan_startup(true, false, true).writer_lock,
            production.writer_lock
        );
        assert!(!plan_startup(false, false, false).writer_lock);
    }

    #[test]
    fn service_ui_preferences_and_paths_work_in_isolated_profile() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!("voxsten-svc-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();

        // Guard env mutation against concurrent tests
        let _guard = crate::secret_store::test_env_lock();
        unsafe {
            std::env::set_var("VOXSTEN_PROFILE_BASE", &base);
            std::env::set_var("VOXSTEN_REQUIRE_ISOLATED_PROFILE", "1");
            std::env::set_var("VOXSTEN_TEST_KEYRING", "1");
        }
        let svc = VoxstenService::create(false, Arc::new(NoopSink)).unwrap();
        unsafe {
            std::env::remove_var("VOXSTEN_PROFILE_BASE");
            std::env::remove_var("VOXSTEN_REQUIRE_ISOLATED_PROFILE");
            std::env::remove_var("VOXSTEN_TEST_KEYRING");
        }
        drop(_guard);

        assert!(svc.profile().isolated);
        assert_eq!(svc.dispatch_sync("list_profiles", json!({})).unwrap().as_array().unwrap().len(), 9);
        let prefs = svc.get_ui_preferences().unwrap();
        assert_eq!(prefs.theme, "system");
        let saved = svc
            .save_ui_preferences(UiPreferences {
                theme: "dark".into(),
                locale: "en".into(),
                ..prefs
            })
            .unwrap();
        assert_eq!(saved.theme, "dark");
        assert_eq!(svc.get_ui_preferences().unwrap().locale, "en");
        assert!(svc.dispatch_sync("unknown_cmd", json!({})).is_err());

        drop(svc);
        let _ = std::fs::remove_dir_all(&base);
    }

    fn isolated_seed_profile(name: &str) -> (PathBuf, ResolvedProfile) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "voxsten-seed-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&base).unwrap();
        let profile =
            profile_identity::resolve_profile_with(Some(base.clone()), true, None, None).unwrap();
        (base, profile)
    }

    /// A plausible payload directory with the pinned names but bytes that can
    /// never match the pinned size or SHA-256.
    fn write_synthetic_seed(root: &Path) -> PathBuf {
        let seed = root.join("models-essential");
        std::fs::create_dir_all(&seed).unwrap();
        for name in [
            "v3_e2e_ctc.int8.onnx",
            "v3_e2e_ctc_vocab.txt",
            "silero_vad.onnx",
        ] {
            std::fs::write(seed.join(name), b"synthetic payload, not the pinned bytes").unwrap();
        }
        seed
    }

    #[test]
    fn absent_seed_preserves_existing_behaviour_and_ignores_payload_dirs() {
        let (base, profile) = isolated_seed_profile("absent");
        let models = profile.models_dir.clone();
        std::fs::create_dir_all(&models).unwrap();
        std::fs::write(models.join("advanced-variant.onnx"), b"keep").unwrap();
        // A payload sitting in an obvious sibling directory must still not be
        // discovered: the seed source is explicit input, never a scan.
        let _unused = write_synthetic_seed(&base);

        let guard = crate::secret_store::test_env_lock();
        unsafe {
            std::env::set_var("VOXSTEN_TEST_KEYRING", "1");
        }
        let result =
            VoxstenService::create_with_profile(profile.clone(), false, Arc::new(NoopSink));
        unsafe {
            std::env::remove_var("VOXSTEN_TEST_KEYRING");
        }
        drop(guard);

        let svc = result.unwrap();
        drop(svc);
        assert_eq!(
            std::fs::read(models.join("advanced-variant.onnx")).unwrap(),
            b"keep".to_vec()
        );
        assert!(!models.join(model_manager::READY_MARKER).exists());
        assert!(!models.join("v3_e2e_ctc_vocab.txt").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn rejected_seed_fails_closed_before_sqlite_and_keeps_assets() {
        let (base, profile) = isolated_seed_profile("rejected");
        let models = profile.models_dir.clone();
        std::fs::create_dir_all(&models).unwrap();
        let existing = b"existing user model asset".to_vec();
        std::fs::write(models.join("v3_e2e_ctc.int8.onnx"), &existing).unwrap();
        let seed = write_synthetic_seed(&base);

        let result = VoxstenService::create_with_profile_and_seed(
            profile.clone(),
            false,
            Arc::new(NoopSink),
            Some(seed.as_path()),
        );
        let error = result
            .err()
            .expect("a seed that fails pinned verification must stop creation");

        assert_eq!(error.code, "essential_seed_invalid");
        assert_eq!(
            error.message,
            "The bundled essential model seed is missing or failed verification; no model was marked ready."
        );
        assert!(error.diagnostics.is_none());
        let seed_text = seed.to_string_lossy().into_owned();
        assert!(
            !error.message.contains(seed_text.as_str()),
            "UI error must not leak the host seed path: {}",
            error.message
        );
        // Fail-closed: the pre-existing asset stays byte-identical, no other
        // pinned name is written, no readiness marker is published and no seed
        // staging tree is left behind.
        assert_eq!(
            std::fs::read(models.join("v3_e2e_ctc.int8.onnx")).unwrap(),
            existing
        );
        assert!(!models.join("v3_e2e_ctc_vocab.txt").exists());
        assert!(!models.join("silero_vad.onnx").exists());
        assert!(!models.join(model_manager::READY_MARKER).exists());
        assert!(!models.with_extension("seed-staging").exists());
        // The seed runs before SQLite is opened, so a rejected seed cannot
        // create or migrate the database.
        assert!(!profile.data_dir.join("gigaam.sqlite3").exists());
        // The real cause stays local for support.
        let log = std::fs::read_to_string(profile.data_dir.join("gigaam-debug.log")).unwrap();
        assert!(log.contains("essential model seed install failed"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn missing_seed_payload_stops_creation_without_creating_models_tree() {
        let (base, profile) = isolated_seed_profile("missing");
        let seed = base.join("absent-models-essential");

        let result = VoxstenService::create_with_profile_and_seed(
            profile.clone(),
            false,
            Arc::new(NoopSink),
            Some(seed.as_path()),
        );
        let error = result
            .err()
            .expect("an explicitly supplied but unusable seed must fail closed");

        assert_eq!(error.code, "essential_seed_invalid");
        assert_eq!(
            error.message,
            "The bundled essential model seed is missing or failed verification; no model was marked ready."
        );
        assert!(!profile.models_dir.exists());
        assert!(!profile.data_dir.join("gigaam.sqlite3").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn options_path_seeds_before_sqlite_with_outbox_disabled() {
        let (base, profile) = isolated_seed_profile("options");
        let seed = write_synthetic_seed(&base);

        // Production shape: the shell starts, automatic Drive resume is
        // explicitly off, and the trusted seed is still verified before the
        // database exists.
        let result = VoxstenService::create_with_profile_options(
            profile.clone(),
            true,
            Arc::new(NoopSink),
            Some(seed.as_path()),
            false,
        );
        let error = result
            .err()
            .expect("a rejected seed must still fail closed on the options path");

        assert_eq!(error.code, "essential_seed_invalid");
        assert!(!profile.data_dir.join("gigaam.sqlite3").exists());
        assert!(
            !profile
                .models_dir
                .join(model_manager::READY_MARKER)
                .exists()
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The microphone gain slider used to be a silent no-op while idle and was
    /// lost on restart. It must now persist to the workstation settings and
    /// reload from the same profile on the next launch.
    #[test]
    fn service_mic_gain_persists_across_restart_in_isolated_profile() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base =
            std::env::temp_dir().join(format!("voxsten-gain-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();

        let guard = crate::secret_store::test_env_lock();
        unsafe {
            std::env::set_var("VOXSTEN_PROFILE_BASE", &base);
            std::env::set_var("VOXSTEN_REQUIRE_ISOLATED_PROFILE", "1");
            std::env::set_var("VOXSTEN_TEST_KEYRING", "1");
        }
        let svc = VoxstenService::create(false, Arc::new(NoopSink)).unwrap();
        // Slider while idle: dispatch must persist, not silently drop.
        svc.dispatch_sync("set_mic_gain", json!({ "mic_gain": 3.5 }))
            .unwrap();
        assert!(
            (svc.get_workstation_settings().mic_gain - 3.5).abs() < f32::EPSILON,
            "set_mic_gain must update the in-memory workstation settings"
        );
        drop(svc);

        // Restart: same profile base, fresh service instance.
        let svc2 = VoxstenService::create(false, Arc::new(NoopSink)).unwrap();
        unsafe {
            std::env::remove_var("VOXSTEN_PROFILE_BASE");
            std::env::remove_var("VOXSTEN_REQUIRE_ISOLATED_PROFILE");
            std::env::remove_var("VOXSTEN_TEST_KEYRING");
        }
        drop(guard);

        assert!(
            (svc2.get_workstation_settings().mic_gain - 3.5).abs() < f32::EPSILON,
            "mic gain must survive an application restart"
        );
        // Reset restores defaults through the same persisted store.
        svc2.dispatch_sync("reset_workstation_settings", json!({}))
            .unwrap();
        let reset = svc2.get_workstation_settings();
        assert!(
            (reset.mic_gain - 1.0).abs() < f32::EPSILON,
            "reset must restore the default mic gain"
        );
        assert_eq!(reset.theme, profiles::WorkstationSettings::default().theme);
        drop(svc2);
        let _ = std::fs::remove_dir_all(&base);
    }

    fn isolated_service(tag: &str) -> (PathBuf, Arc<VoxstenService>) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base =
            std::env::temp_dir().join(format!("voxsten-live-{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();

        let guard = crate::secret_store::test_env_lock();
        unsafe {
            std::env::set_var("VOXSTEN_PROFILE_BASE", &base);
            std::env::set_var("VOXSTEN_REQUIRE_ISOLATED_PROFILE", "1");
            std::env::set_var("VOXSTEN_TEST_KEYRING", "1");
        }
        let svc = VoxstenService::create(false, Arc::new(NoopSink)).unwrap();
        unsafe {
            std::env::remove_var("VOXSTEN_PROFILE_BASE");
            std::env::remove_var("VOXSTEN_REQUIRE_ISOLATED_PROFILE");
            std::env::remove_var("VOXSTEN_TEST_KEYRING");
        }
        drop(guard);
        (base, svc)
    }

    /// A start that is refused must not touch the shared ASR processor: the
    /// previous session (or another ASR task) may still be using it.
    #[test]
    fn rejected_live_start_keeps_shared_asr_resources_loaded() {
        let (base, svc) = isolated_service("start-guard");
        svc.live.finalizing.store(true, Ordering::SeqCst);
        let generation = svc.runtime.shared_processor_gen.load(Ordering::Acquire);

        let error = svc
            .start_live(LiveSource::Microphone, None, String::new(), None, None, 1.0)
            .err()
            .expect("a finalizing session must reject a new live start");
        assert!(error.message.contains("finalizing"), "{}", error.message);
        assert_eq!(
            svc.runtime.shared_processor_gen.load(Ordering::Acquire),
            generation,
            "a rejected start must not unload the shared ASR processor"
        );

        svc.live.finalizing.store(false, Ordering::SeqCst);
        drop(svc);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Model and backend selection race with a live start unless they share the
    /// lifecycle lock. While a session is finalizing or capturing they must be
    /// refused outright, and a refusal must not unload ASR resources.
    #[test]
    fn reconfiguration_is_refused_while_live_or_finalizing() {
        let (base, svc) = isolated_service("reconfig-guard");
        let generation = svc.runtime.shared_processor_gen.load(Ordering::Acquire);
        let selected = svc.models.selected().id();

        assert!(
            svc.live.reconfiguration_guard().is_ok(),
            "idle state must allow it"
        );

        svc.live.finalizing.store(true, Ordering::SeqCst);
        let model_error = svc
            .select_asr_model(selected)
            .err()
            .expect("finalizing must refuse model selection");
        assert!(
            model_error.message.contains("finalizing"),
            "{}",
            model_error.message
        );
        let config_error = svc
            .set_device_config(svc.get_device_config())
            .err()
            .expect("finalizing must refuse backend changes");
        assert!(
            config_error.message.contains("finalizing"),
            "{}",
            config_error.message
        );
        assert_eq!(
            svc.runtime.shared_processor_gen.load(Ordering::Acquire),
            generation,
            "a refused backend change must not unload ASR resources"
        );

        svc.live.finalizing.store(false, Ordering::SeqCst);
        let capture = live::LiveCapture::new(
            "guard-session".into(),
            0,
            LiveSource::Microphone,
            None,
            false,
            ArchiveFormat::Ogg,
            1.0,
            base.join("live").join("guard-session"),
            None,
        );
        *svc.live.capture.lock().unwrap() = Some(Arc::new(Mutex::new(capture)));
        let model_error = svc
            .select_asr_model(selected)
            .err()
            .expect("an active capture must refuse model selection");
        assert!(
            model_error.message.contains("Stop the active recording"),
            "{}",
            model_error.message
        );
        let config_error = svc
            .set_device_config(svc.get_device_config())
            .err()
            .expect("an active capture must refuse backend changes");
        assert!(
            config_error.message.contains("Stop the active recording"),
            "{}",
            config_error.message
        );
        assert_eq!(
            svc.runtime.shared_processor_gen.load(Ordering::Acquire),
            generation,
            "a refused backend change must not unload ASR resources"
        );

        *svc.live.capture.lock().unwrap() = None;
        assert!(
            svc.live.reconfiguration_guard().is_ok(),
            "the lifecycle lock must be released after a refusal"
        );
        drop(svc);
        let _ = std::fs::remove_dir_all(&base);
    }

    fn test_live_record(id: &str, status: TranscriptionStatus) -> Transcription {
        Transcription {
            id: id.into(),
            kind: TranscriptionKind::Live,
            source_filename: format!("{id}.ogg"),
            source_path: String::new(),
            source_size_bytes: 0,
            source_modified_ms: 0,
            created_ms: 1_700_000_000_000,
            started_ms: Some(1_700_000_000_000),
            completed_ms: Some(1_700_000_001_000),
            status,
            duration_seconds: Some(1.0),
            model_version: "gigaam-v3".into(),
            error: None,
            audio_path: None,
            completed_chunks: 1,
            total_chunks: Some(1),
            queue_visible: true,
        }
    }

    fn write_test_wav(path: &Path, seconds: f32) {
        let samples = vec![0.2_f32; (48_000.0 * seconds).round() as usize];
        crate::pipeline::write_mono_48k_wav(&samples, path).unwrap();
    }

    fn wav_seconds(path: &Path) -> f64 {
        let reader = hound::WavReader::open(path).unwrap();
        let spec = reader.spec();
        reader.len() as f64 / spec.channels as f64 / spec.sample_rate as f64
    }

    /// The mix must read the timestamped manifest (never the legacy
    /// `tracks.json`) and must never treat a previous mixed render as a source
    /// track, including timestamped renders.
    #[test]
    fn mixed_session_audio_uses_timestamped_manifest_and_skips_mixed_renders() {
        let (base, svc) = isolated_service("mix-manifest");
        let id = "mix-session";
        let directory = svc.profile().data_dir.join("live").join(id);
        std::fs::create_dir_all(&directory).unwrap();
        write_test_wav(&directory.join("microphone-20240101-000000.wav"), 0.25);
        write_test_wav(&directory.join("system-20240101-000000.wav"), 0.25);
        // A stale timestamped mix is longer than the real timeline. Including
        // it would make the output at least two seconds long.
        write_test_wav(&directory.join("mixed-20240101-000000.wav"), 2.0);
        std::fs::write(
            directory.join("tracks.json"),
            r#"[{"file":"microphone-20240101-000000.wav","offset_seconds":0.0},{"file":"system-20240101-000000.wav","offset_seconds":0.0}]"#,
        )
        .unwrap();
        std::fs::write(
            directory.join("tracks-20240101-000000.json"),
            r#"[{"file":"microphone-20240101-000000.wav","offset_seconds":0.0},{"file":"system-20240101-000000.wav","offset_seconds":0.25}]"#,
        )
        .unwrap();
        svc.lock_store()
            .unwrap()
            .insert_live_session(&test_live_record(id, TranscriptionStatus::Completed))
            .unwrap();

        let mixed = svc.mixed_session_audio(id).unwrap();
        assert_eq!(Path::new(&mixed), directory.join("mixed.wav"));
        let seconds = wav_seconds(Path::new(&mixed));
        assert!(
            (seconds - 0.5).abs() < 0.002,
            "expected the timestamped 0.25s offset to yield a 0.5s mix, got {seconds}s"
        );
        drop(svc);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Mixing reads (and may lazily recover) archives, so an active session
    /// must be refused before the folder is touched.
    #[test]
    fn mixed_session_audio_refuses_active_session_without_writing_a_mix() {
        let (base, svc) = isolated_service("mix-active");
        let id = "active-session";
        let directory = svc.profile().data_dir.join("live").join(id);
        std::fs::create_dir_all(&directory).unwrap();
        write_test_wav(&directory.join("microphone-20240101-000000.wav"), 0.1);
        write_test_wav(&directory.join("system-20240101-000000.wav"), 0.1);
        svc.lock_store()
            .unwrap()
            .insert_live_session(&test_live_record(id, TranscriptionStatus::Transcribing))
            .unwrap();

        let error = svc.mixed_session_audio(id).unwrap_err();
        assert!(
            error.message.contains("active"),
            "active sessions must be refused: {}",
            error.message
        );
        assert!(!directory.join("mixed.wav").exists());
        drop(svc);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Playback track listing must hide every mixed render, not only the exact
    /// legacy `mixed` stem.
    #[test]
    fn session_audio_files_hides_timestamped_mixed_renders() {
        let (base, svc) = isolated_service("session-files");
        let id = "files-session";
        let directory = svc.profile().data_dir.join("live").join(id);
        std::fs::create_dir_all(&directory).unwrap();
        write_test_wav(&directory.join("microphone-20240101-000000.wav"), 0.05);
        write_test_wav(&directory.join("system-20240101-000000.wav"), 0.05);
        write_test_wav(&directory.join("mixed.wav"), 0.05);
        write_test_wav(&directory.join("mixed-20240101-000000.wav"), 0.05);
        svc.lock_store()
            .unwrap()
            .insert_live_session(&test_live_record(id, TranscriptionStatus::Completed))
            .unwrap();

        let files = svc.session_audio_files(id).unwrap();
        let names: Vec<&str> = files
            .iter()
            .map(|file| {
                Path::new(file)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap()
            })
            .collect();
        assert_eq!(
            names,
            vec!["microphone-20240101-000000.wav", "system-20240101-000000.wav"]
        );
        drop(svc);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A rejected database delete must not have removed the archived audio, and
    /// a successful delete must remove the row before the now-unreferenced
    /// directory.
    #[test]
    fn delete_history_preserves_audio_when_database_delete_rejects() {
        let (base, svc) = isolated_service("delete-order");
        let id = "delete-session";
        let directory = svc.profile().data_dir.join("live").join(id);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("microphone.wav"), b"archived audio").unwrap();
        svc.lock_store()
            .unwrap()
            .insert_live_session(&test_live_record(id, TranscriptionStatus::Completed))
            .unwrap();

        let database = svc.profile().data_dir.join("gigaam.sqlite3");
        {
            let connection = rusqlite::Connection::open(&database).unwrap();
            connection
                .busy_timeout(std::time::Duration::from_secs(5))
                .unwrap();
            connection
                .execute_batch(&format!(
                    "CREATE TRIGGER fail_delete BEFORE DELETE ON transcriptions WHEN old.id = '{id}' BEGIN SELECT RAISE(ABORT, 'forced delete failure'); END;"
                ))
                .unwrap();
        }

        let error = svc.delete_history(id).unwrap_err();
        assert!(
            error.message.contains("forced delete failure"),
            "{}",
            error.message
        );
        assert!(
            directory.join("microphone.wav").exists(),
            "archived audio must survive a rejected database delete"
        );
        assert!(
            svc.lock_store().unwrap().get(id).unwrap().is_some(),
            "the row must still exist after a rejected delete"
        );

        {
            let connection = rusqlite::Connection::open(&database).unwrap();
            connection
                .busy_timeout(std::time::Duration::from_secs(5))
                .unwrap();
            connection.execute_batch("DROP TRIGGER fail_delete;").unwrap();
        }
        svc.delete_history(id).unwrap();
        assert!(!directory.exists(), "cleanup runs after the row is deleted");
        assert!(svc.lock_store().unwrap().get(id).unwrap().is_none());
        drop(svc);
        let _ = std::fs::remove_dir_all(&base);
    }
}
