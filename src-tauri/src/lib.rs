pub mod capture_recovery;
pub mod domain;
pub mod export;
pub mod google_drive;
pub mod drive_outbox;
pub mod backup_blocks;
pub mod backup_files;
pub mod note_images;
pub mod profile_identity;
pub mod finalization;
pub mod gpu_runtime;
pub mod runtime_telemetry;
pub mod external_asr;
pub mod live;
pub mod capture_target;
pub mod asr_compare;
pub mod audio_export;
pub mod record_shortcut;
pub mod model_manager;
pub mod pipeline;
pub mod profiles;
pub mod queue;
pub mod server;
pub mod sidecar_asr;
pub mod storage;
pub mod streaming;
pub mod summarization;
pub mod gguf_runtime;
pub mod legacy_import;
pub mod secret_store;
pub mod summary_profiles;
pub mod webview_prefs;
#[cfg(windows)]
pub mod win_shell;
#[cfg(windows)]
pub mod playback;
pub mod service;
#[cfg(feature = "flutter-bridge")]
pub mod flutter_ffi;

use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(feature = "tauri-shell")]
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::{
        MutexGuard,
        mpsc::{self, Sender},
    },
};

#[cfg(feature = "tauri-shell")]
use domain::{
    TranscriptSegment, Transcription, TranscriptionKind, TranscriptionStatus,
    suppress_microphone_echo,
};
#[cfg(feature = "tauri-shell")]
use export::ExportFormat;
#[cfg(feature = "tauri-shell")]
use live::{ArchiveFormat, LiveCapture, LiveSource, LiveStatus, clamp_gain};
#[cfg(feature = "tauri-shell")]
use model_manager::{ModelManager, ModelStatus, ModelVariant, VariantInfo};
#[cfg(feature = "tauri-shell")]
use pipeline::{LiveScanner, NativeFileProcessor};
#[cfg(feature = "tauri-shell")]
use queue::{FileProcessor, process_next};
#[cfg(feature = "tauri-shell")]
use storage::Store;
#[cfg(feature = "tauri-shell")]
use tauri::Manager;
#[cfg(feature = "tauri-shell")]
use tauri::Emitter;

static ID_SEQUENCE: AtomicU64 = AtomicU64::new(0);
pub(crate) static BUILD_TAG: &str = "b20261007-26";
static SUMMARY_TASK: Mutex<Option<(String, Arc<AtomicBool>, Option<tokio::sync::oneshot::Sender<()>>)>> = Mutex::new(None);

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

pub(crate) fn live_timestamp(now_ms: i64) -> String {
    let seconds = now_ms.div_euclid(1000);
    let days = seconds.div_euclid(86_400);
    let seconds_of_day = seconds.rem_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    let hour = seconds_of_day / 3_600;
    let minute = seconds_of_day / 60 % 60;
    let second = seconds_of_day % 60;
    format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}")
}

/// Best-effort debug log for the recording lifecycle.
/// Written to `<app_data>/gigaam-debug.log`; failures are silently ignored
/// so logging can never break recording.
pub(crate) fn debug_log(path: &Path, message: &str) {
    use std::io::Write as _;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let _ = writeln!(
            file,
            "[{}.{:03}] {message}",
            now.as_secs(),
            now.subsec_millis()
        );
    }
}

pub(crate) fn new_id() -> String {
    format!(
        "{}-{}-{}",
        now_ms(),
        std::process::id(),
        ID_SEQUENCE.fetch_add(1, Ordering::Relaxed)
    )
}

pub(crate) fn new_live_id(now: i64) -> String {
    let timestamp = live_timestamp(now);
    let sequence = ID_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    if sequence == 0 {
        timestamp
    } else {
        format!("{timestamp}-{sequence}")
    }
}

#[cfg(windows)]
pub(crate) fn copy_text_to_windows_clipboard(text: &str) -> Result<(), String> {
    use std::ptr::copy_nonoverlapping;
    use windows::Win32::{
        Foundation::{HANDLE, HWND},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        },
    };
    const CF_UNICODETEXT: u32 = 13;
    let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = utf16.len() * std::mem::size_of::<u16>();
    unsafe {
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes)
            .map_err(|e| format!("GlobalAlloc failed: {e}"))?;
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            return Err("GlobalLock failed".into());
        }
        copy_nonoverlapping(utf16.as_ptr(), ptr, utf16.len());
        let _ = GlobalUnlock(hmem);
        OpenClipboard(Some(HWND(std::ptr::null_mut())))
            .map_err(|e| format!("OpenClipboard failed: {e}"))?;
        let _ = EmptyClipboard();
        let res = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hmem.0)));
        let _ = CloseClipboard();
        res.map_err(|e| format!("SetClipboardData failed: {e}"))?;
    }
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn copy_text_to_windows_clipboard(_text: &str) -> Result<(), String> {
    Err("Native clipboard helper only needed on Windows".into())
}

fn begin_summary(id: &str) -> Result<(Arc<AtomicBool>, tokio::sync::oneshot::Receiver<()>), String> {
    let mut task = SUMMARY_TASK.lock().map_err(|_| "Ошибка суммаризации")?;
    if task.is_some() { return Err("Суммаризация уже выполняется".into()); }
    let cancel = Arc::new(AtomicBool::new(false)); let (tx, rx) = tokio::sync::oneshot::channel();
    *task = Some((id.to_owned(), cancel.clone(), Some(tx))); Ok((cancel, rx))
}
fn end_summary() { if let Ok(mut task) = SUMMARY_TASK.lock() { *task = None; } }
fn cancel_summary_impl(id: &str) -> Result<(), String> {
    let mut task = SUMMARY_TASK.lock().map_err(|_| "Ошибка суммаризации")?;
    if let Some((active, cancel, signal)) = task.as_mut() {
        if active == id { cancel.store(true, Ordering::Release); if let Some(signal) = signal.take() { let _ = signal.send(()); } }
    }
    Ok(())
}
#[cfg(test)]
mod summary_task_tests {
    #[test]
    fn cancellation_is_scoped_and_blocks_restart_until_cleanup() {
        let (cancel, mut rx) = super::begin_summary("one").unwrap();
        super::cancel_summary_impl("other").unwrap();
        assert!(!cancel.load(std::sync::atomic::Ordering::Acquire));
        super::cancel_summary_impl("one").unwrap();
        assert!(cancel.load(std::sync::atomic::Ordering::Acquire));
        assert!(rx.try_recv().is_ok());
        assert!(super::begin_summary("two").is_err());
        super::end_summary();
        assert!(super::begin_summary("two").is_ok());
        super::end_summary();
    }
    #[test]
    fn cancelled_gguf_does_not_start_runtime() {
        let cancel = std::sync::atomic::AtomicBool::new(true);
        let result = crate::gguf_runtime::summarize_cancellable(std::path::Path::new("."), std::path::Path::new("missing.gguf"), "text", "prompt", &cancel);
        assert_eq!(result.unwrap_err(), "Суммаризация остановлена");
    }
}

#[cfg(feature = "tauri-shell")]
mod tauri_shell {
    use super::*;

#[tauri::command]
fn cancel_summary(id: String) -> Result<(), String> {
    super::cancel_summary_impl(&id)
}

#[tauri::command]
async fn download_summary_model(app:tauri::AppHandle)->Result<String,String>{let root=app.path().app_data_dir().map_err(|_|"App data unavailable")?;tauri::async_runtime::spawn_blocking(move||gguf_runtime::download_model(&root,|downloaded,total|{let _=app.emit("summary-model-progress",serde_json::json!({"downloaded":downloaded,"total":total}));})).await.map_err(|_|"Model download failed")?}

#[tauri::command]
async fn installed_summary_model(app:tauri::AppHandle)->Result<Option<String>,String>{let root=app.path().app_data_dir().map_err(|_|"App data unavailable")?;tauri::async_runtime::spawn_blocking(move||gguf_runtime::managed_model(&root)).await.map_err(|_|"Model check failed".into())}

#[tauri::command]
async fn summarize_gguf(id:String,model_path:String,prompt:String,app:tauri::AppHandle,state:tauri::State<'_,Arc<Mutex<Store>>>)->Result<String,String>{
    unload_asr_resources(&app);
    let text=lock_store(&state)?.segments(&id).map_err(|_|"Расшифровка недоступна")?.into_iter().map(|s|s.text).collect::<Vec<_>>().join("\n");
    let root=app.path().app_data_dir().map_err(|_|"App data unavailable")?;
    let (cancel, _rx)=begin_summary(&id)?;
    let result=tauri::async_runtime::spawn_blocking(move||gguf_runtime::summarize_cancellable(&root,std::path::Path::new(&model_path),&text,&prompt,&cancel)).await.map_err(|_|"GGUF task failed".to_owned());
    end_summary(); result?
}

#[tauri::command]
async fn install_summary_runtime(app:tauri::AppHandle)->Result<(),String>{let root=app.path().app_data_dir().map_err(|_|"App data unavailable")?;tauri::async_runtime::spawn_blocking(move||gguf_runtime::install(&root)).await.map_err(|_|"Runtime install task failed")?}

#[tauri::command]
fn set_summary_api_key(key:String,endpoint:String)->Result<(),String>{
    let url=summarization::api_url(&endpoint)?;
    let account=format!("summary-api:{}",url.origin().ascii_serialization());
    let entry=keyring::Entry::new("com.voxtrace.desktop",&account).map_err(|_|"Хранилище ключей недоступно")?;
    if key.is_empty(){match entry.delete_credential(){Ok(())|Err(keyring::Error::NoEntry)=>Ok(()),Err(_)=>Err("Не удалось удалить ключ".into())}}else{entry.set_password(&key).map_err(|_|"Не удалось сохранить ключ".into())}
}
#[tauri::command]
async fn summarize_api(
    id:String,
    endpoint:String,
    model:String,
    prompt:String,
    temperature: Option<f64>,
    max_tokens: Option<u32>,
    timeout_secs: Option<u64>,
    app: tauri::AppHandle,
    state:tauri::State<'_,Arc<Mutex<Store>>>,
)->Result<String,String>{
    summarize_api_with_key(id, endpoint, model, prompt, temperature, max_tokens, timeout_secs, None, app, state).await
}

/// Internal `summarize_api` with an optional pre-resolved credential. The
/// legacy `proofread_transcription` uses it so the key comes from the profile
/// that matches its endpoint+model, never from another profile.
#[allow(clippy::too_many_arguments)]
async fn summarize_api_with_key(
    id:String,
    endpoint:String,
    model:String,
    prompt:String,
    temperature: Option<f64>,
    max_tokens: Option<u32>,
    timeout_secs: Option<u64>,
    api_key: Option<String>,
    app: tauri::AppHandle,
    state:tauri::State<'_,Arc<Mutex<Store>>>,
)->Result<String,String>{
    if !is_external_network_allowed(&app, Some(&endpoint)) {
        return Err("Профиль «Приватный»: отправка расшифровки во внешний API заблокирована".into());
    }
    let text=lock_store(&state)?.segments(&id).map_err(|_|"Расшифровка недоступна")?.into_iter().map(|s|s.text).collect::<Vec<_>>().join("\n");
    let (_,rx)=begin_summary(&id)?;
    let result=tokio::select! {
        result=summarization::summarize_http_configured_with_key_async(
            &text,
            &endpoint,
            &model,
            &prompt,
            false,
            temperature.unwrap_or(0.2),
            max_tokens.unwrap_or(1200),
            timeout_secs.unwrap_or(300),
            api_key.as_deref(),
        )=>result,
        _=rx=>Err("Суммаризация остановлена".into())
    };
    end_summary(); result
}

#[tauri::command]
async fn list_summary_api_models(endpoint:String,key:String,app:tauri::AppHandle)->Result<Vec<String>,String>{
    if !is_external_network_allowed(&app, Some(&endpoint)) {
        return Err("Профиль «Приватный»: внешний запрос заблокирован".into());
    }
    tauri::async_runtime::spawn_blocking(move||summarization::list_api_models(&endpoint,&key)).await.map_err(|_|"Ошибка проверки API")?
}

#[tauri::command]
fn load_summary(
    id: String,
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<String, String> {
    let text = lock_store(&state)?
        .load_summary(&id)
        .map_err(|e| e.to_string())?;
    load_note_images(&app, &text)
}
#[tauri::command]
fn save_summary(
    id: String,
    text: String,
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<(), String> {
    let text = save_note_images(&app, &text)?;
    lock_store(&state)?
        .save_summary(&id, &text)
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn load_comments(
    id: String,
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<String, String> {
    let text = lock_store(&state)?
        .load_comments(&id)
        .map_err(|e| e.to_string())?;
    load_note_images(&app, &text)
}
#[tauri::command]
fn save_comments(
    id: String,
    text: String,
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<(), String> {
    let text = save_note_images(&app, &text)?;
    lock_store(&state)?
        .save_comments(&id, &text)
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn save_summary_export(
    id: String,
    path: String,
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<(), String> {
    std::fs::write(path, load_summary(id, app, state)?).map_err(|e| e.to_string())
}

/// Keep pasted note images as content-addressed files instead of inline base64.
fn save_note_images(app: &tauri::AppHandle, text: &str) -> Result<String, String> {
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    note_images::externalize(&root, text).map_err(|e| e.to_string())
}

fn load_note_images(app: &tauri::AppHandle, text: &str) -> Result<String, String> {
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    note_images::hydrate(&root, text).map_err(|e| e.to_string())
}

#[tauri::command]
async fn summarize_ollama(
    id:String,
    model:Option<String>,
    prompt:String,
    temperature: Option<f64>,
    max_tokens: Option<u32>,
    timeout_secs: Option<u64>,
    app: tauri::AppHandle,
    state:tauri::State<'_,Arc<Mutex<Store>>>,
)->Result<String,String>{
    unload_asr_resources(&app);
    let text=lock_store(&state)?.segments(&id).map_err(|_|"Не удалось прочитать расшифровку")?
        .into_iter().map(|segment|segment.text).collect::<Vec<_>>().join("\n");
    let (_,rx)=begin_summary(&id)?;
    let result=tokio::select! {
        result=summarization::summarize_http_configured_async(
            &text,
            "",
            model.as_deref().unwrap_or("qwen3.5:4b"),
            &prompt,
            true,
            temperature.unwrap_or(0.2),
            max_tokens.unwrap_or(1200),
            timeout_secs.unwrap_or(300),
        )=>result,
        _=rx=>Err("Суммаризация остановлена".into())
    };
    end_summary(); result
}

#[tauri::command]
fn load_proofread(id: String, state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<String, String> {
    lock_store(&state)?.load_proofread(&id).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_proofread(id: String, text: String, state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<(), String> {
    lock_store(&state)?.save_proofread(&id, &text).map_err(|e| e.to_string())
}

#[tauri::command]
async fn proofread_transcription(
    id: String,
    source: String,
    endpoint: String,
    model: String,
    model_path: String,
    temperature: Option<f64>,
    max_tokens: Option<u32>,
    timeout_secs: Option<u64>,
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<String, String> {
    let prompt = "Выполни аккуратную корректуру текста расшифровки: расставь знаки препинания, исправь явные опечатки и распознанные сбои, сохраняя смысл, термины и исходный язык. НЕ пересказывай и НЕ сокращай текст. Верни только вычитанный текст.";
    let out = match source.as_str() {
        "ollama" => {
            summarize_ollama(
                id.clone(),
                (!model.trim().is_empty()).then_some(model),
                prompt.to_string(),
                temperature,
                max_tokens,
                timeout_secs,
                app,
                state.clone(),
            )
            .await?
        }
        "api" => {
            // The old screen sends only endpoint+model; resolve the credential
            // from the profile that matches both (never another profile's key).
            let key = {
                let store = lock_store(&state)?;
                Some(summary_profiles::legacy_endpoint_model_key(&store, &endpoint, &model))
            };
            summarize_api_with_key(
                id.clone(),
                endpoint,
                model,
                prompt.to_string(),
                temperature,
                max_tokens,
                timeout_secs,
                key,
                app,
                state.clone(),
            )
            .await?
        }
        "gguf" => {
            summarize_gguf(id.clone(), model_path, prompt.to_string(), app, state.clone()).await?
        }
        other => return Err(format!("Неизвестный источник корректуры: {other}")),
    };
    lock_store(&state)?.save_proofread(&id, &out).map_err(|e| e.to_string())?;
    Ok(out)
}

#[tauri::command]
async fn list_summary_models()->Result<Vec<String>,String>{
    tauri::async_runtime::spawn_blocking(summarization::local_ollama_models).await.map_err(|_|"Ошибка списка моделей")?
}

// ---- Summary provider profiles (settings v2) ----

#[tauri::command]
fn summary_prompt_presets() -> Vec<summary_profiles::PromptPreset> {
    summary_profiles::builtin_presets()
}

#[tauri::command]
fn set_summary_profile_key(profile_id: String, key: String) -> Result<(), String> {
    summary_profiles::set_profile_key(&profile_id, &key)
}

#[tauri::command]
async fn list_summary_profile_models(
    profile_id: String,
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<Vec<String>, String> {
    let profile = {
        let store = lock_store(&state)?;
        let settings = summary_profiles::load_settings(&store)?;
        settings
            .profiles
            .iter()
            .find(|profile| profile.id == profile_id)
            .cloned()
            .ok_or("Профиль суммаризации не найден")?
    };
    // Every profile that talks to a remote host needs the external network
    // permission — including a remote Ollama endpoint.
    if summary_profiles::profile_is_remote(&profile)
        && !is_external_network_allowed(&app, Some(&profile.endpoint))
    {
        return Err("Профиль «Приватный»: внешний запрос заблокирован".into());
    }
    tauri::async_runtime::spawn_blocking(move || summary_profiles::list_profile_models(&profile))
        .await
        .map_err(|_| "Ошибка списка моделей".to_owned())?
}

/// Run the summarization pipeline for one recording and return the final text.
/// The summary is never written here: a cancelled or failed run must not
/// overwrite the previous one.
#[tauri::command]
async fn summarize_recording(
    id: String,
    profile_id: Option<String>,
    prompt: Option<String>,
    stream: Option<bool>,
    model: Option<String>,
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<String, String> {
    let (settings, profile) = {
        let store = lock_store(&state)?;
        let settings = summary_profiles::load_settings(&store)?;
        let profile = settings
            .profile(profile_id.as_deref())
            .cloned()
            .ok_or("Профиль суммаризации не найден")?;
        (settings, profile)
    };
    let transcript = lock_store(&state)?
        .segments(&id)
        .map_err(|_| "Расшифровка недоступна")?
        .into_iter()
        .map(|segment| segment.text)
        .collect::<Vec<_>>()
        .join("\n");
    if transcript.trim().is_empty() {
        return Err("Нет текста для суммаризации".into());
    }
    // Every profile that talks to a remote host needs the external network
    // permission — including a remote Ollama endpoint.
    if summary_profiles::profile_is_remote(&profile)
        && !is_external_network_allowed(&app, Some(&profile.endpoint))
    {
        return Err("Профиль «Приватный»: отправка расшифровки во внешний API заблокирована".into());
    }
    if profile.kind == "gguf" {
        unload_asr_resources(&app);
    }
    let resolved_prompt = summary_profiles::resolve_prompt(&settings, prompt.as_deref());
    let request = summary_profiles::PipelineRequest::new(
        &profile,
        &id,
        &transcript,
        &resolved_prompt,
        model.as_deref(),
        stream.unwrap_or(false),
        app.path().app_data_dir().ok(),
    );
    let (cancel, rx) = begin_summary(&id)?;
    let emitter = app.clone();
    let emit: summary_profiles::EventFn = Arc::new(move |payload| {
        let _ = emitter.emit(summary_profiles::SUMMARY_EVENT, payload);
    });
    // The pipeline owns the cancellation: on cancel it raises the flag and
    // joins the local worker before returning, so the summary slot is only
    // released once nothing is running anymore.
    let result = summary_profiles::run_pipeline(&request, cancel, emit, rx).await;
    end_summary();
    result
}

#[tauri::command]
async fn google_drive_connect(app: tauri::AppHandle) -> Result<(),String> {
    let root=app.path().app_data_dir().map_err(|_|"App data unavailable")?;
    tauri::async_runtime::spawn_blocking(move || { google_drive::connect(|url| {
        use tauri_plugin_opener::OpenerExt;
        app.opener().open_url(url, None::<String>).map_err(|_| "Could not open system browser".into())
    })?; drive_outbox::resume(&root) }).await.map_err(|_| "Google connection task failed")?
}
#[tauri::command]
async fn google_drive_disconnect() -> Result<(),String> {
    tauri::async_runtime::spawn_blocking(google_drive::disconnect).await.map_err(|_| "Google disconnect task failed")?
}
#[tauri::command]
fn google_drive_connected() -> bool { google_drive::connected() }

#[tauri::command]
async fn google_drive_queue_status(app:tauri::AppHandle)->Result<drive_outbox::QueueStatus,String>{
    let path=app.path().app_data_dir().map_err(|_|"App data unavailable")?.join("drive-outbox.sqlite");
    tauri::async_runtime::spawn_blocking(move||drive_outbox::Outbox::open(&path).and_then(|queue|queue.status()).map_err(|_|"Drive queue status unavailable".into())).await.map_err(|_|"Drive status worker failed")?
}

#[tauri::command]
async fn google_drive_prepare_folder() -> Result<String,String> {
    tauri::async_runtime::spawn_blocking(google_drive::ensure_folder).await.map_err(|_| "Google folder task failed")?
}

#[tauri::command]
async fn google_drive_upload(id: String, app: tauri::AppHandle, state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<(),String> {
    // Prepare the same timeline-aligned mix used by Desktop playback.
    if lock_store(&state)?.get(&id).map_err(|e|e.to_string())?.is_some_and(|record|matches!(record.kind,TranscriptionKind::Live)) {
        mixed_session_audio_blocking(id.clone(),app.clone())?;
    }
    queue_drive_snapshot(id,None,app,state).await
}

#[tauri::command]
async fn google_drive_resolve(id:String,parents:Vec<String>,app:tauri::AppHandle,state:tauri::State<'_,Arc<Mutex<Store>>>)->Result<(),String>{
    if parents.len()<2||parents.len()>32{return Err("Select two or more conflicting revisions".into());}
    queue_drive_snapshot(id,Some(parents),app,state).await
}

async fn queue_drive_snapshot(id:String,merge_parents:Option<Vec<String>>,app:tauri::AppHandle,state:tauri::State<'_,Arc<Mutex<Store>>>)->Result<(),String>{
    if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") { return Err("Invalid recording ID".into()); }
    let (record, segments, organization) = {
        let store = lock_store(&state)?;
        (store.get(&id).map_err(|e|e.to_string())?.ok_or("Recording not found")?, store.segments(&id).map_err(|e|e.to_string())?, store.load_organization().map_err(|e|e.to_string())?)
    };
    if matches!(record.status, TranscriptionStatus::Transcribing | TranscriptionStatus::Preparing) { return Err("Wait until recording/recognition completes".into()); }
    let root = app.path().app_data_dir().map_err(|_|"App data unavailable")?;
    tauri::async_runtime::spawn_blocking(move || -> Result<(),String> {
        let mut paths=Vec::new();
        if let Ok(entries)=std::fs::read_dir(root.join("live").join(&id)) {
            for entry in entries.flatten(){let path=entry.path();if matches!(path.extension().and_then(|s|s.to_str()),Some("ogg"|"wav"|"flac"|"mp3"|"webm"|"m4a")){paths.push(path);}}
        }
        paths.sort();
        if paths.is_empty(){let path=PathBuf::from(record.audio_path.as_ref().unwrap_or(&record.source_path));if path.is_file(){paths.push(path);}}
        let offsets=std::fs::read(root.join("live").join(&id).join("tracks.json")).ok().and_then(|bytes|serde_json::from_slice::<serde_json::Value>(&bytes).ok());
        let mut manifest=serde_json::json!({"version":1,"recording":record,"segments":segments,"tracks":offsets,"organization":organization});
        if let Some(parents)=merge_parents{
            let lineage=drive_outbox::snapshot_lineage(&root,&id)?.ok_or("Restore a conflict version before resolving")?;
            let branches=google_drive::discover_branches()?;
            google_drive::validate_merge_selection(&lineage.original_id,&parents,&branches)?;
            manifest["merge_parents"]=serde_json::to_value(parents).map_err(|_|"Merge parents invalid")?;
        }
        drive_outbox::enqueue_recording(&root,&id,manifest,&paths)
    }).await.map_err(|_|"Drive backup worker failed")?
}

#[tauri::command]
async fn google_drive_snapshots() -> Result<Vec<google_drive::RemoteFile>,String> {
    tauri::async_runtime::spawn_blocking(google_drive::list_snapshots).await.map_err(|_|"Drive discovery worker failed")?
}

#[tauri::command]
async fn google_drive_branches()->Result<Vec<google_drive::SnapshotBranch>,String>{
    tauri::async_runtime::spawn_blocking(google_drive::discover_branches).await.map_err(|_|"Drive branch discovery failed")?
}

#[tauri::command]
async fn google_drive_tree()->Result<google_drive::SnapshotTree,String>{
    tauri::async_runtime::spawn_blocking(google_drive::discover_snapshot_tree).await.map_err(|_|"Drive tree discovery failed")?
}

#[tauri::command]
fn google_drive_selection(state:tauri::State<'_,Arc<Mutex<Store>>>)->Result<serde_json::Value,String>{
    let value=lock_store(&state)?.drive_selection().map_err(|_|"Drive selection unavailable")?;
    serde_json::from_str(&value).map_err(|_|"Drive selection invalid".into())
}

#[tauri::command]
fn google_drive_save_selection(local:Vec<String>,remote:Vec<String>,state:tauri::State<'_,Arc<Mutex<Store>>>)->Result<(),String>{
    if local.len()>10000||remote.len()>10000||local.iter().chain(remote.iter()).any(|id|id.is_empty()||id.len()>512){return Err("Invalid Drive selection".into());}
    let value=serde_json::json!({"local":local,"remote":remote}).to_string();
    lock_store(&state)?.save_drive_selection(&value).map_err(|_|"Could not save Drive selection".into())
}

#[tauri::command]
async fn google_drive_trash_snapshot(file_id:String)->Result<(),String>{
    tauri::async_runtime::spawn_blocking(move||google_drive::trash_snapshot(&file_id)).await.map_err(|_|"Drive trash worker failed")?
}

#[tauri::command]
fn google_drive_restored_ids(file_ids:Vec<String>,state:tauri::State<'_,Arc<Mutex<Store>>>)->Result<std::collections::HashMap<String,String>,String>{
    if file_ids.len()>10000{return Err("Too many snapshots".into());}
    let store=lock_store(&state)?;let mut result=std::collections::HashMap::new();
    for file_id in file_ids{if let Some(local_id)=store.restored_snapshot(&file_id).map_err(|_|"Restore lookup failed")?{result.insert(file_id,local_id);}}
    Ok(result)
}

#[tauri::command]
async fn google_drive_local_lineage(ids:Vec<String>,app:tauri::AppHandle)->Result<std::collections::HashMap<String,serde_json::Value>,String>{
    if ids.len()>10000{return Err("Too many recordings".into());}
    let root=app.path().app_data_dir().map_err(|_|"App data unavailable")?;
    tauri::async_runtime::spawn_blocking(move||{
        let mut result=std::collections::HashMap::new();
        for id in ids{if let Some(lineage)=drive_outbox::snapshot_lineage(&root,&id)?{result.insert(id,serde_json::json!({"original_id":lineage.original_id,"revision":lineage.revision}));}}
        Ok(result)
    }).await.map_err(|_|"Lineage lookup failed")?
}

#[tauri::command]
async fn google_drive_restore(file_id:String, app:tauri::AppHandle, state:tauri::State<'_,Arc<Mutex<Store>>>) -> Result<String,String> {
    let store=state.inner().clone();
    let root=app.path().app_data_dir().map_err(|_|"App data unavailable")?;
    tauri::async_runtime::spawn_blocking(move || -> Result<String,String> {
        if let Some(id)=store.lock().map_err(|_|"Store unavailable")?.restored_snapshot(&file_id).map_err(|_|"Restore lookup failed")? {return Ok(id);}
        // Always restore as a separate stable local copy; never overwrite edits.
        let id=new_id(); let directory=root.join("live").join(&id);
        std::fs::create_dir_all(&directory).map_err(|_|"Restore directory unavailable")?;
        let manifest=directory.join("manifest.json");
        google_drive::download_file(&file_id,&manifest,8*1024*1024)?;
        let mut value:serde_json::Value=serde_json::from_slice(&std::fs::read(&manifest).map_err(|_|"Manifest unavailable")?).map_err(|_|"Invalid backup manifest")?;
        let mappings=drive_outbox::local_folder_mappings(&root)?;
        value["local_folder_mappings"]=serde_json::to_value(mappings).map_err(|_|"Folder mapping serialization failed")?;
        google_drive::validate_manifest(&value)?;
        if value["version"]!=1{return Err("Unsupported backup version".into());}
        let mut recording:Transcription=serde_json::from_value(value["recording"].clone()).map_err(|_|"Invalid recording metadata")?;
        let segments:Vec<TranscriptSegment>=serde_json::from_value(value["segments"].clone()).map_err(|_|"Invalid transcript")?;
        let audio=value["audio"].as_array().ok_or("Backup audio missing")?;
        if audio.is_empty()||audio.len()>8{return Err("Invalid backup track count".into());}
        let mut paths=Vec::new();
        for (index,track) in audio.iter().enumerate(){
            let name=track["original_filename"].as_str().ok_or("Track filename missing")?;
            if name.contains(['/', '\\'])||name.contains("..")||name.len()>240{return Err("Unsafe backup filename".into());}
            let extension=Path::new(name).extension().and_then(|s|s.to_str()).ok_or("Track extension missing")?;
            if !["ogg","wav","flac","mp3","webm","m4a"].contains(&extension){return Err("Unsupported backup audio".into());}
            let path=directory.join(format!("restored-{index}.{extension}"));
             google_drive::download_file_with_progress(track["file_id"].as_str().ok_or("Track ID missing")?,&path,512*1024*1024,|downloaded,total|{let _=app.emit("drive-download-progress",serde_json::json!({"snapshot":file_id,"track":index,"tracks":audio.len(),"downloaded":downloaded,"total":total,"phase":"downloading"}));})?;
            use sha2::{Digest,Sha256};use std::io::Read;
            let expected=track["sha256"].as_str().ok_or("Legacy backup has no integrity hash; cannot safely restore")?;
            let mut file=std::fs::File::open(&path).map_err(|_|"Downloaded audio unavailable")?;let mut hash=Sha256::new();let mut buffer=[0u8;65536];let mut size=0u64;
            loop{let n=file.read(&mut buffer).map_err(|_|"Restore checksum failed")?;if n==0{break;}size+=n as u64;hash.update(&buffer[..n]);}
             let integrity_ok=track["bytes"].as_u64()==Some(size)&&format!("{:x}",hash.finalize())==expected;
             let _=app.emit("drive-download-progress",serde_json::json!({"snapshot":file_id,"track":index,"tracks":audio.len(),"downloaded":size,"total":size,"phase":"verifying"}));
             if !integrity_ok{return Err("Restored audio integrity mismatch".into());}
             let _=app.emit("drive-download-progress",serde_json::json!({"snapshot":file_id,"track":index,"tracks":audio.len(),"downloaded":size,"total":size,"phase":"verified"}));
            paths.push(path);
        }
        if let Some(tracks)=value["tracks"].as_array(){
            let mut restored=Vec::new();
            for track in tracks {
                let name=track["file"].as_str().ok_or("Invalid track offset filename")?;
                let offset=track["offset_seconds"].as_f64().ok_or("Invalid track offset")?;
                if !offset.is_finite()||offset<0.0{return Err("Invalid track offset".into());}
                let index=audio.iter().position(|item|item["original_filename"].as_str()==Some(name)).ok_or("Offset references missing track")?;
                restored.push(serde_json::json!({"file":paths[index].file_name().and_then(|s|s.to_str()),"offset_seconds":offset}));
            }
            std::fs::write(directory.join("tracks.json"),serde_json::to_vec(&restored).map_err(|_|"Offset serialization failed")?).map_err(|_|"Offset restore failed")?;
        }
        recording.id=id.clone();recording.source_filename=format!("{} (Drive)",recording.source_filename);
        recording.source_path=paths[0].to_string_lossy().into();recording.audio_path=Some(recording.source_path.clone());
        recording.status=TranscriptionStatus::Completed;recording.queue_visible=false;
        let mut store=store.lock().map_err(|_|"Store unavailable")?;
        let segments:Vec<_>=segments.into_iter().enumerate().map(|(index,mut segment)|{segment.transcription_id=id.clone();segment.id=format!("{id}:{index}");segment.index=index;segment}).collect();
        store.restore_snapshot_organized(&file_id,&recording,&segments,&value).map_err(|_|"Could not atomically restore recording".into())
    }).await.map_err(|_|"Drive restore worker failed")?
}

#[derive(Clone)]
struct WorkstationRuntime {
    app_data_dir: PathBuf,
    device_config: Arc<Mutex<gpu_runtime::DeviceConfig>>,
    settings: Arc<Mutex<profiles::WorkstationSettings>>,
    external_stt: Arc<Mutex<external_asr::ExternalSttConfig>>,
    last_run: Arc<Mutex<Option<(String, String, String, Option<String>)>>>,
    shared_processor: Arc<Mutex<Option<NativeFileProcessor>>>,
    shared_processor_gen: Arc<AtomicU64>,
}

fn is_external_network_allowed(app: &tauri::AppHandle, target_url: Option<&str>) -> bool {
    let Some(runtime) = app.try_state::<WorkstationRuntime>() else {
        return true;
    };
    let allow_external = runtime.settings.lock().unwrap().allow_external_network;
    if allow_external {
        return true;
    }
    match target_url {
        Some(url) => summary_profiles::endpoint_is_loopback(url),
        None => false,
    }
}

fn unload_asr_resources(app: &tauri::AppHandle) {
    if let Some(runtime) = app.try_state::<WorkstationRuntime>() {
        runtime.shared_processor_gen.fetch_add(1, Ordering::AcqRel);
        let mut guard = runtime.shared_processor.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
    }
    sidecar_asr::unload_sidecar();
}

#[tauri::command]
fn copy_to_clipboard(text: String) -> Result<(), String> {
    copy_text_to_windows_clipboard(&text)
}

#[tauri::command]
fn show_main_window(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    Ok(())
}

/// Reports whether an upstream GigaAM Desktop library exists next to this
/// installation. Read-only: nothing is created or modified by this call.
#[tauri::command]
async fn legacy_import_status(
    app: tauri::AppHandle,
    source: Option<String>,
) -> Result<legacy_import::LegacyImportStatus, String> {
    let current = app.path().app_data_dir().map_err(|_| "App data unavailable")?;
    tauri::async_runtime::spawn_blocking(move || {
        let legacy = source.map(PathBuf::from).or_else(legacy_import::default_legacy_root);
        match legacy {
            Some(root) => legacy_import::inspect(&root, &current),
            None => legacy_import::LegacyImportStatus::default(),
        }
    })
    .await
    .map_err(|_| "Legacy inspection failed".to_string())
}

/// Copies a legacy library into the VOXTRACE data directory once. The source
/// directory is only read; the call is a no-op when history already exists.
#[tauri::command]
async fn legacy_import_apply(
    app: tauri::AppHandle,
    source: Option<String>,
) -> Result<legacy_import::ImportReport, String> {
    let current = app.path().app_data_dir().map_err(|_| "App data unavailable")?;
    tauri::async_runtime::spawn_blocking(move || {
        let legacy = source
            .map(PathBuf::from)
            .or_else(legacy_import::default_legacy_root)
            .ok_or_else(|| "Legacy library location is unknown".to_string())?;
        legacy_import::import(&legacy, &current)
    })
    .await
    .map_err(|_| "Legacy import task failed".to_string())?
}

#[tauri::command]
async fn gpu_status(app: tauri::AppHandle) -> Result<gpu_runtime::GpuStatusReport, String> {
    let runtime = app.state::<WorkstationRuntime>().inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let cfg = runtime.device_config.lock().unwrap().clone();
        let last = runtime.last_run.lock().unwrap().clone();
        let (backend, provider, device, fallback) = match last {
            Some((b, p, d, f)) => (Some(b), Some(p), Some(d), f),
            None => (None, None, None, None),
        };
        gpu_runtime::build_gpu_status_report(
            &cfg,
            &runtime.app_data_dir,
            backend,
            provider,
            device,
            fallback,
        )
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn runtime_telemetry(app: tauri::AppHandle) -> crate::runtime_telemetry::RuntimeTelemetry {
    let mode = {
        let runtime = app.state::<WorkstationRuntime>();
        let guard = match runtime.device_config.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.mode
    };
    let selected = app.state::<ModelManager>().selected().id().to_string();
    crate::runtime_telemetry::snapshot(
        crate::runtime_telemetry::mode_label(mode),
        Some(&selected),
    )
}

#[tauri::command]
fn get_device_config(runtime: tauri::State<'_, WorkstationRuntime>) -> gpu_runtime::DeviceConfig {
    runtime.device_config.lock().unwrap().clone()
}

#[tauri::command]
async fn set_device_config(
    config: gpu_runtime::DeviceConfig,
    app: tauri::AppHandle,
) -> Result<gpu_runtime::DeviceConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let live = app.state::<LiveState>();
        let _guard = live.reconfiguration_guard()?;
        let state = app.state::<Arc<Mutex<Store>>>();
        let runtime = app.state::<WorkstationRuntime>();
        let json = serde_json::to_string(&config).map_err(|e| e.to_string())?;
        lock_store(&state)?
            .set_setting("asr_device_config_v1", &json)
            .map_err(|e| e.to_string())?;
        *runtime.device_config.lock().unwrap() = config.clone();
        gpu_runtime::invalidate_probe_cache();
        unload_asr_resources(&app);
        Ok(config)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn unload_asr_model(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || unload_asr_resources(&app))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn get_transcription_telemetry(
    id: String,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<Option<gpu_runtime::AsrRunTelemetry>, String> {
    let raw = lock_store(&state)?
        .load_telemetry(&id)
        .map_err(|e| e.to_string())?;
    raw.map(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
        .transpose()
}

#[tauri::command]
async fn install_cuda_runtime(
    app: tauri::AppHandle,
) -> Result<gpu_runtime::CudaRuntimeInstallResult, String> {
    let runtime = app.state::<WorkstationRuntime>().inner().clone();
    let dir = gpu_runtime::cuda_runtime_dir(&runtime.app_data_dir);
    let device_id = runtime.device_config.lock().unwrap().cuda_device_id;
    let app_clone = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let res = gpu_runtime::install_cuda_runtime(&dir, |stage, downloaded, total| {
            let _ = app_clone.emit(
                "cuda-runtime-progress",
                serde_json::json!({
                    "stage": stage,
                    "downloaded": downloaded,
                    "total": total,
                }),
            );
        })
        .map_err(|e| format!("{e:#}"))?;
        let _ = app_clone.emit(
            "cuda-runtime-progress",
            serde_json::json!({
                "stage": "Проверка CUDA реальным GPU-инференсом…",
                "downloaded": 0,
                "total": 0,
            }),
        );
        gpu_runtime::verify_cuda_runtime(&dir, device_id).map_err(|e| format!("{e:#}"))?;
        Ok::<gpu_runtime::CudaRuntimeInstallResult, String>(res)
    })
    .await
    .map_err(|e| e.to_string())??;
    unload_asr_resources(&app);
    Ok(res)
}

#[tauri::command]
async fn verify_cuda_runtime(app: tauri::AppHandle) -> Result<(), String> {
    let runtime = app.state::<WorkstationRuntime>().inner().clone();
    let dir = gpu_runtime::cuda_runtime_dir(&runtime.app_data_dir);
    let device_id = runtime.device_config.lock().unwrap().cuda_device_id;
    tauri::async_runtime::spawn_blocking(move || {
        gpu_runtime::verify_cuda_runtime(&dir, device_id).map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(())
}

#[tauri::command]
async fn get_sidecar_status(app: tauri::AppHandle) -> Result<sidecar_asr::SidecarStatus, String> {
    let data_dir = app.state::<WorkstationRuntime>().app_data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || sidecar_asr::sidecar_status(&data_dir))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn install_asr_sidecar(app: tauri::AppHandle) -> Result<sidecar_asr::SidecarStatus, String> {
    let data_dir = app.state::<WorkstationRuntime>().app_data_dir.clone();
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        sidecar_asr::install_sidecar(&data_dir, |stage| {
            let _ = app_clone.emit("sidecar-install-progress", serde_json::json!({ "stage": stage }));
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_external_stt_config(
    runtime: tauri::State<'_, WorkstationRuntime>,
) -> external_asr::ExternalSttConfig {
    let mut cfg = runtime.external_stt.lock().unwrap().clone();
    cfg.has_api_key = external_asr::has_api_key();
    cfg
}

#[tauri::command]
fn save_external_stt_config(
    mut config: external_asr::ExternalSttConfig,
    api_key: Option<String>,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
    runtime: tauri::State<'_, WorkstationRuntime>,
) -> Result<external_asr::ExternalSttConfig, String> {
    if let Some(key) = api_key {
        external_asr::set_api_key(&key).map_err(|e| e.to_string())?;
    }
    config.has_api_key = external_asr::has_api_key();
    let json = serde_json::to_string(&config).map_err(|e| e.to_string())?;
    lock_store(&state)?
        .set_setting("external_stt_config_v1", &json)
        .map_err(|e| e.to_string())?;
    *runtime.external_stt.lock().unwrap() = config.clone();
    Ok(config)
}

#[tauri::command]
async fn test_external_stt(
    app: tauri::AppHandle,
    config: Option<external_asr::ExternalSttConfig>,
) -> Result<Vec<String>, String> {
    let runtime = app.state::<WorkstationRuntime>();
    let cfg = config.unwrap_or_else(|| runtime.external_stt.lock().unwrap().clone());
    let private_mode = !runtime.settings.lock().unwrap().allow_external_network;
    tauri::async_runtime::spawn_blocking(move || {
        external_asr::list_models(&cfg, private_mode).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn list_profiles() -> Vec<profiles::WorkstationProfile> {
    profiles::builtin_profiles()
}

#[tauri::command]
fn get_workstation_settings(
    runtime: tauri::State<'_, WorkstationRuntime>,
) -> profiles::WorkstationSettings {
    runtime.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_workstation_settings(
    settings: profiles::WorkstationSettings,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
    runtime: tauri::State<'_, WorkstationRuntime>,
) -> Result<profiles::WorkstationSettings, String> {
    let json = serde_json::to_string(&settings).map_err(|e| e.to_string())?;
    lock_store(&state)?
        .set_setting("workstation_settings_v1", &json)
        .map_err(|e| e.to_string())?;
    *runtime.settings.lock().unwrap() = settings.clone();
    Ok(settings)
}

#[tauri::command]
fn apply_profile(
    profile_id: profiles::ProfileId,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
    runtime: tauri::State<'_, WorkstationRuntime>,
    models: tauri::State<'_, ModelManager>,
) -> Result<profiles::WorkstationSettings, String> {
    let Some(profile) = profiles::builtin_profiles()
        .into_iter()
        .find(|p| p.id == profile_id)
    else {
        return Err("Профиль не найден".into());
    };
    let mut current = runtime.settings.lock().unwrap().clone();
    current.active_profile = profile.id;
    if profile.id != profiles::ProfileId::Custom {
        current.punctuation = profile.punctuation;
        current.auto_copy = profile.auto_copy;
        current.auto_summarize = profile.auto_summarize;
        current.default_diarize = profile.diarize;
        current.allow_external_network = profile.allow_external_network;
        if let Ok(variant) = ModelVariant::parse(&profile.model_variant) {
            if model_manager::variant_ready(&models.directory(), variant) {
                let _ = models.select(variant);
            }
        }
    }
    let json = serde_json::to_string(&current).map_err(|e| e.to_string())?;
    let store = lock_store(&state)?;
    store
        .set_setting("workstation_settings_v1", &json)
        .map_err(|e| e.to_string())?;
    let _ = store.set_phrase_recognition(profile.phrase_recognition);
    *runtime.settings.lock().unwrap() = current.clone();
    Ok(current)
}

// ---------------------------------------------------------------------------
// Whole-library Google Drive backup
//
// One verified replica of the library on Drive: ordinary files mirroring
// `live/`, `imports/` and `images/`, published through a manifest pointer that
// only moves after every file was uploaded and read back. Restores are staged
// and verified separately, then swapped in on an explicit confirmation while
// the previous library is kept for rollback.
// ---------------------------------------------------------------------------

#[derive(Default, Clone, serde::Serialize)]
struct LibraryBackupStatus {
    pending_backup: bool,
    progress: LibraryProgress,
    prepared_restore: Option<String>,
    automatic: bool,
    running: bool,
    last_success_ms: Option<i64>,
    error: Option<String>,
}

#[derive(Default, Clone, serde::Serialize)]
struct LibraryProgress {
    operation: &'static str,
    current: String,
    total: u64,
    done: u64,
    files: std::collections::BTreeMap<String, (u64, u64)>,
}

fn library_progress(state: &LibraryBackupState, path: &str, done: u64, total: u64) {
    if let Ok(mut status) = state.lock() {
        let progress = &mut status.progress;
        if path.is_empty() {
            progress.total = total;
        } else {
            // Initial inventory entries don't mark a file as active.
            if done != backup_blocks::INVENTORY_ONLY {
                progress.current = path.into();
            }
            let done = if done == backup_blocks::INVENTORY_ONLY {
                0
            } else {
                done
            };
            let previous = progress.files.insert(path.into(), (done, total));
            progress.done += done.saturating_sub(previous.map_or(0, |entry| entry.0));
        }
    }
}

type LibraryBackupState = Arc<Mutex<LibraryBackupStatus>>;

#[tauri::command]
fn library_backup_status(
    app: tauri::AppHandle,
    state: tauri::State<'_, LibraryBackupState>,
) -> Result<LibraryBackupStatus, String> {
    let mut status = state
        .lock()
        .map_err(|_| "Backup status unavailable")?
        .clone();
    status.pending_backup =
        app.path().app_data_dir().is_ok_and(|root| pending_library_manifest(&root).is_file());
    Ok(status)
}

#[tauri::command]
async fn library_backup_save_now(
    app: tauri::AppHandle,
    state: tauri::State<'_, LibraryBackupState>,
) -> Result<(), String> {
    let root = app.path().app_data_dir().map_err(|error| error.to_string())?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || run_library_backup(&root, &state, false))
        .await
        .map_err(|_| "Library backup task failed")?
}

#[tauri::command]
async fn library_backup_prepare_restore(
    app: tauri::AppHandle,
    state: tauri::State<'_, LibraryBackupState>,
) -> Result<String, String> {
    let root = app.path().app_data_dir().map_err(|error| error.to_string())?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = LibraryBackupOperation::begin(&state)?;
        state
            .lock()
            .map_err(|_| "Backup status unavailable")?
            .progress
            .operation = "restore";
        let cache = root.join("library-backup");
        let parent = cache.join("restores");
        std::fs::create_dir_all(&parent).map_err(|error| error.to_string())?;
        let id = new_id();
        let staging = parent.join(&id);
        if let Err(error) = google_drive::restore_current_library(
            &cache.join("blocks"),
            &staging,
            Some(&root),
            &mut |path, done, total| library_progress(&state, path, done, total),
        ) {
            let error = error.to_string();
            state
                .lock()
                .map_err(|_| "Backup status unavailable")?
                .error = Some(error.clone());
            return Err(error);
        }
        state
            .lock()
            .map_err(|_| "Backup status unavailable")?
            .prepared_restore = Some(id.clone());
        Ok(id)
    })
    .await
    .map_err(|_| "Library restore task failed")?
}

#[tauri::command]
fn library_backup_apply_restore(
    app: tauri::AppHandle,
    state: tauri::State<'_, LibraryBackupState>,
    store: tauri::State<'_, Arc<Mutex<Store>>>,
    id: String,
) -> Result<(), String> {
    let operation = LibraryBackupOperation::begin(state.inner())?;
    let root = app.path().app_data_dir().map_err(|error| error.to_string())?;
    if state
        .lock()
        .map_err(|_| "Backup status unavailable")?
        .prepared_restore
        .as_deref()
        != Some(&id)
    {
        return Err("Restore has not been prepared".into());
    }
    if lock_store(&store)?
        .has_active()
        .map_err(|error| error.to_string())?
    {
        return Err("Wait for recording and recognition to finish".into());
    }
    let cache = root.join("library-backup");
    let temporary = cache.join(format!("{id}.pending"));
    std::fs::write(&temporary, &id)
        .and_then(|()| std::fs::rename(&temporary, cache.join("pending-restore")))
        .map_err(|error| error.to_string())?;
    std::mem::forget(operation);
    app.restart();
}

// Resume a confirmed switch before any worker opens the library. An existing
// rollback directory records which original entries have already been moved.
fn apply_pending_library_restore(root: &std::path::Path) -> anyhow::Result<()> {
    let cache = root.join("library-backup");
    let pending = cache.join("pending-restore");
    let id = match std::fs::read_to_string(&pending) {
        Ok(id) => id,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    anyhow::ensure!(
        !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
        "Invalid restore identifier"
    );
    let staging = cache.join("restores").join(&id);
    let rollback = cache.join(format!("previous-{id}"));
    let original_saved = rollback.join("original-saved");
    if !original_saved.try_exists()? {
        anyhow::ensure!(
            staging.join("gigaam.sqlite3").is_file(),
            "Prepared library database is missing"
        );
    }
    let old_prefix = staging.canonicalize()?.to_string_lossy().into_owned();
    std::fs::create_dir_all(&rollback)?;
    let entries = [
        "gigaam.sqlite3-wal",
        "gigaam.sqlite3-shm",
        "gigaam.sqlite3-journal",
        "live",
        "imports",
        "images",
        "gigaam.sqlite3",
    ];
    if !original_saved.try_exists()? {
        let unfinished_backup = pending_library_manifest(root);
        if unfinished_backup.try_exists()? {
            std::fs::rename(
                unfinished_backup.parent().unwrap(),
                rollback.join("pending-files-v2"),
            )?;
        }
        for name in entries {
            let source = root.join(name);
            if source.try_exists()? {
                let saved = rollback.join(name);
                anyhow::ensure!(
                    !saved.try_exists()?,
                    "Original and rollback entries both exist: {name}"
                );
                std::fs::rename(source, saved)?;
            }
        }
        std::fs::create_dir(&original_saved)?;
    }
    for name in ["live", "imports", "images", "gigaam.sqlite3"] {
        let source = staging.join(name);
        if source.try_exists()? {
            std::fs::rename(source, root.join(name))?;
        }
    }
    let new_prefix = root.canonicalize()?.to_string_lossy().into_owned();
    let mut database = rusqlite::Connection::open_with_flags(
        root.join("gigaam.sqlite3"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
    )?;
    let transaction = database.transaction()?;
    let old_prefix = format!("{old_prefix}{}", std::path::MAIN_SEPARATOR);
    let new_prefix = format!("{new_prefix}{}", std::path::MAIN_SEPARATOR);
    for column in ["source_path", "audio_path"] {
        transaction.execute(
            &format!("UPDATE transcriptions SET {column}=?2 || substr({column},length(?1)+1) WHERE substr({column},1,length(?1))=?1"),
            rusqlite::params![old_prefix, new_prefix],
        )?;
    }
    transaction.commit()?;
    std::fs::remove_file(pending)?;
    Ok(())
}

struct LibraryBackupOperation<'a>(&'a LibraryBackupState);

impl<'a> LibraryBackupOperation<'a> {
    fn begin(state: &'a LibraryBackupState) -> Result<Self, String> {
        let mut status = state.lock().map_err(|_| "Backup status unavailable")?;
        if status.running {
            return Err("A library backup or restore is already running".into());
        }
        status.running = true;
        status.error = None;
        status.progress = LibraryProgress::default();
        Ok(Self(state))
    }
}

impl Drop for LibraryBackupOperation<'_> {
    fn drop(&mut self) {
        if let Ok(mut status) = self.0.lock() {
            status.running = false;
        }
    }
}

#[tauri::command]
fn library_backup_set_automatic(
    app: tauri::AppHandle,
    state: tauri::State<'_, LibraryBackupState>,
    enabled: bool,
) -> Result<(), String> {
    let root = app.path().app_data_dir().map_err(|error| error.to_string())?;
    let mut status = state
        .lock()
        .map_err(|_| "Backup status unavailable")?;
    let path = root.join("library-backup-automatic");
    std::fs::write(path, if enabled { "1" } else { "0" }).map_err(|error| error.to_string())?;
    status.automatic = enabled;
    Ok(())
}

fn start_library_backup_worker(root: std::path::PathBuf, state: LibraryBackupState) {
    std::thread::spawn(move || {
        let Ok(store) = Store::open_read_only(&root.join("gigaam.sqlite3")) else {
            return;
        };
        let mut observed = None;
        let mut saved = None;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(30));
            let pending = pending_library_manifest(&root).is_file();
            let automatic = state.lock().is_ok_and(|status| status.automatic);
            if !automatic && !pending {
                observed = None;
                saved = None;
                continue;
            }
            let Ok(version) = store.data_version() else {
                continue;
            };
            if (pending || library_backup_due(observed, saved, version))
                && google_drive::connected()
                && run_library_backup(&root, &state, pending).is_ok()
            {
                if !pending {
                    saved = Some(version);
                }
            }
            observed = Some(version);
        }
    });
}

/// Coalesce frequent edits: only save once the database version has settled.
fn library_backup_due(observed: Option<i64>, saved: Option<i64>, version: i64) -> bool {
    observed == Some(version) && saved != Some(version)
}

fn run_library_backup(
    root: &std::path::Path,
    state: &LibraryBackupState,
    resume_only: bool,
) -> Result<(), String> {
    let _operation = LibraryBackupOperation::begin(state)?;
    if resume_only && !pending_library_manifest(root).is_file() {
        return Ok(());
    }
    state
        .lock()
        .map_err(|_| "Backup status unavailable")?
        .progress
        .operation = "backup";
    let result = save_library_backup(root, |manifest, workspace, sources| {
        google_drive::upload_whole_library(manifest, workspace, sources, &mut |path, done, total| {
            library_progress(state, path, done, total)
        })
    })
    .and_then(|()| {
        let verified_at = now_ms();
        let directory = root.join("library-backup");
        let temporary = directory.join(format!("{}.timestamp", new_id()));
        let saved = std::fs::write(&temporary, verified_at.to_string())
            .and_then(|()| std::fs::rename(&temporary, directory.join("last-success-v2")));
        if let Err(error) = saved {
            let _ = std::fs::remove_file(temporary);
            return Err(format!(
                "Backup verified on Drive, but the timestamp could not be saved: {error}"
            ));
        }
        Ok(verified_at)
    });
    let mut status = state.lock().map_err(|_| "Backup status unavailable")?;
    match &result {
        Ok(verified_at) => status.last_success_ms = Some(*verified_at),
        Err(error) => status.error = Some(error.clone()),
    }
    result.map(|_| ())
}

fn pending_library_manifest(root: &std::path::Path) -> std::path::PathBuf {
    root.join("library-backup/pending-files-v2/manifest.json")
}

/// Snapshot the library once, then publish it. An interrupted attempt keeps the
/// same manifest and sources so the retry sends only what Drive still lacks.
fn save_library_backup(
    root: &std::path::Path,
    upload: impl FnOnce(&backup_files::Manifest, &std::path::Path, &[PathBuf]) -> Result<(), String>,
) -> Result<(), String> {
    let cache = root.join("library-backup");
    std::fs::create_dir_all(&cache).map_err(|error| error.to_string())?;
    let pending = pending_library_manifest(root);
    let workspace = pending.parent().unwrap();
    let mut previous = None;
    match std::fs::read(&pending) {
        Ok(bytes) => {
            let manifest: backup_files::Manifest =
                serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
            manifest.validate().map_err(|error| error.to_string())?;
            let sources = match std::fs::read(workspace.join("sources.json")) {
                Ok(bytes) => {
                    let mut paths: Vec<PathBuf> =
                        serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
                    if paths.len() != manifest.files.len() {
                        return Err("Invalid backup source list".into());
                    }
                    for (file, path) in manifest.files.iter().zip(&mut paths) {
                        if file.path == "gigaam.sqlite3" {
                            *path = workspace.join("gigaam.sqlite3");
                        }
                    }
                    paths
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => (0..manifest.files.len())
                    .map(|index| workspace.join("files").join(index.to_string()))
                    .collect(),
                Err(error) => return Err(error.to_string()),
            };
            if manifest
                .files
                .iter()
                .zip(&sources)
                .all(|(file, path)| file.matches(path).unwrap_or(false))
            {
                previous = Some((manifest, sources));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
        Err(error) => return Err(error.to_string()),
    }
    let (manifest, sources) = match previous {
        Some(plan) => plan,
        None => {
            let store = Store::open_read_only(&root.join("gigaam.sqlite3"))
                .map_err(|error| error.to_string())?;
            if store.has_active().map_err(|error| error.to_string())? {
                return Err(
                    "Library backup will be available when recording and recognition finish"
                        .into(),
                );
            }
            let staging = cache.join(format!("capture-{}", new_id()));
            std::fs::create_dir(&staging).map_err(|error| error.to_string())?;
            let result = (|| -> anyhow::Result<_> {
                let inventory = store.backup_inventory(root, &staging)?;
                let manifest = backup_files::Manifest::from_sources(&inventory)?;
                let mut sources: Vec<_> = inventory.into_iter().map(|(_, path)| path).collect();
                std::fs::write(staging.join("sources.json"), serde_json::to_vec(&sources)?)?;
                std::fs::write(staging.join("manifest.json"), serde_json::to_vec(&manifest)?)?;
                let obsolete = cache.join(format!("obsolete-{}", new_id()));
                if pending.is_file() {
                    std::fs::rename(workspace, &obsolete)?;
                }
                if let Err(error) = std::fs::rename(&staging, workspace) {
                    if obsolete.is_dir() {
                        std::fs::rename(&obsolete, workspace)?;
                    }
                    return Err(error.into());
                }
                if obsolete.is_dir() {
                    let _ = std::fs::remove_dir_all(obsolete);
                }
                for (file, path) in manifest.files.iter().zip(&mut sources) {
                    if file.path == "gigaam.sqlite3" {
                        *path = workspace.join("gigaam.sqlite3");
                    }
                }
                Ok((manifest, sources))
            })();
            if result.is_err() {
                let _ = std::fs::remove_dir_all(staging);
            }
            result.map_err(|error| error.to_string())?
        }
    };
    upload(&manifest, workspace, &sources)?;
    let completed = cache.join(format!("published-{}", new_id()));
    std::fs::rename(workspace, &completed).map_err(|error| error.to_string())?;
    let _ = std::fs::remove_dir_all(completed);
    Ok(())
}

#[cfg(test)]
#[test]
fn library_backup_coalesces_changes_and_retries_unsaved_versions() {
    assert!(!library_backup_due(None, None, 1));
    assert!(!library_backup_due(Some(1), None, 2));
    assert!(library_backup_due(Some(2), None, 2));
    assert!(library_backup_due(Some(2), Some(1), 2));
    assert!(!library_backup_due(Some(2), Some(2), 2));
}

#[cfg(test)]
#[test]
fn library_backup_operation_excludes_parallel_restore_and_releases_on_drop() {
    let state = LibraryBackupState::default();
    let operation = LibraryBackupOperation::begin(&state).unwrap();
    assert!(state.lock().unwrap().running);
    assert!(LibraryBackupOperation::begin(&state).is_err());
    drop(operation);
    assert!(!state.lock().unwrap().running);
    assert!(LibraryBackupOperation::begin(&state).is_ok());
}

#[cfg(test)]
#[test]
fn interrupted_backup_reuses_the_same_manifest_until_publication_succeeds() {
    let root = std::env::temp_dir().join(new_id());
    let pending = pending_library_manifest(&root);
    std::fs::create_dir_all(pending.parent().unwrap()).unwrap();
    let workspace = pending.parent().unwrap();
    let database = workspace.join("gigaam.sqlite3");
    std::fs::write(&database, b"snapshot").unwrap();
    let audio = root.join("original.ogg");
    std::fs::write(&audio, b"audio").unwrap();
    let manifest = backup_files::Manifest::from_sources(&[
        ("gigaam.sqlite3".into(), database.clone()),
        ("imports/recording.ogg".into(), audio.clone()),
    ])
    .unwrap();
    let snapshot = serde_json::to_vec(&manifest).unwrap();
    std::fs::write(&pending, &snapshot).unwrap();
    std::fs::write(
        workspace.join("sources.json"),
        serde_json::to_vec(&[&database, &audio]).unwrap(),
    )
    .unwrap();

    // No live database is present: both attempts must use the saved snapshot.
    assert_eq!(
        save_library_backup(&root, |_, _, _| Err("interrupted".into())),
        Err("interrupted".into())
    );
    assert_eq!(std::fs::read(&pending).unwrap(), snapshot);
    save_library_backup(&root, |manifest, workspace, sources| {
        assert_eq!(serde_json::to_vec(manifest).unwrap(), snapshot);
        assert_eq!(sources, &[database, audio.clone()]);
        assert!(!workspace.join("files").exists());
        Ok(())
    })
    .unwrap();
    assert!(!pending.exists());
    assert_eq!(std::fs::read(audio).unwrap(), b"audio");
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(test)]
#[test]
fn confirmed_library_restore_resumes_and_preserves_previous_library() {
    use std::fs;
    let root = std::env::temp_dir().join(new_id());
    let cache = root.join("library-backup");
    let staging = cache.join("restores/test");
    let previous = cache.join("previous-test");
    fs::create_dir_all(staging.join("imports")).unwrap();
    fs::create_dir_all(&previous).unwrap();
    fs::write(previous.join("gigaam.sqlite3-wal"), b"already moved").unwrap();
    fs::write(root.join("gigaam.sqlite3"), b"previous database").unwrap();
    let audio = staging.join("imports/test.wav");
    fs::write(&audio, b"restored audio").unwrap();
    let database = rusqlite::Connection::open(staging.join("gigaam.sqlite3")).unwrap();
    database
        .execute_batch("CREATE TABLE transcriptions (source_path TEXT, audio_path TEXT)")
        .unwrap();
    database
        .execute(
            "INSERT INTO transcriptions VALUES (?1, ?1)",
            [audio.canonicalize().unwrap().to_str().unwrap()],
        )
        .unwrap();
    drop(database);
    apply_pending_library_restore(&root).unwrap();
    assert_eq!(
        fs::read(root.join("gigaam.sqlite3")).unwrap(),
        b"previous database"
    );
    fs::write(cache.join("pending-restore"), "test").unwrap();
    apply_pending_library_restore(&root).unwrap();
    assert_eq!(
        fs::read(previous.join("gigaam.sqlite3")).unwrap(),
        b"previous database"
    );
    assert_eq!(
        fs::read(previous.join("gigaam.sqlite3-wal")).unwrap(),
        b"already moved"
    );
    let database = rusqlite::Connection::open(root.join("gigaam.sqlite3")).unwrap();
    let path: String = database
        .query_row("SELECT audio_path FROM transcriptions", [], |row| row.get(0))
        .unwrap();
    assert_eq!(fs::read(path).unwrap(), b"restored audio");
    assert!(!cache.join("pending-restore").exists());
    drop(database);
    fs::remove_dir_all(root).unwrap();
}

struct WorkerHandle(Sender<()>);

#[derive(Default)]
struct CompareTask(Mutex<Option<(String, Arc<AtomicBool>)>>);

struct CompareClaim<'a>(&'a CompareTask);
impl Drop for CompareClaim<'_> {
    fn drop(&mut self) {
        if let Ok(mut task) = self.0.0.lock() { *task = None; }
    }
}

#[tauri::command]
fn load_asr_comparison(id: String, state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<Option<serde_json::Value>, String> {
    lock_store(&state)?.load_asr_comparison(&id).map_err(|e| e.to_string())?
        .map(|report| serde_json::from_str(&report).map_err(|e| e.to_string())).transpose()
}

#[tauri::command]
fn cancel_asr_comparison(id: String, task: tauri::State<'_, CompareTask>) -> Result<(), String> {
    if let Some((running_id, cancel)) = task.0.lock().map_err(|_| "Comparison state unavailable")?.as_ref() {
        if *running_id == id { cancel.store(true, Ordering::Release); }
    }
    Ok(())
}

#[tauri::command]
async fn compare_asr_models(id: String, variants: Vec<String>, reference_text: Option<String>, app: tauri::AppHandle) -> Result<asr_compare::CompareReport, String> {
    if variants.len() < 2 || variants.len() > ModelVariant::ALL.len() { return Err("Select at least two different models".into()); }
    let mut models = Vec::with_capacity(variants.len());
    for variant in variants {
        let variant = ModelVariant::parse(&variant).map_err(|e| e.to_string())?;
        if models.contains(&variant) { return Err("Select different models".into()); }
        models.push(variant);
    }
    let reference = reference_text.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if reference.is_some_and(|text| text.chars().count() > 6000) { return Err("Reference exceeds 6000 characters".into()); }
    let reference = reference.map(str::to_owned);
    tauri::async_runtime::spawn_blocking(move || {
        let task = app.state::<CompareTask>();
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut running = task.0.lock().map_err(|_| "Comparison state unavailable")?;
            if running.is_some() { return Err("Comparison already running".into()); }
            *running = Some((id.clone(), cancel.clone()));
        }
        let _claim = CompareClaim(&task);
        let gate = app.state::<Arc<Mutex<()>>>();
        let _inference = gate.try_lock().map_err(|_| "Another ASR task is active")?;
        let live = app.state::<LiveState>();
        if live.finalizing.load(Ordering::Acquire) || live.capture.lock().map_err(|_| "Capture state unavailable")?.is_some() {
            return Err("Stop the active recording before comparing models".into());
        }
        let store = app.state::<Arc<Mutex<Store>>>();
        let item = {
            let store = lock_store(&store)?;
            if store.has_active().map_err(|e| e.to_string())? { return Err("Another ASR task is active".into()); }
            store.get(&id).map_err(|e| e.to_string())?.ok_or("Recording not found")?
        };
        if item.status != TranscriptionStatus::Completed { return Err("Comparison requires a completed recording".into()); }
        let path = if item.kind == TranscriptionKind::Live {
            mixed_session_audio_blocking(id.clone(), app.clone())?
        } else {
            item.source_path
        };
        let manager = app.state::<ModelManager>();
        let directory = manager.directory();
        unload_asr_resources(&app);
        let runtime = app.state::<WorkstationRuntime>();
        let device_cfg = runtime.device_config.lock().unwrap().clone();
        let data_dir = runtime.app_data_dir.clone();
        let report = asr_compare::compare_with_runtime(&asr_compare::CompareRequest {
            model_dir: &directory, audio_path: Path::new(&path), variants: &models,
            reference_text: reference.as_deref(),
        }, device_cfg, Some(&data_dir), &|| Ok(cancel.load(Ordering::Acquire))).map_err(|e| e.to_string())?;
        let json = serde_json::to_string(&report).map_err(|e| e.to_string())?;
        if cancel.load(Ordering::Acquire) { return Err("Comparison cancelled".into()); }
        lock_store(&store)?.save_asr_comparison(&id, &json).map_err(|e| e.to_string())?;
        Ok(report)
    }).await.map_err(|e| e.to_string())?
}

struct LiveState {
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

impl LiveState {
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
    fn reconfiguration_guard(&self) -> Result<std::sync::MutexGuard<'_, ()>, String> {
        let guard = self
            .lifecycle
            .try_lock()
            .map_err(|_| "live lifecycle transition in progress".to_string())?;
        if self.finalizing.load(Ordering::SeqCst) {
            return Err("recording is finalizing".into());
        }
        if self.capture.lock().unwrap().is_some() {
            return Err("Stop the active recording before changing ASR settings".into());
        }
        Ok(guard)
    }
}

pub(crate) fn debug_log_path(app: &tauri::AppHandle) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|dir| dir.join("gigaam-debug.log"))
}

fn lock_store<'a>(
    state: &'a tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<MutexGuard<'a, Store>, String> {
    state.lock().map_err(|_| "database lock is poisoned".into())
}

#[tauri::command]
fn enqueue_files(
    paths: Vec<String>,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
    models: tauri::State<'_, ModelManager>,
    runtime: tauri::State<'_, WorkstationRuntime>,
) -> Result<Vec<Transcription>, String> {
    let ext = runtime.external_stt.lock().unwrap().clone();
    let model_id = if ext.enabled {
        format!("external:{}", ext.model)
    } else {
        models.selected().id().to_string()
    };
    let mut queued = Vec::with_capacity(paths.len());
    for path in paths {
        let path = PathBuf::from(path);
        let metadata = std::fs::metadata(&path).map_err(|error| error.to_string())?;
        if !metadata.is_file() {
            return Err(format!("not a file: {}", path.display()));
        }
        let created_ms = now_ms();
        let transcription = Transcription {
            id: new_id(),
            kind: TranscriptionKind::File,
            source_filename: path
                .file_name()
                .and_then(|value| value.to_str())
                .ok_or_else(|| "source filename is not valid UTF-8".to_string())?
                .to_owned(),
            source_path: path.to_string_lossy().into_owned(),
            source_size_bytes: metadata.len(),
            source_modified_ms: metadata
                .modified()
                .ok()
                .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
                .map(|value| value.as_millis() as i64)
                .unwrap_or(created_ms),
            created_ms,
            started_ms: None,
            completed_ms: None,
            status: TranscriptionStatus::Queued,
            duration_seconds: None,
            model_version: model_id.clone(),
            error: None,
            audio_path: Some(path.to_string_lossy().into_owned()),
            completed_chunks: 0,
            total_chunks: None,
            queue_visible: true,
        };
        queued.push(transcription);
    }
    lock_store(&state)?
        .enqueue_batch(&queued)
        .map_err(|error| error.to_string())?;
    Ok(queued)
}

#[tauri::command]
async fn installed_diarization_model(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let path = app.path().app_data_dir().map_err(|_| "App data unavailable")?.join("diarization").join("wespeaker-resnet34.onnx");
    tauri::async_runtime::spawn_blocking(move || if diarization::verify_speaker_model(&path).is_ok() { Some(path.to_string_lossy().into_owned()) } else { None })
        .await.map_err(|_| "Model check failed".to_owned())
}

#[tauri::command]
async fn download_diarization_model(app: tauri::AppHandle) -> Result<String, String> {
    let directory = app.path().app_data_dir().map_err(|_| "App data unavailable")?.join("diarization");
    tauri::async_runtime::spawn_blocking(move || diarization::download_speaker_model(&directory).map(|path| path.to_string_lossy().into_owned()).map_err(|error| error.to_string()))
        .await.map_err(|_| "Model download failed".to_owned())?
}

#[tauri::command]
async fn diarize_recording(id: String, model_path: String, speaker_count: Option<usize>, state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<(), String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        diarization::verify_speaker_model(Path::new(&model_path)).map_err(|_| "Модель говорящих не прошла проверку; загрузите поддерживаемую модель".to_owned())?;
        let (record, segments) = {
            let db = store.lock().map_err(|_| "database unavailable")?;
            let record = db.get(&id).map_err(|_| "recording unavailable")?.ok_or("recording not found")?;
            if record.status != TranscriptionStatus::Completed { return Err("Дождитесь завершения распознавания".to_owned()); }
            let segments = db.segments(&id).map_err(|_| "transcript unavailable")?;
            (record, segments)
        };
        let path = record.audio_path.as_deref().unwrap_or(&record.source_path);
        let speakers = diarization::analyze_file_with_count(Path::new(path), Path::new(&model_path), &segments, speaker_count).map_err(|error| format!("Диаризация не выполнена: {error}"))?;
        let mut db = store.lock().map_err(|_| "database unavailable")?;
        if !db.set_speakers_if_unchanged(&segments, &speakers).map_err(|_| "could not save speaker labels")? {
            return Err("Транскрипт изменился во время обработки; повторите попытку".to_owned());
        }
        Ok(())
    }).await.map_err(|_| "diarization worker failed".to_owned())?
}

#[tauri::command]
fn set_phrase_recognition(enabled: bool, state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<(), String> {
    lock_store(&state)?.set_phrase_recognition(enabled).map_err(|error| error.to_string())
}

#[tauri::command]
fn get_phrase_recognition(state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<bool, String> {
    lock_store(&state)?.phrase_recognition().map_err(|error| error.to_string())
}

#[tauri::command]
fn start_transcription(
    id: String,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
    worker: tauri::State<'_, WorkerHandle>,
) -> Result<(), String> {
    lock_store(&state)?
        .request_start(&id)
        .map_err(|error| error.to_string())?;
    worker.0.send(()).map_err(|error| error.to_string())
}

struct NativeQueueProcessor {
    directory: PathBuf,
    runtime: WorkstationRuntime,
    store: Arc<Mutex<Store>>,
    loaded_config: Option<(ModelVariant, gpu_runtime::DeviceConfig)>,
    phrase_recognition: bool,
    app: tauri::AppHandle,
}

impl FileProcessor for NativeQueueProcessor {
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
        crate::runtime_telemetry::begin_run(&job.model_version);
        let result: Result<f64, String> = (|| {
        let settings = self.runtime.settings.lock().unwrap().clone();
        let device_config = self.runtime.device_config.lock().unwrap().clone();
        let telemetry_cuda_device = device_config.cuda_device_id;
        let cuda_dir = gpu_runtime::cuda_runtime_dir(&self.runtime.app_data_dir);

        if job.model_version.starts_with("external:") {
            // Drop any resident local GPU/CPU ASR model first.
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
            crate::runtime_telemetry::mark_running_unknown(&job.model_version);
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
                created_at_ms: now_ms(),
            };
            crate::runtime_telemetry::record_last_run(&telemetry, telemetry_cuda_device);
            *self.runtime.last_run.lock().unwrap() = Some((
                telemetry.backend.clone(),
                telemetry.provider.clone(),
                telemetry.device_name.clone(),
                telemetry.fallback_reason.clone(),
            ));
            if let Ok(json) = serde_json::to_string(&telemetry) {
                if let Ok(guard) = self.store.lock() {
                    let _ = guard.save_telemetry(&job.id, &json);
                }
            }
            maybe_auto_copy_and_notify(&self.app, &self.store, &job.id, &settings);
            return Ok(res.duration_seconds);
        }

        let variant = ModelVariant::parse(&job.model_version).map_err(|error| error.to_string())?;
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
            crate::runtime_telemetry::mark_running_unknown(variant.id());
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
                created_at_ms: now_ms(),
            };
            crate::runtime_telemetry::record_last_run(&telemetry, telemetry_cuda_device);
            *self.runtime.last_run.lock().unwrap() = Some((
                telemetry.backend.clone(),
                telemetry.provider.clone(),
                telemetry.device_name.clone(),
                telemetry.fallback_reason.clone(),
            ));
            if let Ok(json) = serde_json::to_string(&telemetry) {
                if let Ok(guard) = self.store.lock() {
                    let _ = guard.save_telemetry(&job.id, &json);
                }
            }
            maybe_auto_copy_and_notify(&self.app, &self.store, &job.id, &settings);
            return Ok(dur_hint);
        }

        // Native ORT CTC path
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
            .map_err(|error| format!("{}: {error}", variant.id()))?;
            *proc_slot = Some(loaded);
            self.loaded_config = Some((variant, device_config));
        }
        let mut processor = proc_slot.take().expect("queue model loaded above");
        drop(proc_slot);
        processor.set_phrase_recognition(self.phrase_recognition);
        processor.set_punctuation_mode(settings.punctuation);
        crate::runtime_telemetry::mark_running(
            variant.id(), "native-ort", processor.provider(), processor.device_name(),
            processor.fallback_reason(), telemetry_cuda_device,
        );
        let process_result = processor.process(job, set_total, emit, is_cancelled);
        if let Some(tel) = processor.take_last_telemetry() {
            crate::runtime_telemetry::record_last_run(&tel, telemetry_cuda_device);
            *self.runtime.last_run.lock().unwrap() = Some((
                tel.backend.clone(),
                tel.provider.clone(),
                tel.device_name.clone(),
                tel.fallback_reason.clone(),
            ));
            if let Ok(json) = serde_json::to_string(&tel) {
                if let Ok(guard) = self.store.lock() {
                    let _ = guard.save_telemetry(&job.id, &json);
                }
            }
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
        maybe_auto_copy_and_notify(&self.app, &self.store, &job.id, &settings);
        Ok(duration)
        })();
        match &result {
            _ if is_cancelled().unwrap_or(false) => crate::runtime_telemetry::clear_activity(),
            Err(error) => crate::runtime_telemetry::mark_unavailable(error),
            Ok(_) => crate::runtime_telemetry::finish_run(),
        }
        result
    }
}

fn maybe_auto_copy_and_notify(
    app: &tauri::AppHandle,
    store: &Arc<Mutex<Store>>,
    id: &str,
    settings: &profiles::WorkstationSettings,
) {
    let mut copied_kind: Option<&'static str> = None;
    let mut copied_preview: Option<String> = None;
    if settings.auto_copy == profiles::AutoCopyMode::Transcript {
        if let Ok(guard) = store.lock() {
            if let Ok(segs) = guard.segments(id) {
                let joined = domain::suppress_microphone_echo(segs)
                    .into_iter()
                    .map(|s| s.text)
                    .collect::<Vec<_>>()
                    .join(" ");
                let trimmed = joined.trim();
                if !trimmed.is_empty() && copy_text_to_windows_clipboard(trimmed).is_ok() {
                    copied_kind = Some("transcript");
                    copied_preview = Some(trimmed.chars().take(120).collect());
                }
            }
        }
    }
    let _ = app.emit(
        "transcription-finished",
        serde_json::json!({
            "id": id,
            "copied_kind": copied_kind,
            "copied_preview": copied_preview,
        }),
    );
}

fn start_worker(
    store: Arc<Mutex<Store>>,
    model_dir: PathBuf,
    inference: Arc<Mutex<()>>,
    runtime: WorkstationRuntime,
    app: tauri::AppHandle,
) -> WorkerHandle {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut processor = NativeQueueProcessor {
            directory: model_dir,
            runtime: runtime.clone(),
            store: store.clone(),
            loaded_config: None,
            phrase_recognition: true,
            app,
        };
        while receiver.recv().is_ok() {
            loop {
                let outcome = {
                    let _gate = inference.lock().unwrap_or_else(|e| e.into_inner());
                    catch_unwind(AssertUnwindSafe(|| process_next(&store, &mut processor, now_ms())))
                };
                match outcome {
                    Ok(Ok(true)) => {},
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
                            if let Err(error) = guard.recover_interrupted(now_ms()) {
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
    WorkerHandle(sender)
}

#[tauri::command]
fn allow_audio_asset(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
    path: String,
) -> Result<(), String> {
    // Only authorise paths the backend already manages: files under the app data
    // directory (live/mixed/recordings) or the exact source/audio path of a known
    // transcription. This blocks arbitrary filesystem reads via the asset protocol.
    let candidate = std::path::PathBuf::from(&path);
    let under_app_data = app
        .try_state::<WorkstationRuntime>()
        .and_then(|runtime| std::fs::canonicalize(&runtime.app_data_dir).ok())
        .and_then(|root| {
            std::fs::canonicalize(&candidate)
                .ok()
                .map(|resolved| resolved.starts_with(&root))
        })
        .unwrap_or(false);
    let allowed = under_app_data
        || lock_store(&state)?
            .is_known_media_path(&path)
            .map_err(|error| error.to_string())?;
    if !allowed {
        return Err("refused to allow a path that is not a managed recording".to_string());
    }
    app.asset_protocol_scope()
        .allow_file(path.as_str())
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn list_queue(state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<Vec<Transcription>, String> {
    lock_store(&state)?
        .list_queue()
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn load_organization(state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<serde_json::Value, String> {
    lock_store(&state)?.load_organization().map_err(|error| error.to_string())
}

#[tauri::command]
fn save_organization(nodes: serde_json::Value, previous: serde_json::Value, state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<(), String> {
    let mut store = lock_store(&state)?;
    store.save_organization_if_unchanged(previous, nodes)
}

#[tauri::command]
fn list_history(state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<Vec<Transcription>, String> {
    lock_store(&state)?
        .list_history()
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn search_history(
    query: String,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<Vec<Transcription>, String> {
    lock_store(&state)?
        .search(&query)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn get_segments(
    id: String,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<Vec<TranscriptSegment>, String> {
    let segments = lock_store(&state)?
        .segments(&id)
        .map_err(|error| error.to_string())?;
    Ok(suppress_microphone_echo(segments))
}

#[tauri::command]
async fn cancel_transcription(
    id: String,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
    live: tauri::State<'_, LiveState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    lock_store(&state)?
        .request_cancel(&id, now_ms())
        .map_err(|error| error.to_string())?;
    if let Some((session, cancel)) = live.finalization_cancel.lock().unwrap().as_ref() {
        if session == &id {
            cancel.store(true, Ordering::Release);
        }
    }
    let active_capture = live.capture.lock().unwrap().as_ref().cloned();
    let active_live = active_capture.is_some_and(|capture| capture.lock().unwrap().id == id);
    if active_live {
        if !live.finalizing.load(Ordering::SeqCst) {
            let _ = stop_live(app).await?;
        }
    }
    Ok(())
}

#[tauri::command]
fn retry_transcription(
    id: String,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
    worker: tauri::State<'_, WorkerHandle>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    // A live session re-transcribes from its MIXED archive audio (both
    // tracks); reset_for_retry then turns the row into a regular file job.
    let live = lock_store(&state)?
        .get(&id)
        .map_err(|error| error.to_string())?
        .is_some_and(|record| record.kind == TranscriptionKind::Live);
    if live {
        let mixed = mixed_session_audio_blocking(id.clone(), app)?;
        lock_store(&state)?
            .set_audio_path(&id, Some(&mixed))
            .map_err(|error| error.to_string())?;
    }
    lock_store(&state)?
        .reset_for_retry(&id)
        .map_err(|error| error.to_string())?;
    worker.0.send(()).map_err(|error| error.to_string())
}

#[tauri::command]
fn remove_queue_item(id: String, state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<(), String> {
    lock_store(&state)?
        .remove_from_queue(&id, now_ms())
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn delete_history(
    id: String,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") {
        return Err("invalid transcription ID".into());
    }
    let mut store = lock_store(&state)?;
    let record = store
        .get(&id)
        .map_err(|error| error.to_string())?
        .ok_or("transcription not found")?;
    if matches!(
        record.status,
        TranscriptionStatus::Queued
            | TranscriptionStatus::Preparing
            | TranscriptionStatus::Transcribing
    ) {
        return Err("active transcription cannot be deleted".into());
    }
    // Never unlink audio before the conditional DB delete succeeds.
    store.delete_history(&id).map_err(|error| error.to_string())?;
    drop(store);
    if let Ok(data_dir) = app.path().app_data_dir() {
        let directory = data_dir.join("live").join(&id);
        if directory.exists() {
            if let Err(error) = std::fs::remove_dir_all(directory) {
                if let Some(path) = debug_log_path(&app) {
                    debug_log(&path, &format!("archive cleanup after deleting {id}: {error}"));
                }
            }
        }
    }
    Ok(())
}

#[tauri::command]
fn export_transcription(
    id: String,
    format: String,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<String, String> {
    let segments = lock_store(&state)?
        .segments(&id)
        .map_err(|error| error.to_string())?;
    let segments = suppress_microphone_echo(segments);
    let format = match format.as_str() {
        "txt" => ExportFormat::Txt,
        "md" | "markdown" => ExportFormat::Markdown,
        "srt" => ExportFormat::Srt,
        "vtt" => ExportFormat::Vtt,
        "json" => ExportFormat::Json,
        _ => return Err("unsupported export format".into()),
    };
    export::export(&segments, format).map_err(|error| error.to_string())
}

#[tauri::command]
fn save_export(
    id: String,
    format: String,
    path: String,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<(), String> {
    let contents = export_transcription(id, format, state)?;
    std::fs::write(path, contents).map_err(|error| error.to_string())
}

#[tauri::command]
async fn session_audio_files(
    id: String,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
    app: tauri::AppHandle,
) -> Result<Vec<String>, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || session_audio_files_blocking(id, store, app))
        .await
        .map_err(|error| error.to_string())?
}

fn session_audio_files_blocking(
    id: String,
    store: Arc<Mutex<Store>>,
    app: tauri::AppHandle,
) -> Result<Vec<String>, String> {
    if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") {
        return Err("invalid transcription ID".into());
    }
    let record = store
        .lock()
        .map_err(|_| "database lock is poisoned".to_string())?
        .get(&id)
        .map_err(|error| error.to_string())?
        .ok_or("transcription not found")?;
    let mut files = Vec::new();
    if let Ok(directory) = session_archive_dir(&id, &app) {
        // The shared source reader lazily recovers raw .f32 tracks. That must
        // never race an active capture or finalization for this session.
        if ensure_archive_inactive(&id, &app).is_ok() {
            if let Ok(tracks) = audio_export::archived_track_sources(&directory) {
                files = tracks
                    .into_iter()
                    .map(|(path, _)| path.to_string_lossy().into_owned())
                    .collect();
            }
        }
        if files.is_empty() {
            // Active session or no archived audio yet: list what exists, but
            // never expose a mixed render as a source track.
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
        }
    }
    if files.is_empty() {
        if let Some(audio) = record.audio_path.clone().filter(|path| !path.is_empty()) {
            files.push(audio);
        }
    }
    if files.is_empty() && !record.source_path.is_empty() && Path::new(&record.source_path).exists()
    {
        files.push(record.source_path);
    }
    Ok(files)
}

#[tauri::command]
fn clear_transcript(id: String, state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<(), String> {
    lock_store(&state)?.clear_transcript(&id).map_err(|error| error.to_string())
}

#[tauri::command]
fn update_segment_group(transcription_id: String, segments: Vec<(usize, String)>, text: String, state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<(), String> {
    if text.trim().is_empty() { return Err("Текст не может быть пустым".into()); }
    if !lock_store(&state)?.update_segment_group(&transcription_id, &segments, text.trim()).map_err(|error| error.to_string())? { return Err("Текст изменился, повторите редактирование".into()); }
    Ok(())
}

#[tauri::command]
fn rename_speaker(transcription_id: String, track: domain::SourceTrack, old: Option<String>, name: String, state: tauri::State<'_, Arc<Mutex<Store>>>) -> Result<(), String> {
    let name = name.trim();
    if name.chars().count() > 100 { return Err("Некорректное имя говорящего".into()); }
    lock_store(&state)?.rename_speaker(&transcription_id, track, old.as_deref(), (!name.is_empty()).then_some(name)).map_err(|error| error.to_string())
}

#[tauri::command]
fn update_segment_text(
    transcription_id: String,
    index: usize,
    text: String,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<(), String> {
    let text = text.trim();
    if text.is_empty() || text.len() > 4000 {
        return Err("segment text is empty or too long".into());
    }
    lock_store(&state)?
        .update_segment_text(&transcription_id, index, text)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn rename_transcription(
    id: String,
    name: String,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 240 || name.contains(['\r', '\n']) {
        return Err("name is empty or too long".into());
    }
    lock_store(&state)?
        .rename(&id, name)
        .map_err(|error| error.to_string())
}

fn ensure_archive_inactive(id: &str, app: &tauri::AppHandle) -> Result<(), String> {
    let live = app.state::<LiveState>();
    if live.finalizing.load(Ordering::Acquire) {
        return Err("recording is finalizing".into());
    }
    let capture = live.capture.lock().map_err(|_| "live capture lock is poisoned")?;
    if let Some(capture) = capture.as_ref() {
        let capture = capture.lock().map_err(|_| "live capture lock is poisoned")?;
        if capture.id == id { return Err("recording is still active".into()); }
    }
    Ok(())
}

fn session_archive_dir(id: &str, app: &tauri::AppHandle) -> Result<PathBuf, String> {
    if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") {
        return Err("invalid transcription ID".into());
    }
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("live")
        .join(id))
}

#[tauri::command]
async fn mixed_session_audio(id: String, app: tauri::AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || mixed_session_audio_blocking(id, app))
        .await
        .map_err(|error| error.to_string())?
}

fn mixed_session_audio_blocking(id: String, app: tauri::AppHandle) -> Result<String, String> {
    ensure_archive_inactive(&id, &app)?;
    let directory = session_archive_dir(&id, &app)?;
    let tracks = audio_export::archived_track_sources(&directory).map_err(|error| error.to_string())?;
    if tracks.len() == 1 {
        return Ok(tracks[0].0.to_string_lossy().into_owned());
    }
    let extension = tracks
        .first()
        .and_then(|(path, _)| path.extension())
        .and_then(|extension| extension.to_str())
        .unwrap_or("wav")
        .to_ascii_lowercase();
    // Timestamped names keep repeated sessions in one folder from colliding.
    // The earliest archived track supplies the stamp; the current time is only
    // a fallback, so this path never needs the library lock.
    let stem = live::mixed_archive_stem(tracks.iter().map(|(path, _)| path.as_path()), now_ms());
    let output = directory.join(format!("{stem}.{extension}"));
    let log_path = debug_log_path(&app);
    let log = |message: &str| {
        if let Some(path) = log_path.as_ref() {
            debug_log(path, message);
        }
    };
    let newest_input = tracks
        .iter()
        .filter_map(|(path, _)| std::fs::metadata(path).ok()?.modified().ok())
        .max();
    let output_fresh = std::fs::metadata(&output)
        .ok()
        .and_then(|meta| meta.modified().ok());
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
        let result = pipeline::mix_mono_48k_to_raw(&tracks, &raw)
            .and_then(|_| live::encode_raw_48k(&raw, &output, format));
        let _ = std::fs::remove_file(&raw);
        if let Err(error) = result {
            log(&format!("mixed_session_audio failed for {id}: {error}"));
            return Err(error.to_string());
        }
        log(&format!("mixed_session_audio ok for {id}"));
    }
    Ok(output.to_string_lossy().into_owned())
}

#[derive(serde::Serialize)]
struct AudioExportInfo {
    path: String,
    format: String,
    bytes: u64,
}

/// Native audio export for the transcript player.
///
/// The archives under `live/<id>` stay read-only: the session is mixed into a
/// scratch file in the app cache, encoded once into the requested container
/// and atomically renamed onto the user's destination.
#[tauri::command]
async fn export_session_audio(
    id: String,
    format: String,
    path: String,
    app: tauri::AppHandle,
) -> Result<AudioExportInfo, String> {
    tauri::async_runtime::spawn_blocking(move || export_session_audio_blocking(id, format, path, app))
        .await
        .map_err(|error| error.to_string())?
}

fn export_session_audio_blocking(
    id: String,
    format: String,
    path: String,
    app: tauri::AppHandle,
) -> Result<AudioExportInfo, String> {
    ensure_archive_inactive(&id, &app)?;
    let directory = session_archive_dir(&id, &app)?;
    let format = audio_export::AudioExportFormat::parse(&format)
        .ok_or("unsupported audio export format (wav, mp3, ogg/opus, flac)")?;
    let destination = PathBuf::from(path.trim());
    if !destination.is_absolute() {
        return Err("export destination must be an absolute path".into());
    }
    let record = lock_store(&app.state::<Arc<Mutex<Store>>>())?
        .get(&id)
        .map_err(|error| error.to_string())?
        .ok_or("transcription not found")?;

    let tracks = match audio_export::archived_track_sources(&directory) {
        Ok(tracks) => tracks,
        Err(archive_error) => {
            // File transcriptions have no per-track archive; fall back to the
            // stored audio path and only report the archive error when neither
            // source exists.
            let audio = record
                .audio_path
                .clone()
                .filter(|path| !path.is_empty())
                .map(PathBuf::from)
                .filter(|path| path.is_file())
                .or_else(|| {
                    let source = Path::new(&record.source_path);
                    source.is_file().then(|| source.to_path_buf())
                });
            match audio {
                Some(path) => vec![(path, 0.0)],
                None => return Err(archive_error.to_string()),
            }
        }
    };

    let scratch = app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string())?
        .join("audio-export");
    let protected = directory.is_dir().then_some(directory.as_path());
    let written = audio_export::export_tracks(audio_export::AudioExport {
        tracks: &tracks,
        destination: &destination,
        format,
        scratch_dir: &scratch,
        protected_dir: protected,
    })
    .map_err(|error| error.to_string())?;
    let bytes = std::fs::metadata(&written)
        .map_err(|error| error.to_string())?
        .len();
    Ok(AudioExportInfo {
        path: written.to_string_lossy().into_owned(),
        format: format.extension().to_owned(),
        bytes,
    })
}

#[tauri::command]
fn model_status(models: tauri::State<'_, ModelManager>) -> ModelStatus {
    models.status()
}

#[tauri::command]
fn model_directory(models:tauri::State<'_,ModelManager>)->String{models.directory().to_string_lossy().into_owned()}

#[tauri::command]
fn load_summary_settings(state:tauri::State<'_,Arc<Mutex<Store>>>)->Result<Option<serde_json::Value>,String>{
    let store = lock_store(&state)?;
    let settings = summary_profiles::load_settings(&store)?;
    Ok(Some(settings.to_client_json()))
}

#[tauri::command]
fn save_summary_settings(settings:serde_json::Value,state:tauri::State<'_,Arc<Mutex<Store>>>)->Result<summary_profiles::SummarySettings,String>{
    let store = lock_store(&state)?;
    summary_profiles::save_settings(&store, settings)
}

#[derive(serde::Serialize)]
struct AsrModelCatalog {
    selected: &'static str,
    variants: Vec<VariantInfo>,
}

#[tauri::command]
async fn list_asr_models(app: tauri::AppHandle) -> Result<AsrModelCatalog, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let models = app.state::<ModelManager>();
        AsrModelCatalog { selected: models.selected().id(), variants: models.variants() }
    }).await.map_err(|error| error.to_string())
}

#[tauri::command]
async fn select_asr_model(variant: String, app: tauri::AppHandle) -> Result<(), String> {
    let variant = ModelVariant::parse(&variant).map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let live = app.state::<LiveState>();
        let _guard = live.reconfiguration_guard()?;
        app.state::<ModelManager>()
            .select(variant)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
fn download_model(
    variant: Option<String>,
    models: tauri::State<'_, ModelManager>,
    worker: tauri::State<'_, WorkerHandle>,
) -> Result<(), String> {
    let variant = variant.as_deref().map(ModelVariant::parse).transpose()
        .map_err(|error| error.to_string())?.unwrap_or_else(|| models.selected());
    let sender = worker.0.clone();
    let (completion_tx, completion_rx) = mpsc::channel();
    models
        .start_variant(variant, Some(completion_tx))
        .map_err(|error| error.to_string())?;
    std::thread::spawn(move || {
        if matches!(completion_rx.recv(), Ok(true)) {
            let _ = sender.send(());
        }
    });
    Ok(())
}

#[tauri::command]
fn cancel_model_download(models: tauri::State<'_, ModelManager>) {
    models.cancel();
}

#[tauri::command]
fn start_live(
    source: LiveSource,
    application: Option<capture_target::CaptureIdentity>,
    microphone: String,
    archive_format: Option<ArchiveFormat>,
    live_name: Option<String>,
    mic_gain: f32,
    state: tauri::State<'_, Arc<Mutex<Store>>>,
    live: tauri::State<'_, LiveState>,
    app: tauri::AppHandle,
    models: tauri::State<'_, ModelManager>,
) -> Result<LiveStatus, String> {
    let gate = app.state::<Arc<Mutex<()>>>();
    let _inference = gate.try_lock().map_err(|_| "Another ASR task is active")?;
    let _lifecycle = live
        .lifecycle
        .try_lock()
        .map_err(|_| "live lifecycle transition in progress")?;
    if live.finalizing.load(Ordering::SeqCst) {
        return Err("previous recording is finalizing".into());
    }
    if live.capture.lock().unwrap().is_some() {
        return Err("recording already active".into());
    }
    *live.error.lock().unwrap() = None;
    live.model_ready.store(false, Ordering::Relaxed);
    let log_path = debug_log_path(&app);
    if let Some(path) = log_path.as_ref() {
        if std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0) > 512 * 1024 {
            let _ = std::fs::remove_file(path);
        }
        debug_log(path, "start_live begin");
    }
    if lock_store(&state)?
        .has_active()
        .map_err(|error| error.to_string())?
    {
        return Err("another transcription is active".into());
    }
    let mut variant = models.selected();
    if variant.is_sidecar_rnnt() {
        if model_manager::variant_ready(&models.directory(), ModelVariant::V3E2eCtcInt8) {
            variant = ModelVariant::V3E2eCtcInt8;
        } else {
            return Err("Live-транскрибация требует локальной CTC-модели (установите v3_e2e_ctc.int8)".into());
        }
    } else if !models.status().installed {
        return Err(format!("Model {} is not installed", variant.id()));
    }
    let selected_application = if source.needs_application() {
        let target = application.ok_or("Select a running application before recording")?;
        capture_target::verify(&target).map_err(|error| error.to_string())?;
        Some(target)
    } else { None };

    // Every acceptance check above has passed, so this start will not be
    // rejected: only now is it safe to drop the shared ASR resources.
    unload_asr_resources(&app);

    let started_ms = now_ms();
    let id = new_live_id(started_ms);
    let directory = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("live")
        .join(&id);
    let runtime = app.state::<WorkstationRuntime>().inner().clone();
    let keep_audio = runtime.settings.lock().unwrap().keep_audio;
    let mut capture_state = LiveCapture::new(
        id.clone(),
        started_ms,
        source,
        (!microphone.is_empty()).then_some(microphone),
        keep_audio,
        archive_format.unwrap_or_default(),
        mic_gain,
        directory,
        debug_log_path(&app),
    );
    capture_state.target_application = selected_application;
    capture_state
        .initialize_paths()
        .map_err(|error| error.to_string())?;
    let capture = Arc::new(Mutex::new(capture_state));
    let source_filename = live_name
        .filter(|name| {
            !name.trim().is_empty() && name.chars().count() <= 240 && !name.contains(['\r', '\n'])
        })
        .unwrap_or_else(|| format!("Live session {}", live_timestamp(started_ms)));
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
    lock_store(&state)?
        .insert_live_session(&transcription)
        .map_err(|error| error.to_string())?;
    let handle = match live::platform::start(capture.clone()) {
        Ok(handle) => handle,
        Err(error) => {
            let mut store = lock_store(&state)?;
            let _ = store.fail_if_not_cancelled(&transcription.id, &error.to_string(), now_ms());
            return Err(error.to_string());
        }
    };
    let status = capture.lock().unwrap().status();
    *live.capture.lock().unwrap() = Some(capture.clone());
    *live.handle.lock().unwrap() = Some(handle);
    if let Some(path) = log_path.as_ref() {
        debug_log(path, "capture threads spawned");
    }
    let store = state.inner().clone();
    let model_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("models");
    let (stop_tx, stop_rx) = mpsc::channel();
    let live_id = transcription.id.clone();
    let live_error = live.error.clone();
    let live_ready = live.model_ready.clone();
    let live_gen = live.generation.clone();
    let my_gen = live.generation.fetch_add(1, Ordering::Relaxed) + 1;
    let runtime_for_live = app.state::<WorkstationRuntime>().inner().clone();
    let inference_thread = std::thread::spawn(move || {
        struct TelemetryRun<'a> {
            error: &'a Mutex<Option<String>>,
            store: &'a Mutex<Store>,
            id: &'a str,
        }
        impl Drop for TelemetryRun<'_> {
            fn drop(&mut self) {
                if self.store.lock().ok().and_then(|store| store.is_cancelled(self.id).ok()).unwrap_or(false) {
                    crate::runtime_telemetry::clear_activity();
                } else if let Some(error) = self.error.lock().ok().and_then(|error| error.clone()) {
                    crate::runtime_telemetry::mark_unavailable(&error);
                } else {
                    crate::runtime_telemetry::finish_run();
                }
            }
        }
        crate::runtime_telemetry::begin_run(variant.id());
        let _telemetry_run = TelemetryRun { error: &live_error, store: &store, id: &live_id };
        let log = |message: &str| {
            if let Some(path) = log_path.as_ref() {
                debug_log(path, message);
            }
        };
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
        let telemetry_cuda_device = device_cfg.cuda_device_id;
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
                *live_error.lock().unwrap() = Some(format!("Ошибка загрузки ASR-модели: {err}"));
                log(&format!("model load FAILED: {err:#}"));
                return;
            }
        };
        processor.set_punctuation_mode(settings_snap.punctuation);
        crate::runtime_telemetry::mark_running(
            variant.id(), "native-ort", processor.provider(), processor.device_name(),
            processor.fallback_reason(), telemetry_cuda_device,
        );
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
        let mut last_stats = std::time::Instant::now();
        loop {
            if live_gen.load(Ordering::Relaxed) != my_gen {
                log("stale generation, exit");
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
            if last_stats.elapsed() > std::time::Duration::from_secs(10) {
                last_stats = std::time::Instant::now();
                let capture = capture.lock().unwrap();
                let avg = |total: u64, n: u64| {
                    if n == 0 { 0 } else { total / 1000 / n }
                };
                log(&format!(
                    "stats mic_fed={} sys_fed={} mic_raw={} sys_raw={} mic_fmt={} sys_fmt={} mic_pkt={} sys_pkt={} mic_it={} sys_it={} mic_ph={}/{}/{}ms+{}to sys_ph={}/{}/{}ms+{}to mic_gap_ms={} sys_gap_ms={} mic_err={} sys_err={} resyncs={}",
                    capture.microphone_base_sample + capture.microphone.len(),
                    capture.system_base_sample + capture.system.len(),
                    capture.mic_raw,
                    capture.sys_raw,
                    capture.mic_format,
                    capture.sys_format,
                    capture.mic_packets,
                    capture.sys_packets,
                    capture.mic_iters,
                    capture.sys_iters,
                    avg(capture.mic_read_us, capture.mic_iters),
                    avg(capture.mic_work_us, capture.mic_iters),
                    avg(capture.mic_lock_us, capture.mic_iters),
                    capture.mic_wait_to,
                    avg(capture.sys_read_us, capture.sys_iters),
                    avg(capture.sys_work_us, capture.sys_iters),
                    avg(capture.sys_lock_us, capture.sys_iters),
                    capture.sys_wait_to,
                    capture.mic_gap_ms,
                    capture.sys_gap_ms,
                    capture.mic_error_packets,
                    capture.sys_error_packets,
                    capture.gap_resyncs
                ));
            }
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
                if let Err(error) = mic_scanner.finish().and_then(|()| system_scanner.finish()) {
                    *live_error.lock().unwrap() = Some(error.to_string());
                    return;
                }
            } else if fed == previous_fed {
                std::thread::sleep(std::time::Duration::from_millis(250));
                continue;
            }
            previous_fed = fed;
            let tick_started = std::time::Instant::now();
            let mut emitted_counts = (0_usize, 0_usize);
            for (scanner, track, emitted, quiet) in [
                (
                    &mut mic_scanner,
                    domain::SourceTrack::Microphone,
                    &mut mic_emitted,
                    &mut mic_quiet,
                ),
                (
                    &mut system_scanner,
                    domain::SourceTrack::System,
                    &mut system_emitted,
                    &mut system_quiet,
                ),
            ] {
                if (track == domain::SourceTrack::Microphone && mic_empty)
                    || (track == domain::SourceTrack::System && sys_empty)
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
                        let count = segments.len();
                        for segment in segments {
                            if let Err(error) = storage.append_segment(&segment) {
                                *live_error.lock().unwrap() = Some(error.to_string());
                                return;
                            }
                        }
                        if track == domain::SourceTrack::Microphone {
                            emitted_counts.0 = count;
                        } else {
                            emitted_counts.1 = count;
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
            let tick_ms = tick_started.elapsed().as_millis();
            if stopping {
                log(&format!("final flush took {tick_ms}ms"));
            } else if tick_ms > 1500 {
                log(&format!(
                    "slow tick: {tick_ms}ms (mic+{} sys+{} segments)",
                    emitted_counts.0, emitted_counts.1
                ));
            }
            if stopping {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1000));
        }
        log("inference loop exit");
    });
    *live.inference_stop.lock().unwrap() = Some(stop_tx);
    *live.inference_thread.lock().unwrap() = Some(inference_thread);
    Ok(status)
}

#[tauri::command]
fn supports_application_capture() -> bool { cfg!(windows) }

#[tauri::command]
async fn list_capture_apps() -> Result<Vec<capture_target::CaptureApp>, String> {
    tauri::async_runtime::spawn_blocking(|| capture_target::applications().map_err(|e| e.to_string()))
        .await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn list_microphones() -> Result<Vec<String>, String> {
    live::platform::microphones().map_err(|error| error.to_string())
}

#[tauri::command]
fn set_mic_gain(mic_gain: f32, live: tauri::State<'_, LiveState>) -> Result<(), String> {
    let gain = clamp_gain(mic_gain);
    if let Some(capture) = live.capture.lock().unwrap().as_ref() {
        capture
            .lock()
            .map_err(|_| "capture lock is poisoned")?
            .mic_gain = gain;
    }
    Ok(())
}

#[tauri::command]
fn pause_live(live: tauri::State<'_, LiveState>) -> Result<(), String> {
    let _lifecycle = live
        .lifecycle
        .try_lock()
        .map_err(|_| "live lifecycle transition in progress")?;
    if live.finalizing.load(Ordering::SeqCst) {
        return Err("recording is finalizing".into());
    }
    if live.capture.lock().unwrap().is_none() {
        return Err("no active recording".into());
    }
    if let Some(handle) = live.handle.lock().unwrap().take() {
        handle.stop();
        live.paused.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
fn resume_live(live: tauri::State<'_, LiveState>) -> Result<(), String> {
    let _lifecycle = live
        .lifecycle
        .try_lock()
        .map_err(|_| "live lifecycle transition in progress")?;
    if live.finalizing.load(Ordering::SeqCst) {
        return Err("recording is finalizing".into());
    }
    if live.handle.lock().unwrap().is_some() {
        return Ok(());
    }
    let capture = live
        .capture
        .lock()
        .unwrap()
        .as_ref()
        .cloned()
        .ok_or("no active recording")?;
    let handle = live::platform::start(capture).map_err(|error| error.to_string())?;
    *live.handle.lock().unwrap() = Some(handle);
    live.paused.store(false, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
fn live_status(live: tauri::State<'_, LiveState>) -> Option<LiveStatus> {
    let capture = live.capture.lock().unwrap().as_ref().cloned()?;
    let mut status = capture.lock().unwrap().status();
    if let Some(error) = live.error.lock().unwrap().clone() {
        status.error = Some(error);
    }
    status.model_ready = live.model_ready.load(Ordering::Relaxed);
    status.paused = live.paused.load(Ordering::Relaxed);
    Some(status)
}

#[tauri::command]
fn live_finalizing(live: tauri::State<'_, LiveState>) -> bool {
    live.finalizing.load(Ordering::SeqCst)
}

#[tauri::command]
async fn stop_live(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    let stop_requested = std::time::Instant::now();
    // Native joins and archive encoding must never execute on the webview
    // command thread. The session remains guarded until durable completion.
    let (acknowledge, acknowledgement) = tokio::sync::oneshot::channel();
    tauri::async_runtime::spawn_blocking(move || {
        let mut acknowledge = Some(acknowledge);
        let result = (|| -> Result<Vec<String>, String> {
            let live = app.state::<LiveState>();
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
            if app
                .state::<Arc<Mutex<Store>>>()
                .lock()
                .map_err(|_| "store lock poisoned")?
                .is_cancelled(&id)
                .map_err(|error| error.to_string())?
            {
                cancel.store(true, Ordering::Release);
            }
            drop(lifecycle);
            // Stop device ingress even if writing finalization metadata fails.
            // Otherwise an error could leave an invisible recording running.
            if let Some(handle) = live.handle.lock().unwrap().as_ref() {
                handle.request_stop();
            }
            let persistence_start = app
                .state::<Arc<Mutex<Store>>>()
                .lock()
                .map_err(|_| "store lock poisoned")?
                .begin_live_finalization(&id, now_ms())
                .map_err(|error| error.to_string());
            let result = finalization::finish_after_acknowledgement(
                || {
                    if let Some(path) = debug_log_path(&app) {
                        debug_log(
                            &path,
                            &format!(
                                "stop_ack_ms={} session={id} persistence_started={}",
                                stop_requested.elapsed().as_millis(),
                                persistence_start.is_ok()
                            ),
                        );
                    }
                    // Device ingress is already stopping, so the UI may regain control even
                    // when the finalization marker could not be written. The background
                    // finalizer still attempts the archive and reports/persists its error.
                    if let Some(sender) = acknowledge.take() {
                        let _ = sender.send(Ok(Vec::new()));
                    }
                },
                || {
                    stop_live_blocking(
                        app.state::<Arc<Mutex<Store>>>(),
                        app.state::<LiveState>(),
                        app.state::<WorkerHandle>(),
                        app.clone(),
                    )
                },
            );
            if let Err(error) = &result {
                // No new session can start while this claim is held. Clear only
                // the failed session, recovering a poisoned slot for future use.
                {
                    let mut slot = live
                        .capture
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    if slot.as_ref().is_some_and(|capture| {
                        capture
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .id
                            == id
                    }) {
                        slot.take();
                    }
                }
                live.capture.clear_poison();
                *live
                    .error
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(error.clone());
                if let Ok(mut store) = app.state::<Arc<Mutex<Store>>>().lock() {
                    let _ = store.fail_if_not_cancelled(&id, error, now_ms());
                }
            }
            let status_result = app
                .state::<Arc<Mutex<Store>>>()
                .lock()
                .map_err(|_| "store lock poisoned")?
                .finish_live_finalization(&id, result.is_ok(), now_ms())
                .map_err(|error| error.to_string());
            *live.finalization_cancel.lock().unwrap() = None;
            status_result?;
            if let Some(path) = debug_log_path(&app) {
                debug_log(
                    &path,
                    &format!(
                        "stop_finalization_ms={} session={id}",
                        stop_requested.elapsed().as_millis()
                    ),
                );
            }
            persistence_start?;
            result
        })();
        if let Some(sender) = acknowledge.take() {
            let _ = sender.send(result.clone());
        }
        if let Err(error) = result {
            if let Some(path) = debug_log_path(&app) {
                debug_log(&path, &format!("Live finalization failed: {error}"));
            }
        }
    });
    acknowledgement
        .await
        .map_err(|_| "Live finalizer stopped before acknowledging capture shutdown".to_string())?
}

fn stop_live_blocking(
    state: tauri::State<'_, Arc<Mutex<Store>>>,
    live: tauri::State<'_, LiveState>,
    worker: tauri::State<'_, WorkerHandle>,
    app: tauri::AppHandle,
) -> Result<Vec<String>, String> {
    struct NotifyWorkerOnExit(Sender<()>);
    impl Drop for NotifyWorkerOnExit {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }
    let _notify = NotifyWorkerOnExit(worker.0.clone());
    let log_path = debug_log_path(&app);
    let log = |message: &str| {
        if let Some(path) = log_path.as_ref() {
            debug_log(path, message);
        }
    };
    log("stop_live begin");
    live.paused.store(false, Ordering::Relaxed);
    if let Some(handle) = live.handle.lock().unwrap().take() {
        handle.stop();
    }
    log("capture stopped");
    if let Some(stop) = live.inference_stop.lock().unwrap().take() {
        let _ = stop.send(());
    }
    if let Some(thread) = live.inference_thread.lock().unwrap().take() {
        // Completion is reported only after the final inference flush. The
        // previous three-second detach left live records visibly incomplete.
        let waited = std::time::Instant::now();
        if thread.join().is_err() {
            *live.error.lock().unwrap() =
                Some("Live inference worker panicked; audio archive preserved".into());
        }
        log(&format!(
            "inference final flush joined in {}ms",
            waited.elapsed().as_millis()
        ));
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
    let duration = (now_ms() - capture.started_ms) as f64 / 1000.0;
    let files: Vec<String> = match capture.finish() {
        Ok(files) => files,
        Err(error) => {
            let mut store = lock_store(&state)?;
            if store.is_cancelled(&id).unwrap_or(false) {
                let _ = store.acknowledge_cancel(&id, now_ms());
            } else {
                let _ = store.fail_if_not_cancelled(&id, &error.to_string(), now_ms());
            }
            // LiveCapture owns exact staged-output rollback. Do not delete
            // legacy filenames here: they may be valid recovery archives.
            drop(capture);
            *live.capture.lock().unwrap() = None;
            let _ = worker.0.send(());
            return Err(error.to_string());
        }
    }
    .into_iter()
    .map(|path| path.to_string_lossy().into_owned())
    .collect();
    let mut store = lock_store(&state)?;
    let target_exited_note = capture_error
        .as_deref()
        .is_some_and(|e| e.contains("Selected application exited"))
        .then(|| "Целевое приложение закрыто; уже записанный звук и расшифровка сохранены.".to_string());
    let has_archived_or_segments = !files.is_empty()
        || !store.segments(&id).unwrap_or_default().is_empty();
    if target_exited_note.is_some() && has_archived_or_segments {
        if store.is_cancelled(&id).unwrap_or(false) {
            let _ = store.acknowledge_cancel(&id, now_ms());
            drop(capture);
            *live.capture.lock().unwrap() = None;
            let _ = worker.0.send(());
            return Ok(files);
        }
        if let Err(error) =
            store.complete_live_archive(&id, duration, files.first().map(String::as_str), now_ms())
        {
            let message = format!("Audio archive saved but final metadata commit failed: {error}");
            if !store
                .fail_live_archive(
                    &id,
                    &message,
                    Some(duration),
                    files.first().map(String::as_str),
                    now_ms(),
                )
                .unwrap_or(false)
            {
                let _ = store.fail_if_not_cancelled(&id, &message, now_ms());
            }
            let _ = worker.0.send(());
            return Err(message);
        }
        let settings = app.state::<WorkstationRuntime>().settings.lock().unwrap().clone();
        if !settings.keep_audio {
            let _ = capture.cleanup_committed_raw();
        }
        drop(capture);
        *live.capture.lock().unwrap() = None;
        let _ = worker.0.send(());
        let _ = app.emit(
            "live-process-exited",
            serde_json::json!({
                "id": id,
                "message": target_exited_note.unwrap_or_default(),
            }),
        );
        return Ok(files);
    }
    if let Some(error) = live_error.or(capture_error) {
        if store.is_cancelled(&id).unwrap_or(false) {
            let _ = store.acknowledge_cancel(&id, now_ms());
        } else if !store
            .fail_live_archive(
                &id,
                &error,
                Some(duration),
                files.first().map(String::as_str),
                now_ms(),
            )
            .unwrap_or(false)
        {
            let _ = store.fail_if_not_cancelled(&id, &error, now_ms());
        }
        drop(capture);
        *live.capture.lock().unwrap() = None;
        let _ = worker.0.send(());
        return Err(error);
    }
    if store.is_cancelled(&id).unwrap_or(false) {
        let _ = store.acknowledge_cancel(&id, now_ms());
        drop(capture);
        *live.capture.lock().unwrap() = None;
        let _ = worker.0.send(());
        return Ok(files);
    }
    if let Err(error) =
        store.complete_live_archive(&id, duration, files.first().map(String::as_str), now_ms())
    {
        let message = format!("Audio archive saved but final metadata commit failed: {error}");
        if !store
            .fail_live_archive(
                &id,
                &message,
                Some(duration),
                files.first().map(String::as_str),
                now_ms(),
            )
            .unwrap_or(false)
        {
            let _ = store.fail_if_not_cancelled(&id, &message, now_ms());
        }
        let _ = worker.0.send(());
        return Err(message);
    }
    if let Err(error) = capture.cleanup_committed_raw() {
        log(&format!("committed archive raw cleanup deferred: {error}"));
    }
    let settings = app.state::<WorkstationRuntime>().settings.lock().unwrap().clone();
    drop(store);
    maybe_auto_copy_and_notify(&app, &app.state::<Arc<Mutex<Store>>>(), &id, &settings);
    drop(capture);
    *live.capture.lock().unwrap() = None;
    let _ = worker.0.send(());
    log("stop_live completed");
    Ok(files)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut context = tauri::generate_context!();
    #[cfg(desktop)]
    profile_identity::configure(&mut context).expect("Could not resolve the VØXSTEN profile");
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init());
    #[cfg(feature = "record-shortcut")]
    let builder = builder.plugin(record_shortcut::plugin());
    builder.setup(|app| {
            #[cfg(feature = "record-shortcut")]
            app.manage(record_shortcut::RecordShortcutState::new());
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            // A confirmed library restore is completed before any worker opens
            // the database, so no writer can observe a half-swapped library.
            apply_pending_library_restore(&data_dir)?;
            #[cfg(windows)]
            app.manage(win_shell::WriterLock::acquire(&data_dir).map_err(std::io::Error::other)?);
            let mut store = Store::open(data_dir.join("gigaam.sqlite3"))?;
            store.recover_interrupted(now_ms())?;
            // Older archives used a fixed mixed.<ext>/tracks.json pair; adopt
            // timestamped names so a second session cannot overwrite the mix.
            store.migrate_mixed_archives(&data_dir)?;

            let device_cfg = store
                .get_setting("asr_device_config_v1")?
                .and_then(|s| serde_json::from_str::<gpu_runtime::DeviceConfig>(&s).ok())
                .unwrap_or_default();
            let ws_settings = store
                .get_setting("workstation_settings_v1")?
                .and_then(|s| serde_json::from_str::<profiles::WorkstationSettings>(&s).ok())
                .unwrap_or_default();
            let mut ext_cfg = store
                .get_setting("external_stt_config_v1")?
                .and_then(|s| serde_json::from_str::<external_asr::ExternalSttConfig>(&s).ok())
                .unwrap_or_default();
            ext_cfg.has_api_key = external_asr::has_api_key();

            #[cfg(all(feature = "record-shortcut", windows))]
            if let Some(raw_sc) = store.get_setting("record_shortcut_v1")? {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw_sc) {
                    let enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false);
                    let accel = v.get("accelerator").and_then(|x| x.as_str());
                    let sc_state = app.state::<record_shortcut::RecordShortcutState>();
                    let _ = record_shortcut::platform::restore_persisted(app.handle(), &sc_state, enabled, accel);
                }
            }

            let runtime = WorkstationRuntime {
                app_data_dir: data_dir.clone(),
                device_config: Arc::new(Mutex::new(device_cfg)),
                settings: Arc::new(Mutex::new(ws_settings)),
                external_stt: Arc::new(Mutex::new(ext_cfg)),
                last_run: Arc::new(Mutex::new(None)),
                shared_processor: Arc::new(Mutex::new(None)),
                shared_processor_gen: Arc::new(AtomicU64::new(0)),
            };

            let store = Arc::new(Mutex::new(store));
            let model_dir = data_dir.join("models");
            let inference = Arc::new(Mutex::new(()));
            let worker = start_worker(
                store.clone(),
                model_dir.clone(),
                inference.clone(),
                runtime.clone(),
                app.handle().clone(),
            );
            app.manage(runtime);
            crate::runtime_telemetry::init();
            app.manage(inference);
            app.manage(CompareTask::default());
            worker.0.send(()).map_err(std::io::Error::other)?;
            app.manage(store);
            let last_success_ms =
                std::fs::read_to_string(data_dir.join("library-backup/last-success-v2"))
                    .ok()
                    .and_then(|value| value.trim().parse().ok());
            let automatic = std::fs::read_to_string(data_dir.join("library-backup-automatic"))
                .is_ok_and(|value| value.trim() == "1");
            let backup = Arc::new(Mutex::new(LibraryBackupStatus {
                last_success_ms,
                automatic,
                ..Default::default()
            }));
            start_library_backup_worker(data_dir.clone(), backup.clone());
            app.manage(backup);
            app.manage(worker);
            app.manage(ModelManager::new(model_dir));
            app.manage(LiveState::new());
            drive_outbox::start_worker(data_dir, app.handle().clone());

            // Setup Windows/desktop system tray with capture & record controls.
            {
                use tauri::menu::{Menu, MenuItem};
                use tauri::tray::TrayIconBuilder;
                let show_item = MenuItem::with_id(app, "tray_show", "Открыть VØXSTEN", true, None::<&str>)?;
                let capture_item = MenuItem::with_id(app, "tray_capture", "Открыть пульт захвата", true, None::<&str>)?;
                let toggle_item = MenuItem::with_id(app, "tray_toggle_record", "Старт / Стоп записи", true, None::<&str>)?;
                let quit_item = MenuItem::with_id(app, "tray_quit", "Выход", true, None::<&str>)?;
                let menu = Menu::with_items(app, &[&show_item, &capture_item, &toggle_item, &quit_item])?;
                let mut tray = TrayIconBuilder::with_id("main-tray")
                    .tooltip("VØXSTEN by NZDS/SOFTWARE")
                    .menu(&menu)
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "tray_show" => {
                            let _ = show_main_window(app.clone());
                        }
                        "tray_capture" => {
                            let _ = show_main_window(app.clone());
                            let _ = app.emit_to("main", "tray-open-capture", ());
                        }
                        "tray_toggle_record" => {
                            let _ = app.emit_to("main", "workstation-record-shortcut", ());
                        }
                        "tray_quit" => {
                            crate::runtime_telemetry::shutdown();
                            sidecar_asr::shutdown_sidecar();
                            app.exit(0);
                        }
                        _ => {}
                    });
                if let Some(icon) = app.default_window_icon() {
                    tray = tray.icon(icon.clone());
                }
                let _ = tray.build(app);
            }

            if let Some(path) = app
                .path()
                .app_data_dir()
                .ok()
                .map(|dir| dir.join("gigaam-debug.log"))
            {
                debug_log(&path, &format!("app started {BUILD_TAG}"));
            }
            Ok(())
        })
        .on_window_event(|_window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                crate::runtime_telemetry::shutdown();
                sidecar_asr::shutdown_sidecar();
            }
        })
        .invoke_handler(tauri::generate_handler![
            summarize_ollama,
            cancel_summary,
            list_summary_models,
            install_summary_runtime,
            download_summary_model,
            installed_summary_model,
            summarize_gguf,
            summarize_api,
            list_summary_api_models,
            set_summary_api_key,
            summary_prompt_presets,
            set_summary_profile_key,
            list_summary_profile_models,
            summarize_recording,
            load_summary,
            save_summary,
            load_comments,
            save_comments,
            save_summary_export,
            load_proofread,
            save_proofread,
            proofread_transcription,
            google_drive_connect,
            google_drive_disconnect,
            google_drive_connected,
            library_backup_status,
            library_backup_save_now,
            library_backup_prepare_restore,
            library_backup_apply_restore,
            library_backup_set_automatic,
            google_drive_queue_status,
            google_drive_prepare_folder,
            google_drive_upload,
            google_drive_resolve,
            google_drive_snapshots,
            google_drive_branches,
            google_drive_tree,
            google_drive_selection,
            google_drive_save_selection,
            google_drive_trash_snapshot,
            google_drive_restored_ids,
            google_drive_local_lineage,
            google_drive_restore,
            load_organization,
            save_organization,
            enqueue_files,
            start_transcription,
            set_phrase_recognition,
            get_phrase_recognition,
            diarize_recording,
            download_diarization_model,
            installed_diarization_model,
            list_queue,
            list_history,
            allow_audio_asset,
            search_history,
            get_segments,
            cancel_transcription,
            retry_transcription,
            remove_queue_item,
            delete_history,
            export_transcription,
            save_export,
            session_audio_files,
            mixed_session_audio,
            export_session_audio,
            update_segment_text,
            rename_speaker,
            update_segment_group,
            clear_transcript,
            rename_transcription,
            start_live,
            set_mic_gain,
            pause_live,
            resume_live,
            list_microphones,
            supports_application_capture,
            #[cfg(feature = "record-shortcut")]
            record_shortcut::platform::record_shortcut_set,
            #[cfg(feature = "record-shortcut")]
            record_shortcut::platform::record_shortcut_status,
            list_capture_apps,
            live_status,
            stop_live,
            live_finalizing,
            model_status,
            list_asr_models,
            load_asr_comparison,
            compare_asr_models,
            cancel_asr_comparison,
            select_asr_model,
            model_directory,
            load_summary_settings,
            save_summary_settings,
            download_model,
            cancel_model_download,
            gpu_status,
            runtime_telemetry,
            get_device_config,
            set_device_config,
            install_cuda_runtime,
            verify_cuda_runtime,
            unload_asr_model,
            get_transcription_telemetry,
            get_sidecar_status,
            install_asr_sidecar,
            get_external_stt_config,
            save_external_stt_config,
            test_external_stt,
            list_profiles,
            get_workstation_settings,
            save_workstation_settings,
            apply_profile,
            copy_to_clipboard,
            show_main_window,
            legacy_import_status,
            legacy_import_apply,
        ])
        .run(context)
        .expect("error while building tauri application");
}

#[cfg(test)]
mod lifecycle_tests {
    #[test]
    fn live_reconfiguration_guard_blocks_active_and_finalizing_sessions() {
        let live = super::LiveState::new();
        assert!(
            live.reconfiguration_guard().is_ok(),
            "an idle live state must allow reconfiguration"
        );

        live.finalizing
            .store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(
            live.reconfiguration_guard().is_err(),
            "a finalizing session must block reconfiguration"
        );
        live.finalizing
            .store(false, std::sync::atomic::Ordering::SeqCst);

        let capture = super::live::LiveCapture::new(
            "guard".into(),
            0,
            super::live::LiveSource::Microphone,
            None,
            false,
            super::live::ArchiveFormat::Ogg,
            1.0,
            std::path::PathBuf::new(),
            None,
        );
        *live.capture.lock().unwrap() = Some(std::sync::Arc::new(std::sync::Mutex::new(capture)));
        assert!(
            live.reconfiguration_guard().is_err(),
            "an active capture must block reconfiguration"
        );

        *live.capture.lock().unwrap() = None;
        assert!(
            live.reconfiguration_guard().is_ok(),
            "the lifecycle lock must be released after a rejection"
        );
    }
}
} // mod tauri_shell

#[cfg(feature = "tauri-shell")]
pub use tauri_shell::run;

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    #[test]
    fn generated_ids_are_unique() {
        let ids: HashSet<_> = (0..100).map(|_| super::new_id()).collect();
        assert_eq!(ids.len(), 100);
    }

    #[test]
    fn live_timestamp_has_filename_safe_utc_shape() {
        assert_eq!(super::live_timestamp(0), "19700101-000000");
        assert_eq!(super::live_timestamp(1_700_000_000_000), "20231114-221320");
    }
}
pub mod speaker_features;
pub mod diarization;
