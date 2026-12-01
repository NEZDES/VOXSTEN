//! C ABI v1 FFI boundary for the Flutter Windows runner (`gigaam_desktop_lib.dll`).
//!
//! # Ownership & Lifetime Contract
//! - Every `*mut c_char` returned directly (`voxsten_service_call_sync`, `*error_out`)
//!   is allocated via `CString::into_raw()` and **must** be freed by the caller via
//!   `voxsten_string_free(ptr)`.
//! - Every `*const c_char` passed to `completion_cb` or `event_cb` is also
//!   heap-allocated via `CString::into_raw()` so Dart `NativeCallable.listener`
//!   closures (which execute asynchronously on the Dart isolate after the native
//!   call returns) receive a valid pointer; the Dart listener **must** free it
//!   via `voxsten_string_free(ptr)` in a `finally` block.
//! - Every `extern "C"` entrypoint wraps its body in `std::panic::catch_unwind`
//!   so no Rust panic ever unwinds across the FFI boundary.
//! - Callbacks must enqueue and return (as `NativeCallable.listener` does),
//!   without synchronously re-entering this ABI. Destroy waits for native
//!   callback invocations to return and prevents new ones. The caller must
//!   serialize handle use with destroy. Already queued Dart messages are separate.
//! - Preview builds fail closed. `voxsten_check_single_instance` and
//!   `voxsten_service_create` refuse to run unless `VOXSTEN_PROFILE_BASE` is an
//!   absolute path the shared resolver accepts (never the live AppData profile)
//!   and `VOXSTEN_TEST_KEYRING=1` is set, so they never open the live profile,
//!   the machine keyring, the owner's Drive credential file, or the outbox.
//! - The Android entrypoint `voxsten_service_create_android` accepts only an
//!   absolute, existing, non-symlinked `files_dir` supplied by the trusted
//!   native host, keeps the profile inside `<files_dir>/data` and
//!   `<files_dir>/local` (no desktop lookup), leaves the Win32 shell and Drive
//!   outbox stopped, and uses process-local credentials by compile-time
//!   platform selection. It never mutates the environment.
//! - The Android offline seed is the APK payload the trusted Kotlin host has
//!   already staged under `<files_dir>/models/essential`; nothing is scanned
//!   or extracted here. It is opt-in: a directory that exists but lacks any
//!   pinned catalogue file fails closed, and an absent directory keeps the
//!   pre-seed behaviour so no-assets builds stay viable. The installer still
//!   verifies every byte, so a wrong payload also stops creation.
//! - The Windows production entrypoint `voxsten_service_create_windows` keeps
//!   the v1 desktop signature (`main_hwnd, event_cb, error_out`) and is therefore
//!   never selected implicitly by the current runner. It resolves the machine
//!   profile in place through the shared ADR-0002 resolver (predecessor identity
//!   retained, never cloned), refuses inherited preview isolation environment,
//!   and keeps `start_shell` so the Win32 shell and its exclusive `WriterLock`
//!   are held on the live profile. Queued Drive uploads stay stopped through an
//!   explicit `resume_drive_outbox = false`, which is separate from owning the
//!   shell. The only model seed it accepts is the explicit offline payload beside
//!   the installed executable (`models/essential`), and only when that directory
//!   exists. `voxsten_check_single_instance_windows` is the matching production
//!   single-instance symbol (same `int()` v1 binding).

use std::{
    ffi::{CStr, CString, c_char},
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

use serde_json::{Value, json};
use tokio::runtime::{Builder, Runtime};

use crate::profile_identity::ResolvedProfile;
use crate::service::{EventSink, ServiceError, VoxstenService};

pub const ABI_VERSION: u32 = 1;

/// Resolves the profile for a Flutter FFI entrypoint.
///
/// Preview fails closed before any live profile lookup. It requires an
/// absolute `VOXSTEN_PROFILE_BASE` accepted by
/// the shared resolver (which rejects the live AppData profile tree) and
/// `VOXSTEN_TEST_KEYRING=1` so the machine keyring is never touched.
fn preview_profile() -> Result<ResolvedProfile, ServiceError> {
    preview_profile_with(
        std::env::var_os("VOXSTEN_PROFILE_BASE").map(PathBuf::from),
        crate::secret_store::using_test_keyring(),
        dirs::data_dir(),
        dirs::data_local_dir(),
    )
}

fn preview_profile_with(
    isolated_base: Option<PathBuf>,
    test_keyring: bool,
    system_data: Option<PathBuf>,
    system_local: Option<PathBuf>,
) -> Result<ResolvedProfile, ServiceError> {
    let Some(base) = isolated_base else {
        return Err(ServiceError::new(
            "preview_requires_isolated_profile",
            "Flutter preview builds require an absolute VOXSTEN_PROFILE_BASE; refusing to open the live profile.",
        ));
    };
    if !test_keyring {
        return Err(ServiceError::new(
            "preview_requires_test_keyring",
            "Flutter preview builds require VOXSTEN_TEST_KEYRING=1; refusing to use the machine credential store.",
        ));
    }
    if system_data.is_none() || system_local.is_none() {
        return Err(ServiceError::new("preview_profile_rejected", "Cannot rule out overlap with live profile directories."));
    }
    if !base.is_absolute() {
        return Err(ServiceError::new("preview_profile_rejected", "Preview profile base must be absolute."));
    }
    let canonical_base = std::fs::canonicalize(&base).map_err(|_| ServiceError::new(
        "preview_profile_rejected", "Preview profile base must be an existing absolute directory."))?;
    let profile =
        crate::profile_identity::resolve_profile_with(Some(base.clone()), true, system_data, system_local)
            .map_err(|e| {
                ServiceError::new(
                    "preview_profile_rejected",
                    format!("Isolated preview profile rejected: {e}"),
                )
            })?;
    if !profile.isolated {
        return Err(ServiceError::new(
            "preview_profile_rejected",
            "Preview profile is not isolated.",
        ));
    }
    if !base.is_dir() {
        return Err(ServiceError::new("preview_profile_rejected", "Preview profile base is not a directory."));
    }
    for path in [&profile.data_dir, &profile.local_data_dir, &profile.models_dir, &profile.logs_dir, &profile.cache_dir, &profile.data_dir.join("gigaam.sqlite3")] {
        for ancestor in path.ancestors().take_while(|p| *p != base.as_path()) {
            match std::fs::canonicalize(ancestor) {
                Ok(actual) if actual.starts_with(&canonical_base) => {},
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {},
                _ => return Err(ServiceError::new("preview_profile_rejected", "Preview data path resolves outside its profile base.")),
            }
        }
    }
    Ok(profile)
}

/// Resolves the profile for the Windows production entrypoint (ADR-0002).
///
/// The machine profile is selected in place: the shared resolver returns the
/// predecessor's initialized `com.voxtrace.desktop` tree when no
/// `software.nzds.voxsten` profile exists yet, so absolute audio paths, WebView
/// preferences and keyring namespaces stay valid instead of being copied.
///
/// Preview environment is refused, never folded in: `VOXSTEN_PROFILE_BASE`
/// would move the data while the single-instance identity and the `WriterLock`
/// stay live, and `VOXSTEN_TEST_KEYRING` would swap the machine credential store
/// for a process-local one. A production launcher must not inherit either.
#[cfg(any(target_os = "windows", test))]
fn windows_profile() -> Result<ResolvedProfile, ServiceError> {
    windows_profile_with(
        std::env::var_os("VOXSTEN_PROFILE_BASE").map(PathBuf::from),
        std::env::var_os("VOXSTEN_REQUIRE_ISOLATED_PROFILE").is_some_and(|value| !value.is_empty()),
        crate::secret_store::using_test_keyring(),
        dirs::data_dir(),
        dirs::data_local_dir(),
    )
}

#[cfg(any(target_os = "windows", test))]
fn windows_profile_with(
    preview_base: Option<PathBuf>,
    require_isolated: bool,
    test_keyring: bool,
    system_data: Option<PathBuf>,
    system_local: Option<PathBuf>,
) -> Result<ResolvedProfile, ServiceError> {
    if preview_base.is_some() || require_isolated || test_keyring {
        return Err(ServiceError::new(
            "windows_preview_env_rejected",
            "Windows production launch must not inherit preview isolation environment (VOXSTEN_PROFILE_BASE, VOXSTEN_REQUIRE_ISOLATED_PROFILE, VOXSTEN_TEST_KEYRING); refusing to mix preview semantics with the live profile.",
        ));
    }
    let (Some(data), Some(local)) = (system_data, system_local) else {
        return Err(ServiceError::new(
            "windows_profile_rejected",
            "System application data directories are unavailable.",
        ));
    };
    let profile =
        crate::profile_identity::resolve_profile_with(None, false, Some(data), Some(local))
            .map_err(|e| {
                ServiceError::new(
                    "windows_profile_rejected",
                    format!("Windows production profile rejected: {e}"),
                )
            })?;
    if profile.isolated {
        return Err(ServiceError::new(
            "windows_profile_rejected",
            "Windows production launch must use the machine profile, not an isolated one.",
        ));
    }
    Ok(profile)
}

/// Resolves the optional offline model seed the Windows packager stages beside
/// the trusted installed executable (`<install dir>/models/essential`).
///
/// The payload is never discovered by scanning the working directory, an
/// environment variable or the profile: only the directory next to
/// `current_exe()` counts. A missing payload is `Ok(None)` (the install simply
/// ships no offline seed), while a payload that resolves outside the install
/// directory — for example through a symlink — is refused instead of trusted.
#[cfg(any(target_os = "windows", test))]
fn windows_seed_root() -> Result<Option<PathBuf>, ServiceError> {
    let exe = std::env::current_exe().map_err(|e| {
        ServiceError::new(
            "windows_seed_rejected",
            format!("Cannot locate the installed executable: {e}"),
        )
    })?;
    windows_seed_root_with(&exe)
}

#[cfg(any(target_os = "windows", test))]
fn windows_seed_root_with(exe: &std::path::Path) -> Result<Option<PathBuf>, ServiceError> {
    if !exe.is_absolute() {
        return Err(ServiceError::new(
            "windows_seed_rejected",
            "Installed executable path must be absolute.",
        ));
    }
    let Some(install_dir) = exe.parent() else {
        return Err(ServiceError::new(
            "windows_seed_rejected",
            "Installed executable path has no parent directory.",
        ));
    };
    let candidate = install_dir.join("models").join("essential");
    if !candidate.is_dir() {
        return Ok(None);
    }
    let install_dir = std::fs::canonicalize(install_dir).map_err(|e| {
        ServiceError::new(
            "windows_seed_rejected",
            format!("Installed application directory rejected: {e}"),
        )
    })?;
    let seed = std::fs::canonicalize(&candidate).map_err(|e| {
        ServiceError::new(
            "windows_seed_rejected",
            format!("Essential model seed rejected: {e}"),
        )
    })?;
    if !seed.starts_with(&install_dir) {
        return Err(ServiceError::new(
            "windows_seed_rejected",
            "Essential model seed resolves outside the installed application directory.",
        ));
    }
    Ok(Some(seed))
}

static ACTIVE_EVENT_SINK: OnceLock<Mutex<Option<Arc<dyn EventSink>>>> = OnceLock::new();

fn active_sink_slot() -> &'static Mutex<Option<Arc<dyn EventSink>>> {
    ACTIVE_EVENT_SINK.get_or_init(|| Mutex::new(None))
}

#[derive(Clone, Copy)]
struct CallbackPtr(extern "C" fn(*const c_char));
unsafe impl Send for CallbackPtr {}
unsafe impl Sync for CallbackPtr {}

struct FfiEventSink {
    cb: Option<CallbackPtr>,
    seq: AtomicU64,
    callbacks_open: Mutex<bool>,
}

impl FfiEventSink {
    fn new(cb: Option<extern "C" fn(*const c_char)>) -> Self {
        Self {
            cb: cb.map(CallbackPtr),
            seq: AtomicU64::new(0),
            callbacks_open: Mutex::new(true),
        }
    }

    fn shutdown(&self) {
        *self.callbacks_open.lock().unwrap_or_else(|e| e.into_inner()) = false;
    }

    fn deliver(&self, cb: CallbackPtr, payload: &str) {
        // Keep admission locked through the native trampoline, not through
        // Dart message handling or service dispatch.
        let open = self.callbacks_open.lock().unwrap_or_else(|e| e.into_inner());
        if *open {
            if let Some(ptr) = to_c_string_ptr(payload) {
                (cb.0)(ptr);
            }
        }
    }
}

impl EventSink for FfiEventSink {
    fn emit(&self, event: &str, payload: Value) {
        let Some(cb) = self.cb else {
            return;
        };
        let seq = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        let envelope = json!({
            "seq": seq,
            "event": event,
            "payload": payload,
        });
        self.deliver(cb, &envelope.to_string());
    }
}

pub struct VoxstenServiceHandle {
    service: Arc<VoxstenService>,
    runtime: Runtime,
    ffi_sink: Arc<FfiEventSink>,
}

fn to_c_string_ptr(s: &str) -> Option<*mut c_char> {
    let sanitized = if s.as_bytes().contains(&0) {
        s.replace('\0', "\u{FFFD}")
    } else {
        s.to_owned()
    };
    CString::new(sanitized).ok().map(CString::into_raw)
}

unsafe fn from_c_str(ptr: *const c_char) -> Result<String, ServiceError> {
    if ptr.is_null() {
        return Err(ServiceError::invalid_args("null C string pointer"));
    }
    let cstr = unsafe { CStr::from_ptr(ptr) };
    cstr.to_str()
        .map(str::to_owned)
        .map_err(|_| ServiceError::invalid_args("invalid UTF-8 in FFI string"))
}

fn format_ok(val: Value) -> String {
    json!({ "ok": true, "result": val }).to_string()
}

fn format_err(err: &ServiceError) -> String {
    json!({
        "ok": false,
        "error": {
            "code": err.code,
            "message": err.message,
            "diagnostics": err.diagnostics,
        }
    })
    .to_string()
}

fn format_async_ok(call_id: u64, val: Value) -> String {
    json!({ "id": call_id, "ok": true, "result": val }).to_string()
}

fn format_async_err(call_id: u64, err: &ServiceError) -> String {
    json!({
        "id": call_id,
        "ok": false,
        "error": {
            "code": err.code,
            "message": err.message,
            "diagnostics": err.diagnostics,
        }
    })
    .to_string()
}

/// Returns the C ABI version (`1`).
#[unsafe(no_mangle)]
pub extern "C" fn voxsten_abi_version() -> u32 {
    ABI_VERSION
}

/// Coordinates Windows single-instance startup before creating `FlutterWindow`.
/// Returns `1` if this process is the primary instance, `0` if a secondary
/// instance was detected and notified (caller should exit 0), or `-1` on error.
#[unsafe(no_mangle)]
pub extern "C" fn voxsten_check_single_instance() -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let Ok(profile) = preview_profile() else {
            return -1;
        };
        #[cfg(windows)]
        {
            let args: Vec<String> = std::env::args().skip(1).collect();
            let payload = serde_json::to_string(&args).unwrap_or_else(|_| "[]".into());
            match crate::win_shell::check_single_instance(&profile, &payload) {
                Ok(crate::win_shell::SingleInstanceOutcome::Primary) => 1,
                Ok(crate::win_shell::SingleInstanceOutcome::SecondaryNotified) => 0,
                Err(_) => -1,
            }
        }
        #[cfg(not(windows))]
        {
            let _ = profile;
            1
        }
    }))
    .unwrap_or(-1)
}

/// Windows production single-instance check, signature-identical to the v1
/// `voxsten_check_single_instance` binding (`int()`), for a launcher that runs
/// against the machine profile.
///
/// Same result contract as the preview symbol: `1` primary, `0` secondary
/// instance notified (caller exits 0), `-1` on error. Unlike the preview symbol
/// it never requires `VOXSTEN_PROFILE_BASE`/`VOXSTEN_TEST_KEYRING`; it uses the
/// ADR-0002 machine profile and refuses inherited preview isolation environment,
/// so the single-instance identity matches the profile the service will open.
#[cfg(any(target_os = "windows", test))]
#[unsafe(no_mangle)]
pub extern "C" fn voxsten_check_single_instance_windows() -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let Ok(profile) = windows_profile() else {
            return -1;
        };
        #[cfg(windows)]
        {
            let args: Vec<String> = std::env::args().skip(1).collect();
            let payload = serde_json::to_string(&args).unwrap_or_else(|_| "[]".into());
            match crate::win_shell::check_single_instance(&profile, &payload) {
                Ok(crate::win_shell::SingleInstanceOutcome::Primary) => 1,
                Ok(crate::win_shell::SingleInstanceOutcome::SecondaryNotified) => 0,
                Err(_) => -1,
            }
        }
        #[cfg(not(windows))]
        {
            let _ = profile;
            1
        }
    }))
    .unwrap_or(-1)
}

/// Records the main Win32 `HWND` for single-instance focus restoration, tray
/// activation, and modal COM file dialog ownership.
#[unsafe(no_mangle)]
pub extern "C" fn voxsten_set_main_hwnd(hwnd: isize) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        #[cfg(windows)]
        crate::win_shell::set_main_hwnd(hwnd);
        #[cfg(not(windows))]
        let _ = hwnd;
    }));
}

/// Forwards dropped file paths from Win32 `WM_DROPFILES` to the Dart event
/// stream as `"files-dropped"` (`{"paths": [...]}`).
#[unsafe(no_mangle)]
pub extern "C" fn voxsten_notify_dropped_files(paths_json: *const c_char) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let Ok(raw) = (unsafe { from_c_str(paths_json) }) else {
            return -1;
        };
        let Ok(paths) = serde_json::from_str::<Vec<String>>(&raw) else {
            return -2;
        };
        if let Ok(guard) = active_sink_slot().lock() {
            if let Some(sink) = guard.as_ref() {
                sink.emit("files-dropped", json!({ "paths": paths }));
                return 0;
            }
        }
        -3
    }))
    .unwrap_or(-1)
}

/// Tokio worker runtime plus the FFI sink every create entrypoint shares.
/// Argument parsing and profile policy stay with each entrypoint.
fn new_runtime_and_sink(
    event_cb: Option<extern "C" fn(*const c_char)>,
) -> Result<(Runtime, Arc<FfiEventSink>, Arc<dyn EventSink>), ServiceError> {
    let runtime = Builder::new_multi_thread()
        .enable_all()
        .thread_name("voxsten-tokio")
        .build()
        .map_err(|e| ServiceError::internal(format!("Tokio runtime init failed: {e}")))?;

    let ffi_sink = Arc::new(FfiEventSink::new(event_cb));
    let sink_dyn: Arc<dyn EventSink> = ffi_sink.clone();
    Ok((runtime, ffi_sink, sink_dyn))
}

/// Publishes a created service on the single active-sink slot and boxes the
/// handle. The slot contract is unchanged: the last created handle is the one
/// `voxsten_notify_dropped_files` reaches and `voxsten_service_destroy` clears.
fn box_handle(
    runtime: Runtime,
    ffi_sink: Arc<FfiEventSink>,
    sink_dyn: Arc<dyn EventSink>,
    service: Arc<VoxstenService>,
) -> *mut VoxstenServiceHandle {
    if let Ok(mut guard) = active_sink_slot().lock() {
        *guard = Some(sink_dyn);
    }

    Box::into_raw(Box::new(VoxstenServiceHandle {
        service,
        runtime,
        ffi_sink,
    }))
}

/// Creates the handle shared by every create entrypoint that opens the profile
/// through the preview/Android-compatible service constructor.
fn create_service_handle(
    profile: ResolvedProfile,
    start_shell: bool,
    event_cb: Option<extern "C" fn(*const c_char)>,
) -> Result<*mut VoxstenServiceHandle, ServiceError> {
    let (runtime, ffi_sink, sink_dyn) = new_runtime_and_sink(event_cb)?;
    let service = VoxstenService::create_with_profile(profile, start_shell, sink_dyn.clone())?;
    Ok(box_handle(runtime, ffi_sink, sink_dyn, service))
}

/// Seed directory the trusted Kotlin host stages, relative to `filesDir`.
///
/// Must stay identical to `EssentialAssets.SEED_DIRECTORY` on the host side;
/// the C ABI deliberately does not carry a second location.
#[cfg(any(target_os = "android", test))]
const ANDROID_SEED_RELATIVE_DIR: &str = "models/essential";

/// Resolves the optional Android offline seed staged by the Kotlin host.
///
/// The seed is explicit input, never a scan: only the one host-staged
/// directory is considered.
///
/// * Absent: `Ok(None)`, so the profile starts exactly as before (no model
///   marked ready and no download thread started).
/// * Present but not every pinned catalogue file: fails closed. A partial
///   stage is a host bug, not a reason to silently drop the offline model.
/// * Present and complete: the installer still verifies byte count and
///   SHA-256 of every file and refuses to overwrite anything.
///
/// Error text never carries the host-private path.
#[cfg(any(target_os = "android", test))]
fn android_seed_root(files_dir: &std::path::Path) -> Result<Option<PathBuf>, ServiceError> {
    let candidate = files_dir.join(ANDROID_SEED_RELATIVE_DIR);
    let metadata = match std::fs::symlink_metadata(&candidate) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(ServiceError::new(
                "android_seed_rejected",
                format!("Android model seed rejected: {error}"),
            ));
        }
    };
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(ServiceError::new(
            "android_seed_rejected",
            "Android model seed rejected: the staged seed is not a plain directory.",
        ));
    }
    if crate::model_manager::essential_seed_files()
        .into_iter()
        .any(|name| !candidate.join(name).is_file())
    {
        return Err(ServiceError::new(
            "android_seed_incomplete",
            "The bundled essential model seed is incomplete; no model was marked ready.",
        ));
    }
    Ok(Some(candidate))
}

/// Launch contract for the Windows production entrypoint.
///
/// `start_shell` stays `true`: the Win32 shell owns the exclusive `WriterLock`
/// on the live profile, so dropping the shell would drop the single-writer
/// guard. `resume_drive_outbox` stays `false` regardless of the shell: a
/// production start must not resume uploads the owner queued in an earlier
/// session without asking (AGY §8). The two are separate policies, and neither
/// may be expressed by marking the live profile isolated.
#[cfg(any(target_os = "windows", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WindowsLaunch {
    start_shell: bool,
    resume_drive_outbox: bool,
}

#[cfg(any(target_os = "windows", test))]
fn windows_launch_contract() -> WindowsLaunch {
    WindowsLaunch {
        start_shell: true,
        resume_drive_outbox: false,
    }
}

/// Creates the Win32-backed service for the Windows production entrypoint.
///
/// Only Windows can construct the shell, the `WriterLock` and WASAPI playback,
/// so the call into the service is compiled exactly there. Test builds on the
/// Linux host use the stand-in below, which keeps the launch composition
/// testable without ever opening a profile.
#[cfg(target_os = "windows")]
fn create_windows_service(
    profile: ResolvedProfile,
    sink: Arc<dyn EventSink>,
    seed: Option<&std::path::Path>,
    launch: WindowsLaunch,
) -> Result<Arc<VoxstenService>, ServiceError> {
    VoxstenService::create_with_profile_options(
        profile,
        launch.start_shell,
        sink,
        seed,
        launch.resume_drive_outbox,
    )
}

#[cfg(all(test, not(target_os = "windows")))]
fn create_windows_service(
    _profile: ResolvedProfile,
    _sink: Arc<dyn EventSink>,
    _seed: Option<&std::path::Path>,
    _launch: WindowsLaunch,
) -> Result<Arc<VoxstenService>, ServiceError> {
    Err(ServiceError::new(
        "windows_host_required",
        "The Windows production service can only be constructed on Windows.",
    ))
}

/// Shared tail of the Windows production entrypoint: `HWND`, runtime, service,
/// handle. The seed must already be resolved beside the installed executable;
/// this function never scans the profile for payloads.
#[cfg(any(target_os = "windows", test))]
fn windows_create_from_profile(
    profile: ResolvedProfile,
    seed: Option<&std::path::Path>,
    main_hwnd: isize,
    event_cb: Option<extern "C" fn(*const c_char)>,
) -> Result<*mut VoxstenServiceHandle, ServiceError> {
    #[cfg(windows)]
    if main_hwnd != 0 {
        crate::win_shell::set_main_hwnd(main_hwnd);
    }
    #[cfg(not(windows))]
    let _ = main_hwnd;

    let (runtime, ffi_sink, sink_dyn) = new_runtime_and_sink(event_cb)?;
    let service =
        create_windows_service(profile, sink_dyn.clone(), seed, windows_launch_contract())?;
    Ok(box_handle(runtime, ffi_sink, sink_dyn, service))
}

fn write_create_error(error_out: *mut *mut c_char, message: &str) {
    if error_out.is_null() {
        return;
    }
    if let Some(ptr) = to_c_string_ptr(message) {
        unsafe { *error_out = ptr };
    }
}

/// Maps a create attempt onto the C contract: the handle, else null plus a
/// heap-allocated message in `*error_out` (caller frees via
/// `voxsten_string_free`).
fn create_outcome(
    outcome: std::thread::Result<Result<*mut VoxstenServiceHandle, ServiceError>>,
    error_out: *mut *mut c_char,
    panic_message: &str,
) -> *mut VoxstenServiceHandle {
    match outcome {
        Ok(Ok(handle)) => handle,
        Ok(Err(err)) => {
            write_create_error(error_out, &err.message);
            std::ptr::null_mut()
        }
        Err(_) => {
            write_create_error(error_out, panic_message);
            std::ptr::null_mut()
        }
    }
}

/// Creates the background `VoxstenService` and Tokio multi-thread runtime.
/// On failure returns null and writes a heap-allocated UTF-8 error string to
/// `*error_out` (caller must free with `voxsten_string_free`).
#[unsafe(no_mangle)]
pub extern "C" fn voxsten_service_create(
    main_hwnd: isize,
    event_cb: Option<extern "C" fn(*const c_char)>,
    error_out: *mut *mut c_char,
) -> *mut VoxstenServiceHandle {
    let outcome = catch_unwind(AssertUnwindSafe(
        || -> Result<*mut VoxstenServiceHandle, ServiceError> {
            let profile = preview_profile()?;

            #[cfg(windows)]
            if main_hwnd != 0 {
                crate::win_shell::set_main_hwnd(main_hwnd);
            }
            #[cfg(not(windows))]
            let _ = main_hwnd;

            create_service_handle(profile, true, event_cb)
        },
    ));

    create_outcome(outcome, error_out, "Panic during voxsten_service_create")
}

/// Android create entrypoint. The trusted native host passes
/// `Context.getFilesDir()`, and only an absolute, existing, non-symlinked
/// directory is accepted. The profile is branded and isolated inside it
/// (`<files_dir>/data`, `<files_dir>/local`) without any desktop lookup; the
/// Win32 shell and Drive outbox stay stopped (`start_shell = false`) and
/// credentials are process-local by compile-time platform selection. The
/// environment is never mutated. The offline seed is opt-in: it is taken only
/// from `<files_dir>/models/essential`, which the trusted host stages from the
/// APK's bundled assets, and only when every pinned catalogue file is present;
/// an incomplete stage fails closed and no staged directory keeps the
/// pre-seed behaviour. Fails closed: returns null and writes a
/// heap-allocated error string to `*error_out`.
#[cfg(any(target_os = "android", test))]
#[unsafe(no_mangle)]
pub extern "C" fn voxsten_service_create_android(
    files_dir: *const c_char,
    event_cb: Option<extern "C" fn(*const c_char)>,
    error_out: *mut *mut c_char,
) -> *mut VoxstenServiceHandle {
    let outcome = catch_unwind(AssertUnwindSafe(
        || -> Result<*mut VoxstenServiceHandle, ServiceError> {
            let files_dir = unsafe { from_c_str(files_dir) }?;
            let profile =
                crate::profile_identity::resolve_android_profile(std::path::Path::new(&files_dir))
                    .map_err(|e| {
                        ServiceError::new(
                            "android_profile_rejected",
                            format!("Android files dir rejected: {e}"),
                        )
                    })?;
            // Opt in only to a complete host-staged seed; failures here stop
            // creation instead of starting the profile without a model.
            let seed = android_seed_root(std::path::Path::new(&files_dir))?;

            let (runtime, ffi_sink, sink_dyn) = new_runtime_and_sink(event_cb)?;
            let service = VoxstenService::create_with_profile_and_seed(
                profile,
                false,
                sink_dyn.clone(),
                seed.as_deref(),
            )?;
            Ok(box_handle(runtime, ffi_sink, sink_dyn, service))
        },
    ));

    create_outcome(
        outcome,
        error_out,
        "Panic during voxsten_service_create_android",
    )
}

/// Windows production create entrypoint, signature-identical to the v1 desktop
/// `voxsten_service_create` so a production launcher can opt in explicitly.
///
/// Deliberate differences from the preview entrypoint: the profile comes from
/// the machine AppData roots through the ADR-0002 in-place resolver, inherited
/// preview isolation environment is refused, `start_shell = true` keeps the
/// Win32 shell and the exclusive `WriterLock`, and `resume_drive_outbox = false`
/// keeps queued uploads stopped without dropping the shell. The model seed is
/// the explicit `models/essential` directory beside this executable, passed to
/// the service only when it exists. Fails closed: returns null and writes a
/// heap-allocated error string to `*error_out`.
#[cfg(any(target_os = "windows", test))]
#[unsafe(no_mangle)]
pub extern "C" fn voxsten_service_create_windows(
    main_hwnd: isize,
    event_cb: Option<extern "C" fn(*const c_char)>,
    error_out: *mut *mut c_char,
) -> *mut VoxstenServiceHandle {
    let outcome = catch_unwind(AssertUnwindSafe(
        || -> Result<*mut VoxstenServiceHandle, ServiceError> {
            let profile = windows_profile()?;
            let seed = windows_seed_root()?;
            windows_create_from_profile(profile, seed.as_deref(), main_hwnd, event_cb)
        },
    ));

    create_outcome(
        outcome,
        error_out,
        "Panic during voxsten_service_create_windows",
    )
}

/// Dispatches an async method call onto the Tokio worker pool and invokes
/// `completion_cb(json_ptr)` when finished. Never blocks the Dart UI isolate.
/// Returns `0` if queued, `< 0` on immediate argument/handle error.
#[unsafe(no_mangle)]
pub extern "C" fn voxsten_service_call_async(
    handle: *mut VoxstenServiceHandle,
    call_id: u64,
    method: *const c_char,
    params_json: *const c_char,
    completion_cb: Option<extern "C" fn(*const c_char)>,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if handle.is_null() {
            return -1;
        }
        let Some(cb) = completion_cb else {
            return -2;
        };
        let cb = CallbackPtr(cb);
        let h = unsafe { &*handle };
        let method_str = match unsafe { from_c_str(method) } {
            Ok(s) => s,
            Err(err) => {
                h.ffi_sink.deliver(cb, &format_async_err(call_id, &err));
                return 0;
            }
        };
        let params: Value = if params_json.is_null() {
            Value::Object(Default::default())
        } else {
            match unsafe { from_c_str(params_json) }
                .and_then(|s| {
                    if s.trim().is_empty() {
                        Ok(Value::Object(Default::default()))
                    } else {
                        serde_json::from_str(&s)
                            .map_err(|e| ServiceError::invalid_args(format!("invalid params JSON: {e}")))
                    }
                }) {
                Ok(v) => v,
                Err(err) => {
                    h.ffi_sink.deliver(cb, &format_async_err(call_id, &err));
                    return 0;
                }
            }
        };

        let svc = h.service.clone();
        let sink = h.ffi_sink.clone();
        h.runtime.spawn(async move {
            let payload = match svc.dispatch_async(&method_str, params).await {
                Ok(val) => format_async_ok(call_id, val),
                Err(err) => format_async_err(call_id, &err),
            };
            sink.deliver(cb, &payload);
        });
        0
    }))
    .unwrap_or(-99)
}

/// Executes a synchronous method call and returns a heap-allocated UTF-8 JSON
/// string (`{"ok":true,"result":...}` or `{"ok":false,"error":...}`).
/// Caller **must** free the returned pointer with `voxsten_string_free`.
#[unsafe(no_mangle)]
pub extern "C" fn voxsten_service_call_sync(
    handle: *mut VoxstenServiceHandle,
    method: *const c_char,
    params_json: *const c_char,
) -> *mut c_char {
    let out = catch_unwind(AssertUnwindSafe(|| {
        if handle.is_null() {
            return format_err(&ServiceError::invalid_args("null service handle"));
        }
        let h = unsafe { &*handle };
        let method_str = match unsafe { from_c_str(method) } {
            Ok(s) => s,
            Err(err) => return format_err(&err),
        };
        let params: Value = if params_json.is_null() {
            Value::Object(Default::default())
        } else {
            match unsafe { from_c_str(params_json) }.and_then(|s| {
                if s.trim().is_empty() {
                    Ok(Value::Object(Default::default()))
                } else {
                    serde_json::from_str(&s)
                        .map_err(|e| ServiceError::invalid_args(format!("invalid params JSON: {e}")))
                }
            }) {
                Ok(v) => v,
                Err(err) => return format_err(&err),
            }
        };
        match h.service.dispatch_sync(&method_str, params) {
            Ok(val) => format_ok(val),
            Err(err) => format_err(&err),
        }
    }))
    .unwrap_or_else(|_| format_err(&ServiceError::internal("Rust panic in voxsten_service_call_sync")));

    to_c_string_ptr(&out).unwrap_or(std::ptr::null_mut())
}

/// Frees a UTF-8 string previously returned or emitted by this library.
#[unsafe(no_mangle)]
pub extern "C" fn voxsten_string_free(ptr: *mut c_char) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if !ptr.is_null() {
            unsafe {
                drop(CString::from_raw(ptr));
            }
        }
    }));
}

/// Shuts down the Tokio runtime, Win32 shell, WASAPI playback, and frees `handle`.
#[unsafe(no_mangle)]
pub extern "C" fn voxsten_service_destroy(handle: *mut VoxstenServiceHandle) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if handle.is_null() {
            return;
        }
        if let Ok(mut guard) = active_sink_slot().lock() {
            *guard = None;
        }
        let boxed = unsafe { Box::from_raw(handle) };
        boxed.ffi_sink.shutdown();
        let VoxstenServiceHandle {
            service,
            runtime,
            ffi_sink: _,
        } = *boxed;
        runtime.shutdown_timeout(std::time::Duration::from_secs(5));
        drop(service);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shutdown_drains_an_entered_callback_and_rejects_late_events() {
        use std::{cell::RefCell, sync::mpsc, time::Duration};
        type Handshake = (mpsc::Sender<()>, mpsc::Receiver<()>);
        thread_local! {
            static HANDSHAKE: RefCell<Option<Handshake>> = const { RefCell::new(None) };
        }
        extern "C" fn receive(ptr: *const c_char) {
            voxsten_string_free(ptr.cast_mut());
            HANDSHAKE.with(|slot| {
                if let Some((entered, release)) = slot.borrow_mut().take() {
                    let _ = entered.send(());
                    let _ = release.recv_timeout(Duration::from_secs(3));
                }
            });
        }

        let sink = FfiEventSink::new(Some(receive));
        std::thread::scope(|threads| {
            let (entered_tx, entered_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let emitter = &sink;
            threads.spawn(move || {
                HANDSHAKE.with(|slot| *slot.borrow_mut() = Some((entered_tx, release_rx)));
                emitter.emit("test", Value::Null);
            });
            entered_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            let (attempt_tx, attempt_rx) = mpsc::channel();
            let (closed_tx, closed_rx) = mpsc::channel();
            let closer = &sink;
            threads.spawn(move || {
                attempt_tx.send(()).unwrap();
                closer.shutdown();
                closed_tx.send(()).unwrap();
            });
            attempt_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            let finished_while_callback_active = closed_rx.recv_timeout(Duration::from_millis(150)).is_ok();
            release_tx.send(()).unwrap();
            assert!(!finished_while_callback_active, "shutdown returned before the admitted callback exited");
            closed_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        });
        let (called_tx, called_rx) = mpsc::channel();
        let (_release_tx, release_rx) = mpsc::channel();
        HANDSHAKE.with(|slot| *slot.borrow_mut() = Some((called_tx, release_rx)));
        sink.emit("late", Value::Null);
        HANDSHAKE.with(|slot| slot.borrow_mut().take());
        assert!(called_rx.try_recv().is_err(), "late callback ran");
    }

    fn scratch_roots() -> (PathBuf, PathBuf, PathBuf) {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "voxsten-preview-{}-{nanos}",
            std::process::id()
        ));
        let data = root.join("Roaming");
        let local = root.join("Local");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&local).unwrap();
        (root, data, local)
    }

    fn restore_env(saved: &[(&'static str, Option<std::ffi::OsString>)]) {
        unsafe {
            for (name, value) in saved {
                match value {
                    Some(value) => std::env::set_var(name, value),
                    None => std::env::remove_var(name),
                }
            }
        }
    }

    fn take_error(error: *mut c_char) -> String {
        if error.is_null() {
            return String::new();
        }
        let text = unsafe { CStr::from_ptr(error) }
            .to_string_lossy()
            .into_owned();
        voxsten_string_free(error);
        text
    }

    #[test]
    fn abi_version_is_v1() {
        assert_eq!(voxsten_abi_version(), 1);
    }

    #[test]
    fn preview_refuses_live_profile_without_isolated_base() {
        let (root, data, local) = scratch_roots();
        let live = data.join("com.voxtrace.desktop");
        std::fs::create_dir_all(&live).unwrap();
        std::fs::write(live.join("gigaam.sqlite3"), b"live").unwrap();

        let err = preview_profile_with(None, true, Some(data), Some(local)).unwrap_err();

        assert_eq!(err.code, "preview_requires_isolated_profile");
        assert_eq!(std::fs::read(live.join("gigaam.sqlite3")).unwrap(), b"live");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn preview_refuses_machine_keyring() {
        let (root, data, local) = scratch_roots();
        let err = preview_profile_with(Some(root.join("isolated")), false, Some(data), Some(local))
            .unwrap_err();
        assert_eq!(err.code, "preview_requires_test_keyring");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn preview_rejects_relative_or_live_overlapping_base() {
        let (root, data, local) = scratch_roots();

        let relative = preview_profile_with(
            Some(PathBuf::from("relative/preview")),
            true,
            Some(data.clone()),
            Some(local.clone()),
        )
        .unwrap_err();
        assert_eq!(relative.code, "preview_profile_rejected");

        let overlapping = preview_profile_with(
            Some(data.join("com.voxtrace.desktop").join("nested")),
            true,
            Some(data),
            Some(local),
        )
        .unwrap_err();
        assert_eq!(overlapping.code, "preview_profile_rejected");

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn preview_accepts_absolute_isolated_base_with_test_keyring() {
        let (root, data, local) = scratch_roots();
        let base = root.join("isolated");
        std::fs::create_dir(&base).unwrap();
        let base = std::fs::canonicalize(base).unwrap();
        let profile =
            preview_profile_with(Some(base.clone()), true, Some(data), Some(local)).unwrap();

        assert!(profile.isolated);
        assert_eq!(profile.profile_id, crate::profile_identity::CURRENT_ID);
        assert_eq!(
            profile.data_dir,
            base.join("data").join(crate::profile_identity::CURRENT_ID)
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn ffi_entrypoints_fail_closed_without_preview_env() {
        let _guard = crate::secret_store::test_env_lock();
        let saved: [(&'static str, Option<std::ffi::OsString>); 2] = [
            ("VOXSTEN_PROFILE_BASE", std::env::var_os("VOXSTEN_PROFILE_BASE")),
            ("VOXSTEN_TEST_KEYRING", std::env::var_os("VOXSTEN_TEST_KEYRING")),
        ];
        unsafe {
            std::env::remove_var("VOXSTEN_PROFILE_BASE");
            std::env::remove_var("VOXSTEN_TEST_KEYRING");
        }

        let instance = voxsten_check_single_instance();
        let mut error = std::ptr::null_mut();
        let handle = voxsten_service_create(0, None, &mut error);
        let message = take_error(error);
        restore_env(&saved);

        assert_eq!(instance, -1, "instance check must fail closed");
        assert!(handle.is_null(), "service must not be created");
        assert!(message.contains("VOXSTEN_PROFILE_BASE"), "{message}");
    }

    #[test]
    fn ffi_entrypoints_open_only_an_isolated_test_profile() {
        let _guard = crate::secret_store::test_env_lock();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "voxsten-preview-env-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&base).unwrap();
        let saved: [(&'static str, Option<std::ffi::OsString>); 2] = [
            ("VOXSTEN_PROFILE_BASE", std::env::var_os("VOXSTEN_PROFILE_BASE")),
            ("VOXSTEN_TEST_KEYRING", std::env::var_os("VOXSTEN_TEST_KEYRING")),
        ];
        unsafe {
            std::env::set_var("VOXSTEN_PROFILE_BASE", &base);
            std::env::set_var("VOXSTEN_TEST_KEYRING", "1");
        }

        let instance = voxsten_check_single_instance();
        let mut error = std::ptr::null_mut();
        let handle = voxsten_service_create(0, None, &mut error);
        let message = take_error(error);
        restore_env(&saved);

        assert!(instance >= 0, "instance check failed with {instance}");
        assert!(!handle.is_null(), "{message}");
        let expected = base
            .join("data")
            .join(crate::profile_identity::CURRENT_ID)
            .join("gigaam.sqlite3");
        assert!(expected.exists(), "{}", expected.display());
        voxsten_service_destroy(handle);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn null_string_free_and_sync_null_handle_do_not_crash() {
        voxsten_string_free(std::ptr::null_mut());
        let ptr = voxsten_service_call_sync(
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
        );
        assert!(!ptr.is_null());
        let text = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap().to_owned();
        voxsten_string_free(ptr);
        assert!(text.contains("\"ok\":false"));
    }

    fn c_path(path: &std::path::Path) -> CString {
        CString::new(path.to_str().expect("scratch paths are UTF-8")).unwrap()
    }

    #[test]
    fn android_create_fails_closed_on_null_relative_or_missing_files_dir() {
        let mut error = std::ptr::null_mut();
        let handle = voxsten_service_create_android(std::ptr::null(), None, &mut error);
        let message = take_error(error);
        assert!(handle.is_null(), "null files_dir must be refused");
        assert!(message.contains("null"), "{message}");

        let relative = CString::new("relative/files").unwrap();
        let mut error = std::ptr::null_mut();
        let handle = voxsten_service_create_android(relative.as_ptr(), None, &mut error);
        let message = take_error(error);
        assert!(handle.is_null(), "relative files_dir must be refused");
        assert!(message.contains("absolute"), "{message}");

        let (root, _data, _local) = scratch_roots();
        let missing = c_path(&root.join("absent"));
        let mut error = std::ptr::null_mut();
        let handle = voxsten_service_create_android(missing.as_ptr(), None, &mut error);
        let message = take_error(error);
        assert!(handle.is_null(), "missing files_dir must be refused");
        assert!(message.contains("exist"), "{message}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn android_create_opens_only_the_host_private_profile() {
        let _guard = crate::secret_store::test_env_lock();
        let (root, _data, _local) = scratch_roots();
        let files = root.join("files");
        std::fs::create_dir(&files).unwrap();
        let decoy = root.join("decoy");
        std::fs::create_dir(&decoy).unwrap();
        let saved: [(&'static str, Option<std::ffi::OsString>); 2] = [
            ("VOXSTEN_PROFILE_BASE", std::env::var_os("VOXSTEN_PROFILE_BASE")),
            ("VOXSTEN_TEST_KEYRING", std::env::var_os("VOXSTEN_TEST_KEYRING")),
        ];
        unsafe {
            std::env::set_var("VOXSTEN_PROFILE_BASE", &decoy);
            std::env::set_var("VOXSTEN_TEST_KEYRING", "1");
        }

        let dir = c_path(&files);
        let mut error = std::ptr::null_mut();
        let handle = voxsten_service_create_android(dir.as_ptr(), None, &mut error);
        let message = take_error(error);
        restore_env(&saved);

        assert!(!handle.is_null(), "{message}");
        let db = std::fs::canonicalize(&files)
            .unwrap()
            .join("data")
            .join(crate::profile_identity::CURRENT_ID)
            .join("gigaam.sqlite3");
        assert!(db.exists(), "{}", db.display());
        assert_eq!(
            std::fs::read_dir(&decoy).unwrap().count(),
            0,
            "the desktop profile base must not be touched"
        );
        voxsten_service_destroy(handle);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn android_create_takes_no_shell_writer_lock() {
        let (root, _data, _local) = scratch_roots();
        let files = root.join("files");
        std::fs::create_dir(&files).unwrap();
        let dir = c_path(&files);

        let mut error = std::ptr::null_mut();
        let first = voxsten_service_create_android(dir.as_ptr(), None, &mut error);
        let message = take_error(error);
        assert!(!first.is_null(), "{message}");
        let mut error = std::ptr::null_mut();
        let second = voxsten_service_create_android(dir.as_ptr(), None, &mut error);
        let message = take_error(error);
        assert!(
            !second.is_null(),
            "second create must not hit a shell writer lock: {message}"
        );
        voxsten_service_destroy(second);
        voxsten_service_destroy(first);
        let _ = std::fs::remove_dir_all(root);
    }
    #[test]
    fn windows_entrypoint_matches_the_v1_desktop_signature() {
        let _v1: extern "C" fn(
            isize,
            Option<extern "C" fn(*const c_char)>,
            *mut *mut c_char,
        ) -> *mut VoxstenServiceHandle = voxsten_service_create;
        let _windows: extern "C" fn(
            isize,
            Option<extern "C" fn(*const c_char)>,
            *mut *mut c_char,
        ) -> *mut VoxstenServiceHandle = voxsten_service_create_windows;
        let _windows_instance: extern "C" fn() -> i32 = voxsten_check_single_instance_windows;
        assert_eq!(voxsten_abi_version(), 1);
    }

    #[test]
    fn windows_profile_selects_the_predecessor_in_place() {
        let (root, data, local) = scratch_roots();
        let legacy = data.join(crate::profile_identity::PREVIOUS_ID);
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(legacy.join("gigaam.sqlite3"), b"legacy").unwrap();

        let profile = windows_profile_with(None, false, false, Some(data), Some(local)).unwrap();

        assert!(profile.is_previous_profile);
        assert!(!profile.isolated);
        assert_eq!(profile.profile_id, crate::profile_identity::PREVIOUS_ID);
        assert_eq!(profile.data_dir, legacy);
        assert_eq!(
            std::fs::read(legacy.join("gigaam.sqlite3")).unwrap(),
            b"legacy",
            "the predecessor library must stay in place"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn windows_profile_keeps_the_current_identity_when_it_exists() {
        let (root, data, local) = scratch_roots();
        std::fs::create_dir_all(data.join(crate::profile_identity::CURRENT_ID)).unwrap();
        std::fs::create_dir_all(data.join(crate::profile_identity::PREVIOUS_ID)).unwrap();

        let profile = windows_profile_with(None, false, false, Some(data), Some(local)).unwrap();

        assert_eq!(profile.profile_id, crate::profile_identity::CURRENT_ID);
        assert!(!profile.is_previous_profile);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn windows_profile_refuses_preview_environment() {
        let (root, data, local) = scratch_roots();
        let preview = root.join("preview");
        std::fs::create_dir(&preview).unwrap();

        let base = windows_profile_with(
            Some(preview),
            false,
            false,
            Some(data.clone()),
            Some(local.clone()),
        )
        .unwrap_err();
        assert_eq!(base.code, "windows_preview_env_rejected");
        assert!(
            base.message.contains("VOXSTEN_PROFILE_BASE"),
            "{}",
            base.message
        );

        let isolated =
            windows_profile_with(None, true, false, Some(data.clone()), Some(local.clone()))
                .unwrap_err();
        assert_eq!(isolated.code, "windows_preview_env_rejected");

        let keyring = windows_profile_with(None, false, true, Some(data), Some(local)).unwrap_err();
        assert_eq!(keyring.code, "windows_preview_env_rejected");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn windows_profile_refuses_unavailable_system_roots() {
        let err = windows_profile_with(None, false, false, None, None).unwrap_err();
        assert_eq!(err.code, "windows_profile_rejected");
    }

    #[test]
    fn windows_launch_contract_keeps_the_shell_lock_and_stops_the_outbox() {
        let launch = windows_launch_contract();

        assert!(
            launch.start_shell,
            "the Win32 shell owns the exclusive WriterLock on the live profile"
        );
        assert!(
            !launch.resume_drive_outbox,
            "a production start must not resume uploads queued in an earlier session"
        );
    }

    #[test]
    fn windows_seed_root_accepts_only_the_payload_beside_the_installed_executable() {
        let (root, _data, _local) = scratch_roots();
        let install = root.join("Voxsten");
        let seed = install.join("models").join("essential");
        std::fs::create_dir_all(&seed).unwrap();
        let exe = install.join("voxsten.exe");
        std::fs::write(&exe, b"synthetic executable placeholder").unwrap();

        let found = windows_seed_root_with(&exe)
            .unwrap()
            .expect("the payload beside the executable must be found");

        assert_eq!(found, std::fs::canonicalize(&seed).unwrap());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn windows_seed_root_is_absent_when_the_install_ships_no_payload() {
        let (root, _data, _local) = scratch_roots();
        let install = root.join("Voxsten");
        std::fs::create_dir_all(&install).unwrap();
        let exe = install.join("voxsten.exe");
        std::fs::write(&exe, b"synthetic executable placeholder").unwrap();

        assert_eq!(
            windows_seed_root_with(&exe).unwrap(),
            None,
            "no payload is not an error, and nothing is scanned or guessed"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn windows_seed_root_refuses_a_relative_executable_path() {
        let err = windows_seed_root_with(std::path::Path::new("voxsten.exe")).unwrap_err();

        assert_eq!(err.code, "windows_seed_rejected");
        assert!(err.message.contains("absolute"), "{}", err.message);
    }

    #[cfg(unix)]
    #[test]
    fn windows_seed_root_refuses_a_payload_outside_the_install_directory() {
        let (root, _data, _local) = scratch_roots();
        let install = root.join("Voxsten");
        let outside = root.join("outside").join("essential");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(install.join("models")).unwrap();
        std::os::unix::fs::symlink(&outside, install.join("models").join("essential")).unwrap();
        let exe = install.join("voxsten.exe");
        std::fs::write(&exe, b"synthetic executable placeholder").unwrap();

        let err = windows_seed_root_with(&exe).unwrap_err();

        assert_eq!(err.code, "windows_seed_rejected");
        assert!(err.message.contains("outside"), "{}", err.message);
        let _ = std::fs::remove_dir_all(root);
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn windows_create_without_a_windows_host_does_not_open_the_profile() {
        let (root, data, local) = scratch_roots();
        let profile = windows_profile_with(None, false, false, Some(data), Some(local)).unwrap();
        let models_dir = profile.models_dir.clone();

        let err = windows_create_from_profile(profile, None, 0, None).unwrap_err();

        assert_eq!(err.code, "windows_host_required");
        assert!(
            !models_dir.exists(),
            "a refused launch must not create the profile, its database or its writer lock"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn windows_entrypoint_refuses_inherited_preview_environment() {
        let _guard = crate::secret_store::test_env_lock();
        let (root, _data, _local) = scratch_roots();
        let preview = root.join("preview");
        std::fs::create_dir(&preview).unwrap();
        std::fs::write(preview.join("marker"), b"untouched").unwrap();
        let saved: [(&'static str, Option<std::ffi::OsString>); 2] = [
            (
                "VOXSTEN_PROFILE_BASE",
                std::env::var_os("VOXSTEN_PROFILE_BASE"),
            ),
            (
                "VOXSTEN_TEST_KEYRING",
                std::env::var_os("VOXSTEN_TEST_KEYRING"),
            ),
        ];
        unsafe {
            std::env::set_var("VOXSTEN_PROFILE_BASE", &preview);
            std::env::set_var("VOXSTEN_TEST_KEYRING", "1");
        }

        let mut error = std::ptr::null_mut();
        let handle = voxsten_service_create_windows(0, None, &mut error);
        let message = take_error(error);
        restore_env(&saved);

        assert!(
            handle.is_null(),
            "the production entrypoint must refuse preview environment"
        );
        assert!(message.contains("VOXSTEN_PROFILE_BASE"), "{message}");
        assert_eq!(
            std::fs::read_dir(&preview).unwrap().count(),
            1,
            "the preview base must not be touched"
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
