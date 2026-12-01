//! Windows desktop shell integration for the Flutter host:
//! - Single-instance coordination (`{id}-sim`, `{id}-sic`, `{id}-siw`, `WM_COPYDATA` 1542)
//! - Exclusive profile writer lock (`<data_dir>/.voxsten-writer.lock`, shareMode 0)
//! - Hidden Win32 worker window thread (single-instance activation, `WM_HOTKEY`, system tray)
//! - Native COM `IFileOpenDialog` / `IFileSaveDialog` on dedicated STA threads
//! - `reveal_in_explorer` and `open_external_url` (`https://` only)

use std::{
    fs::File,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicIsize, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
};

use sha2::{Digest, Sha256};
use windows::{
    Win32::{
        Foundation::{
            CloseHandle, ERROR_ALREADY_EXISTS, ERROR_CANCELLED, GetLastError, HANDLE, HINSTANCE,
            HWND, LPARAM, LRESULT, POINT, RPC_E_CHANGED_MODE, S_FALSE, S_OK, WPARAM,
        },
        System::{
            Com::{
                CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize,
            },
            DataExchange::COPYDATASTRUCT,
            Threading::CreateMutexW,
        },
        UI::{
            Input::KeyboardAndMouse::{
                HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
                RegisterHotKey, UnregisterHotKey,
            },
            Shell::{
                Common::COMDLG_FILTERSPEC,
                FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT,
                FOS_PATHMUSTEXIST, FileOpenDialog, FileSaveDialog, IFileOpenDialog,
                IFileSaveDialog, ILCreateFromPathW, ILFree, NIF_ICON, NIF_MESSAGE, NIF_TIP,
                NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, SHOpenFolderAndSelectItems, SIGDN_FILESYSPATH,
                Shell_NotifyIconW, ShellExecuteW,
            },
            WindowsAndMessaging::{
                ASFW_ANY, AllowSetForegroundWindow, AppendMenuW, BringWindowToTop,
                CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
                DispatchMessageW, FindWindowW, GCLP_HICON, GWLP_HINSTANCE, GWLP_USERDATA,
                GetClassLongPtrW, GetCursorPos, GetMessageW, GetWindowLongPtrW, IDI_APPLICATION,
                IsIconic, LoadIconW, MF_STRING, MSG, PostMessageW, PostQuitMessage,
                RegisterClassExW, SMTO_ABORTIFHUNG, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL,
                UnregisterClassW,
                SendMessageTimeoutW, SetForegroundWindow, SetWindowLongPtrW, ShowWindow,
                TPM_BOTTOMALIGN, TPM_RIGHTBUTTON, TrackPopupMenuEx, TranslateMessage, WM_APP,
                WM_COMMAND, WM_CONTEXTMENU, WM_COPYDATA, WM_DESTROY, WM_HOTKEY,
                WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSEXW,
                WS_OVERLAPPED,
            },
        },
    },
    core::{HSTRING, PCWSTR, PWSTR, w},
};

use crate::{
    profile_identity::ResolvedProfile,
    record_shortcut::{self, Edge, EVENT_NAME as SHORTCUT_EVENT_NAME, Registry, ReleaseGate, ShortcutBackend},
    service::EventSink,
};

pub const WM_COPYDATA_SINGLE_INSTANCE: usize = 1542;
const HOTKEY_ID: i32 = 1;
const WM_APP_TRAY: u32 = WM_APP + 1;
const WM_APP_EXEC: u32 = WM_APP + 2;

const IDM_TRAY_SHOW: usize = 1001;
const IDM_TRAY_CAPTURE: usize = 1002;
const IDM_TRAY_TOGGLE_RECORD: usize = 1003;
const IDM_TRAY_QUIT: usize = 1004;

static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static SINGLE_INSTANCE_MUTEX: OnceLock<Mutex<Option<MutexHandle>>> = OnceLock::new();

struct MutexHandle(HANDLE);
unsafe impl Send for MutexHandle {}
unsafe impl Sync for MutexHandle {}

impl Drop for MutexHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

pub fn set_main_hwnd(hwnd: isize) {
    MAIN_HWND.store(hwnd, Ordering::Release);
}

pub fn get_main_hwnd() -> isize {
    MAIN_HWND.load(Ordering::Acquire)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SingleInstanceNames {
    pub mutex_name: String,
    pub class_name: String,
    pub window_name: String,
}

pub fn single_instance_names(profile: &ResolvedProfile) -> SingleInstanceNames {
    let prefix = if profile.isolated {
        let mut hasher = Sha256::new();
        hasher.update(profile.data_dir.to_string_lossy().as_bytes());
        let digest = format!("{:x}", hasher.finalize());
        format!("voxsten-isolated-{}", &digest[..16])
    } else {
        profile.profile_id.clone()
    };
    SingleInstanceNames {
        mutex_name: format!("{prefix}-sim"),
        class_name: format!("{prefix}-sic"),
        window_name: format!("{prefix}-siw"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SingleInstanceOutcome {
    Primary,
    SecondaryNotified,
}

/// Checks single-instance mutex and notifies the primary instance via
/// `WM_COPYDATA` (dwData = 1542) if another instance already owns the profile.
pub fn check_single_instance(profile: &ResolvedProfile, args_payload: &str) -> Result<SingleInstanceOutcome, String> {
    let names = single_instance_names(profile);
    let h_mutex_name = HSTRING::from(&names.mutex_name);
    let handle = unsafe { CreateMutexW(None, false, &h_mutex_name) }
        .map_err(|e| format!("CreateMutexW failed: {e}"))?;
    let last_err = unsafe { GetLastError() };
    if last_err == ERROR_ALREADY_EXISTS {
        unsafe {
            let _ = CloseHandle(handle);
        }
        notify_existing_instance(&names, args_payload);
        return Ok(SingleInstanceOutcome::SecondaryNotified);
    }

    let slot = SINGLE_INSTANCE_MUTEX.get_or_init(|| Mutex::new(None));
    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(MutexHandle(handle));
    Ok(SingleInstanceOutcome::Primary)
}

fn notify_existing_instance(names: &SingleInstanceNames, payload: &str) {
    let class = HSTRING::from(&names.class_name);
    let title = HSTRING::from(&names.window_name);
    unsafe {
        if let Ok(hwnd) = FindWindowW(&class, &title) {
            if !hwnd.0.is_null() {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let bytes = payload.as_bytes();
                let cds = COPYDATASTRUCT {
                    dwData: WM_COPYDATA_SINGLE_INSTANCE,
                    cbData: bytes.len() as u32,
                    lpData: bytes.as_ptr() as *mut _,
                };
                let mut _result = 0usize;
                let _ = SendMessageTimeoutW(
                    hwnd,
                    WM_COPYDATA,
                    WPARAM(0),
                    LPARAM(&cds as *const COPYDATASTRUCT as isize),
                    SMTO_ABORTIFHUNG,
                    3000,
                    Some(&mut _result),
                );
            }
        }
    }
}

/// Exclusive profile DB/outbox lock (`CreateFileW` with `dwShareMode = 0`)
/// held for the lifetime of `VoxstenService`.
pub struct WriterLock {
    _file: File,
    path: PathBuf,
}

impl WriterLock {
    pub fn acquire(data_dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(data_dir)
            .map_err(|e| format!("Не удалось создать папку профиля {}: {e}", data_dir.display()))?;
        let path = data_dir.join(".voxsten-writer.lock");
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(&path)
            .map_err(|e| {
                format!(
                    "Профиль уже открыт в другом экземпляре VØXSTEN или Tauri ({}): {e}",
                    path.display()
                )
            })?;
        Ok(Self { _file: file, path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

pub fn restore_and_focus_window(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
    }
}

enum ShellCmd {
    ShortcutSet {
        enabled: bool,
        accelerator: Option<String>,
        reply: mpsc::Sender<Result<ShortcutStatusResult, String>>,
    },
    ShortcutStatus {
        reply: mpsc::Sender<record_shortcut::Status>,
    },
    Shutdown,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct ShortcutStatusResult {
    pub enabled: bool,
    pub accelerator: Option<String>,
    pub warning: Option<String>,
}

/// Owns the hidden Win32 window thread (single-instance `WM_COPYDATA`, global
/// `WM_HOTKEY`, and tray icon).
pub struct WinShell {
    hwnd: AtomicIsize,
    cmd_tx: mpsc::Sender<ShellCmd>,
    queue: Arc<Mutex<Vec<ShellCmd>>>,
    thread: Option<JoinHandle<()>>,
}

impl WinShell {
    pub fn start(profile: &ResolvedProfile, sink: Arc<dyn EventSink>) -> Result<Self, String> {
        let names = single_instance_names(profile);
        let (cmd_tx, cmd_rx) = mpsc::channel::<ShellCmd>();
        let queue = Arc::new(Mutex::new(Vec::new()));
        let queue_for_thread = queue.clone();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<isize, String>>();

        let thread = thread::Builder::new()
            .name("voxsten-win-shell".into())
            .spawn(move || run_shell_thread(names, sink, cmd_rx, queue_for_thread, ready_tx))
            .map_err(|e| format!("Failed to spawn Win32 shell thread: {e}"))?;

        let hwnd = ready_rx
            .recv()
            .map_err(|_| "Win32 shell thread exited before ready".to_owned())??;

        Ok(Self {
            hwnd: AtomicIsize::new(hwnd),
            cmd_tx,
            queue,
            thread: Some(thread),
        })
    }

    pub fn shortcut_set(
        &self,
        enabled: bool,
        accelerator: Option<String>,
    ) -> Result<ShortcutStatusResult, String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.post_cmd(ShellCmd::ShortcutSet {
            enabled,
            accelerator,
            reply: reply_tx,
        })?;
        reply_rx
            .recv()
            .map_err(|_| "Win32 shell thread disconnected".to_owned())?
    }

    pub fn shortcut_status(&self) -> Result<record_shortcut::Status, String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.post_cmd(ShellCmd::ShortcutStatus { reply: reply_tx })?;
        reply_rx
            .recv()
            .map_err(|_| "Win32 shell thread disconnected".to_owned())
    }

    fn post_cmd(&self, cmd: ShellCmd) -> Result<(), String> {
        let hwnd = self.hwnd.load(Ordering::Acquire);
        if hwnd == 0 {
            return Err("Win32 shell window is closed".into());
        }
        self.queue
            .lock()
            .map_err(|_| "Shell command queue poisoned".to_owned())?
            .push(cmd);
        let _ = self.cmd_tx.send(ShellCmd::Shutdown); // noop wake-up unused; PostMessageW wakes GetMessageW
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_APP_EXEC, WPARAM(0), LPARAM(0));
        }
        Ok(())
    }
}

impl Drop for WinShell {
    fn drop(&mut self) {
        let hwnd = self.hwnd.swap(0, Ordering::AcqRel);
        if hwnd != 0 {
            if let Ok(mut q) = self.queue.lock() {
                q.push(ShellCmd::Shutdown);
            }
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_APP_EXEC, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct ShellWindowState {
    hwnd: HWND,
    sink: Arc<dyn EventSink>,
    queue: Arc<Mutex<Vec<ShellCmd>>>,
    registry: Registry,
    gate: ReleaseGate,
    tray_added: bool,
}

struct WinHotkeyBackend {
    hwnd: HWND,
    registered: Option<String>,
}

impl ShortcutBackend for WinHotkeyBackend {
    fn register(&mut self, accelerator: &str) -> Result<(), String> {
        let (mods, vk) = accelerator_to_win32(accelerator)?;
        unsafe {
            RegisterHotKey(Some(self.hwnd), HOTKEY_ID, mods | MOD_NOREPEAT, vk)
                .map_err(|e| format!("RegisterHotKey failed: {e}"))?;
        }
        self.registered = Some(accelerator.to_owned());
        Ok(())
    }

    fn unregister(&mut self, accelerator: &str) -> Result<(), String> {
        if self.registered.as_deref() == Some(accelerator) {
            unsafe {
                UnregisterHotKey(Some(self.hwnd), HOTKEY_ID)
                    .map_err(|e| format!("UnregisterHotKey failed: {e}"))?;
            }
            self.registered = None;
        }
        Ok(())
    }

    fn is_registered(&self, accelerator: &str) -> bool {
        self.registered.as_deref() == Some(accelerator)
    }
}

fn run_shell_thread(
    names: SingleInstanceNames,
    sink: Arc<dyn EventSink>,
    _cmd_rx: mpsc::Receiver<ShellCmd>,
    queue: Arc<Mutex<Vec<ShellCmd>>>,
    ready_tx: mpsc::Sender<Result<isize, String>>,
) {
    let class_h = HSTRING::from(&names.class_name);
    let title_h = HSTRING::from(&names.window_name);

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(shell_wnd_proc),
        lpszClassName: PCWSTR(class_h.as_ptr()),
        ..Default::default()
    };

    let atom = unsafe { RegisterClassExW(&wc) };
    if atom == 0 {
        let _ = ready_tx.send(Err("RegisterClassExW failed for shell window".into()));
        return;
    }

    let hwnd = match unsafe {
        CreateWindowExW(
            Default::default(),
            &class_h,
            &title_h,
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )
    } {
        Ok(hwnd) => hwnd,
        Err(e) => {
            let _ = unsafe { UnregisterClassW(&class_h, None) };
            let _ = ready_tx.send(Err(format!("CreateWindowExW failed: {e}")));
            return;
        }
    };

    let mut state = Box::new(ShellWindowState {
        hwnd,
        sink,
        queue,
        registry: Registry::default(),
        gate: ReleaseGate::new(),
        tray_added: false,
    });

    state.tray_added = add_tray_icon(hwnd);
    let state_ptr = Box::into_raw(state);
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
    }

    let _ = ready_tx.send(Ok(hwnd.0 as isize));

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let boxed = Box::from_raw(state_ptr);
        if boxed.tray_added {
            remove_tray_icon(hwnd);
        }
        let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID);
        let _ = DestroyWindow(hwnd);
        let _ = UnregisterClassW(&class_h, None);
    }
}

fn add_tray_icon(hwnd: HWND) -> bool {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_APP_TRAY,
        ..Default::default()
    };

    let main = get_main_hwnd();
    let icon = if main != 0 {
        let mh = HWND(main as *mut _);
        let hinst = unsafe { HINSTANCE(GetWindowLongPtrW(mh, GWLP_HINSTANCE) as *mut _) };
        unsafe {
            LoadIconW(Some(hinst), PCWSTR(101usize as *const u16))
                .or_else(|_| {
                    let cls_icon = GetClassLongPtrW(mh, GCLP_HICON);
                    if cls_icon != 0 {
                        Ok(windows::Win32::UI::WindowsAndMessaging::HICON(cls_icon as *mut _))
                    } else {
                        LoadIconW(None, IDI_APPLICATION)
                    }
                })
        }
    } else {
        unsafe { LoadIconW(None, IDI_APPLICATION) }
    };

    if let Ok(hicon) = icon {
        nid.hIcon = hicon;
    }

    let tip = "VØXSTEN by NZDS/SOFTWARE";
    for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16()) {
        *dst = src;
    }

    unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() }
}

fn remove_tray_icon(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_tray_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let _ = AppendMenuW(menu, MF_STRING, IDM_TRAY_SHOW, w!("Открыть VØXSTEN"));
        let _ = AppendMenuW(menu, MF_STRING, IDM_TRAY_CAPTURE, w!("Открыть пульт захвата"));
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            IDM_TRAY_TOGGLE_RECORD,
            w!("Старт / Стоп записи"),
        );
        let _ = AppendMenuW(menu, MF_STRING, IDM_TRAY_QUIT, w!("Выход"));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenuEx(
            menu,
            (TPM_RIGHTBUTTON | TPM_BOTTOMALIGN).0,
            pt.x,
            pt.y,
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
    }
}

unsafe extern "system" fn shell_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ShellWindowState };
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let state = unsafe { &mut *ptr };

    match msg {
        WM_COPYDATA => {
            let cds = unsafe { &*(lparam.0 as *const COPYDATASTRUCT) };
            if cds.dwData == WM_COPYDATA_SINGLE_INSTANCE {
                restore_and_focus_window(get_main_hwnd());
                state.sink.emit("window-activated", serde_json::Value::Null);
                return LRESULT(1);
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            if wparam.0 as i32 == HOTKEY_ID {
                state.gate.observe(Edge::Pressed);
                if state.gate.observe(Edge::Released) {
                    state
                        .sink
                        .emit(SHORTCUT_EVENT_NAME, serde_json::Value::Null);
                }
            }
            LRESULT(0)
        }
        WM_APP_TRAY => {
            let ev = (lparam.0 as u32) & 0xFFFF;
            if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                restore_and_focus_window(get_main_hwnd());
                state.sink.emit("window-activated", serde_json::Value::Null);
            } else if ev == WM_RBUTTONUP || ev == WM_CONTEXTMENU {
                show_tray_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            match id {
                IDM_TRAY_SHOW => {
                    restore_and_focus_window(get_main_hwnd());
                    state.sink.emit("window-activated", serde_json::Value::Null);
                }
                IDM_TRAY_CAPTURE => {
                    restore_and_focus_window(get_main_hwnd());
                    state.sink.emit("tray-open-capture", serde_json::Value::Null);
                }
                IDM_TRAY_TOGGLE_RECORD => {
                    state
                        .sink
                        .emit(SHORTCUT_EVENT_NAME, serde_json::Value::Null);
                }
                IDM_TRAY_QUIT => {
                    crate::sidecar_asr::shutdown_sidecar();
                    state.sink.emit("tray-quit", serde_json::Value::Null);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_APP_EXEC => {
            let pending = {
                let mut guard = state.queue.lock().unwrap_or_else(|e| e.into_inner());
                std::mem::take(&mut *guard)
            };
            for cmd in pending {
                match cmd {
                    ShellCmd::ShortcutSet {
                        enabled,
                        accelerator,
                        reply,
                    } => {
                        let mut backend = WinHotkeyBackend {
                            hwnd,
                            registered: state.registry.active().map(str::to_owned),
                        };
                        let res = record_shortcut::apply(
                            &state.registry,
                            &mut backend,
                            enabled,
                            accelerator.as_deref(),
                        )
                        .map(|outcome| {
                            state.registry = outcome.registry;
                            let st = state.registry.status();
                            ShortcutStatusResult {
                                enabled: st.enabled,
                                accelerator: st.accelerator,
                                warning: outcome.warning,
                            }
                        })
                        .map_err(|e| e.to_string());
                        let _ = reply.send(res);
                    }
                    ShellCmd::ShortcutStatus { reply } => {
                        let _ = reply.send(state.registry.status());
                    }
                    ShellCmd::Shutdown => {
                        unsafe {
                            let _ = DestroyWindow(hwnd);
                        }
                        return LRESULT(0);
                    }
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn accelerator_to_win32(raw: &str) -> Result<(HOT_KEY_MODIFIERS, u32), String> {
    let parsed = record_shortcut::parse_accelerator(raw).map_err(|e| e.to_string())?;
    let parts: Vec<&str> = parsed.as_str().split('+').collect();
    if parts.len() < 2 {
        return Err("invalid shortcut".into());
    }
    let mut mods = HOT_KEY_MODIFIERS(0);
    for m in &parts[..parts.len() - 1] {
        match *m {
            "Ctrl" => mods |= MOD_CONTROL,
            "Alt" => mods |= MOD_ALT,
            "Shift" => mods |= MOD_SHIFT,
            "Super" => mods |= MOD_WIN,
            other => return Err(format!("unsupported modifier: {other}")),
        }
    }
    let key = parts[parts.len() - 1];
    let vk = key_name_to_vk(key)?;
    Ok((mods, vk))
}

fn key_name_to_vk(key: &str) -> Result<u32, String> {
    if key.len() == 1 {
        let ch = key.bytes().next().unwrap();
        if ch.is_ascii_uppercase() || ch.is_ascii_digit() {
            return Ok(u32::from(ch));
        }
    }
    if let Some(num_str) = key.strip_prefix('F') {
        if let Ok(n) = num_str.parse::<u32>() {
            if (1..=24).contains(&n) {
                return Ok(0x70 + (n - 1));
            }
        }
    }
    match key {
        "Space" => Ok(0x20),
        "Enter" | "Return" => Ok(0x0D),
        "Tab" => Ok(0x09),
        "Escape" | "Esc" => Ok(0x1B),
        "Backspace" => Ok(0x08),
        "Insert" => Ok(0x2D),
        "Delete" | "Del" => Ok(0x2E),
        "Home" => Ok(0x24),
        "End" => Ok(0x23),
        "Pageup" => Ok(0x21),
        "Pagedown" => Ok(0x22),
        "Up" | "Arrowup" => Ok(0x26),
        "Down" | "Arrowdown" => Ok(0x28),
        "Left" | "Arrowleft" => Ok(0x25),
        "Right" | "Arrowright" => Ok(0x27),
        "Minus" | "-" => Ok(0xBD),
        "Equal" | "=" => Ok(0xBB),
        "Comma" | "," => Ok(0xBC),
        "Period" | "." => Ok(0xBE),
        "Slash" | "/" => Ok(0xBF),
        "Backquote" | "`" => Ok(0xC0),
        "Backslash" | "\\" => Ok(0xDC),
        "Semicolon" | ";" => Ok(0xBA),
        other => Err(format!("unsupported shortcut key: {other}")),
    }
}

// ---- Native COM file dialogs & shell actions ----

fn run_on_sta<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    thread::Builder::new()
        .name("voxsten-com-sta".into())
        .spawn(move || {
            let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            let should_uninit = hr == S_OK || hr == S_FALSE;
            if hr.is_err() && hr != RPC_E_CHANGED_MODE {
                return Err(format!("CoInitializeEx failed: {hr:?}"));
            }
            let res = f();
            if should_uninit {
                unsafe { CoUninitialize() };
            }
            res
        })
        .map_err(|e| format!("Failed to spawn COM STA thread: {e}"))?
        .join()
        .map_err(|_| "COM STA thread panicked".to_owned())?
}

unsafe fn pwstr_to_string_and_free(pwstr: PWSTR) -> Result<String, String> {
    if pwstr.is_null() {
        return Err("Null path returned by Windows dialog".into());
    }
    let mut len = 0usize;
    unsafe {
        while *pwstr.0.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(pwstr.0, len);
        let decoded = String::from_utf16(slice).map_err(|e| format!("Invalid UTF-16 path: {e}"));
        CoTaskMemFree(Some(pwstr.0.cast()));
        decoded
    }
}

fn is_dialog_cancelled(err: &windows::core::Error) -> bool {
    err.code() == windows::core::HRESULT::from_win32(ERROR_CANCELLED.0)
}

pub fn pick_media_files(owner_hwnd: isize) -> Result<Vec<String>, String> {
    run_on_sta(move || unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)
            .map_err(|e| format!("FileOpenDialog unavailable: {e}"))?;
        let mut opts = dialog.GetOptions().unwrap_or_default();
        opts |= FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST;
        dialog
            .SetOptions(opts)
            .map_err(|e| format!("SetOptions failed: {e}"))?;

        let name1 = HSTRING::from("Аудио и видео");
        let spec1 = HSTRING::from("*.wav;*.mp3;*.ogg;*.flac;*.m4a;*.webm;*.mp4;*.mkv;*.mov;*.aac;*.opus");
        let name2 = HSTRING::from("Все файлы");
        let spec2 = HSTRING::from("*.*");
        let filters = [
            COMDLG_FILTERSPEC {
                pszName: PCWSTR(name1.as_ptr()),
                pszSpec: PCWSTR(spec1.as_ptr()),
            },
            COMDLG_FILTERSPEC {
                pszName: PCWSTR(name2.as_ptr()),
                pszSpec: PCWSTR(spec2.as_ptr()),
            },
        ];
        let _ = dialog.SetFileTypes(&filters);

        let owner = (owner_hwnd != 0).then(|| HWND(owner_hwnd as *mut _));
        if let Err(err) = dialog.Show(owner) {
            if is_dialog_cancelled(&err) {
                return Ok(Vec::new());
            }
            return Err(format!("Dialog failed: {err}"));
        }

        let items = dialog
            .GetResults()
            .map_err(|e| format!("GetResults failed: {e}"))?;
        let count = items
            .GetCount()
            .map_err(|e| format!("GetCount failed: {e}"))?;
        let mut paths = Vec::with_capacity(count as usize);
        for i in 0..count {
            let item = items
                .GetItemAt(i)
                .map_err(|e| format!("GetItemAt failed: {e}"))?;
            let pwstr = item
                .GetDisplayName(SIGDN_FILESYSPATH)
                .map_err(|e| format!("GetDisplayName failed: {e}"))?;
            paths.push(pwstr_to_string_and_free(pwstr)?);
        }
        Ok(paths)
    })
}

pub fn pick_gguf_file(owner_hwnd: isize) -> Result<Option<String>, String> {
    run_on_sta(move || unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)
            .map_err(|e| format!("FileOpenDialog unavailable: {e}"))?;
        let mut opts = dialog.GetOptions().unwrap_or_default();
        opts |= FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST;
        dialog
            .SetOptions(opts)
            .map_err(|e| format!("SetOptions failed: {e}"))?;

        let name1 = HSTRING::from("Модели GGUF");
        let spec1 = HSTRING::from("*.gguf");
        let name2 = HSTRING::from("Все файлы");
        let spec2 = HSTRING::from("*.*");
        let filters = [
            COMDLG_FILTERSPEC {
                pszName: PCWSTR(name1.as_ptr()),
                pszSpec: PCWSTR(spec1.as_ptr()),
            },
            COMDLG_FILTERSPEC {
                pszName: PCWSTR(name2.as_ptr()),
                pszSpec: PCWSTR(spec2.as_ptr()),
            },
        ];
        let _ = dialog.SetFileTypes(&filters);

        let owner = (owner_hwnd != 0).then(|| HWND(owner_hwnd as *mut _));
        if let Err(err) = dialog.Show(owner) {
            if is_dialog_cancelled(&err) {
                return Ok(None);
            }
            return Err(format!("Dialog failed: {err}"));
        }

        let item = dialog
            .GetResult()
            .map_err(|e| format!("GetResult failed: {e}"))?;
        let pwstr = item
            .GetDisplayName(SIGDN_FILESYSPATH)
            .map_err(|e| format!("GetDisplayName failed: {e}"))?;
        Ok(Some(pwstr_to_string_and_free(pwstr)?))
    })
}

pub fn save_file_dialog(
    owner_hwnd: isize,
    default_name: &str,
    filters: &[(String, Vec<String>)],
) -> Result<Option<String>, String> {
    let default_name = default_name.to_owned();
    let filters = filters.to_vec();
    run_on_sta(move || unsafe {
        let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL)
            .map_err(|e| format!("FileSaveDialog unavailable: {e}"))?;
        let mut opts = dialog.GetOptions().unwrap_or_default();
        opts |= FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT | FOS_PATHMUSTEXIST;
        dialog
            .SetOptions(opts)
            .map_err(|e| format!("SetOptions failed: {e}"))?;

        if !default_name.is_empty() {
            let def = HSTRING::from(&default_name);
            let _ = dialog.SetFileName(&def);
        }

        let mut owned_pairs: Vec<(HSTRING, HSTRING)> = Vec::with_capacity(filters.len());
        for (label, exts) in &filters {
            let pattern = if exts.is_empty() {
                "*.*".to_owned()
            } else {
                exts.iter()
                    .map(|ext| format!("*.{}", ext.trim_start_matches('.')))
                    .collect::<Vec<_>>()
                    .join(";")
            };
            owned_pairs.push((HSTRING::from(label), HSTRING::from(pattern)));
        }
        if !owned_pairs.is_empty() {
            let specs: Vec<COMDLG_FILTERSPEC> = owned_pairs
                .iter()
                .map(|(name, spec)| COMDLG_FILTERSPEC {
                    pszName: PCWSTR(name.as_ptr()),
                    pszSpec: PCWSTR(spec.as_ptr()),
                })
                .collect();
            let _ = dialog.SetFileTypes(&specs);
            if let Some((_, exts)) = filters.first() {
                if let Some(first_ext) = exts.first() {
                    let ext_h = HSTRING::from(first_ext.trim_start_matches('.'));
                    let _ = dialog.SetDefaultExtension(&ext_h);
                }
            }
        }

        let owner = (owner_hwnd != 0).then(|| HWND(owner_hwnd as *mut _));
        if let Err(err) = dialog.Show(owner) {
            if is_dialog_cancelled(&err) {
                return Ok(None);
            }
            return Err(format!("Dialog failed: {err}"));
        }

        let item = dialog
            .GetResult()
            .map_err(|e| format!("GetResult failed: {e}"))?;
        let pwstr = item
            .GetDisplayName(SIGDN_FILESYSPATH)
            .map_err(|e| format!("GetDisplayName failed: {e}"))?;
        Ok(Some(pwstr_to_string_and_free(pwstr)?))
    })
}

pub fn reveal_in_explorer(path: &str) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Путь для открытия пуст".into());
    }
    let target = Path::new(trimmed);
    if !target.exists() {
        return Err(format!("Файл или папка не найдены: {}", target.display()));
    }
    let owned = target.to_string_lossy().into_owned();
    run_on_sta(move || unsafe {
        let h_path = HSTRING::from(&owned);
        let pidl = ILCreateFromPathW(&h_path);
        if pidl.is_null() {
            let status = std::process::Command::new("explorer.exe")
                .arg(format!("/select,{owned}"))
                .status()
                .map_err(|e| format!("Не удалось открыть Проводник: {e}"))?;
            if !status.success() {
                return Err("Не удалось открыть Проводник".into());
            }
            return Ok(());
        }
        let hr = SHOpenFolderAndSelectItems(pidl, None, 0);
        ILFree(Some(pidl));
        hr.map_err(|e| format!("SHOpenFolderAndSelectItems failed: {e}"))
    })
}

pub fn validate_external_https_url(raw: &str) -> Result<url::Url, String> {
    let trimmed = raw.trim();
    let parsed = url::Url::parse(trimmed).map_err(|_| "Некорректный URL".to_owned())?;
    if parsed.scheme() != "https" {
        return Err("Разрешены только https:// ссылки".into());
    }
    if parsed.host_str().is_none_or(|h| h.is_empty()) {
        return Err("URL не содержит хост".into());
    }
    Ok(parsed)
}

pub fn open_external_url(url: &str) -> Result<(), String> {
    let parsed = validate_external_https_url(url)?;
    let h_url = HSTRING::from(parsed.as_str());
    let res = unsafe { ShellExecuteW(None, w!("open"), &h_url, None, None, SW_SHOWNORMAL) };
    if (res.0 as isize) <= 32 {
        return Err("Не удалось открыть ссылку в браузере".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn single_instance_names_match_tauri_and_isolated_hash() {
        let standard = ResolvedProfile {
            profile_id: "software.nzds.voxsten".into(),
            data_dir: PathBuf::from(r"C:\Users\u\AppData\Roaming\software.nzds.voxsten"),
            local_data_dir: PathBuf::from(r"C:\Users\u\AppData\Local\software.nzds.voxsten"),
            models_dir: PathBuf::from(r"C:\Users\u\AppData\Roaming\software.nzds.voxsten\models"),
            logs_dir: PathBuf::from(r"C:\Users\u\AppData\Local\software.nzds.voxsten\logs"),
            cache_dir: PathBuf::from(r"C:\Users\u\AppData\Local\software.nzds.voxsten\caches"),
            is_previous_profile: false,
            isolated: false,
        };
        let names = single_instance_names(&standard);
        assert_eq!(names.mutex_name, "software.nzds.voxsten-sim");
        assert_eq!(names.class_name, "software.nzds.voxsten-sic");
        assert_eq!(names.window_name, "software.nzds.voxsten-siw");

        let isolated = ResolvedProfile {
            isolated: true,
            ..standard
        };
        let iso_names = single_instance_names(&isolated);
        assert!(iso_names.mutex_name.starts_with("voxsten-isolated-"));
        assert!(iso_names.mutex_name.ends_with("-sim"));
        assert!(iso_names.class_name.ends_with("-sic"));
        assert!(iso_names.window_name.ends_with("-siw"));
    }

    #[test]
    fn writer_lock_is_exclusive_across_open_handles() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("voxsten-wlock-{}-{nanos}", std::process::id()));
        let first = WriterLock::acquire(&dir).unwrap();
        assert!(first.path().exists());
        assert!(WriterLock::acquire(&dir).is_err());
        drop(first);
        let second = WriterLock::acquire(&dir).unwrap();
        drop(second);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_external_url_rejects_non_https_schemes() {
        for bad in [
            "http://example.com",
            "file:///C:/Windows/win.ini",
            "javascript:alert(1)",
            "not-a-url",
            "https://",
        ] {
            assert!(validate_external_https_url(bad).is_err(), "{bad} must fail");
        }
        assert!(validate_external_https_url("https://github.com/nzds/voxsten").is_ok());
    }

    #[test]
    fn accelerator_maps_to_win32_modifiers_and_vk() {
        let (mods, vk) = accelerator_to_win32("shift+ctrl+r").unwrap();
        assert_eq!(mods, MOD_CONTROL | MOD_SHIFT);
        assert_eq!(vk, u32::from(b'R'));
        let (mods2, vk2) = accelerator_to_win32("ctrl+alt+space").unwrap();
        assert_eq!(mods2, MOD_CONTROL | MOD_ALT);
        assert_eq!(vk2, 0x20);
        assert!(accelerator_to_win32("ctrl+unknownkey99").is_err());
    }
}
