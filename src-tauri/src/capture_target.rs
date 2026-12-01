use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CaptureIdentity {
    pub pid: u32,
    pub started: u64,
    pub exe: String,
}

#[derive(Serialize)]
pub struct CaptureApp {
    #[serde(flatten)]
    identity: CaptureIdentity,
    name: String,
    window_title: Option<String>,
    has_window: bool,
    audio_active: bool,
    is_browser: bool,
    is_system: bool,
    warning: Option<String>,
}

impl CaptureIdentity {
    #[cfg(any(windows, test))]
    fn matches(&self, started: u64, exe: &str) -> bool {
        self.started == started && !exe.is_empty() && self.exe.eq_ignore_ascii_case(exe)
    }
}

pub(crate) fn is_browser_exe(name_or_exe: &str) -> bool {
    let lower = name_or_exe
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(name_or_exe)
        .to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "chrome.exe"
            | "msedge.exe"
            | "brave.exe"
            | "firefox.exe"
            | "opera.exe"
            | "vivaldi.exe"
            | "yandex.exe"
            | "browser.exe"
            | "arc.exe"
            | "thorium.exe"
            | "waterfox.exe"
            | "chromium.exe"
    )
}

#[cfg(windows)]
fn is_background_system_process(name: &str, exe: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let exe_lower = exe.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "svchost.exe"
            | "conhost.exe"
            | "runtimebroker.exe"
            | "dwm.exe"
            | "sihost.exe"
            | "taskhostw.exe"
            | "ctfmon.exe"
            | "fontdrvhost.exe"
            | "spoolsv.exe"
            | "searchhost.exe"
            | "startmenuexperiencehost.exe"
            | "shellexperiencehost.exe"
            | "textinputhost.exe"
            | "audiodg.exe"
            | "dllhost.exe"
            | "lsass.exe"
            | "services.exe"
            | "wininit.exe"
            | "winlogon.exe"
            | "smss.exe"
            | "csrss.exe"
            | "dashost.exe"
            | "backgroundtaskhost.exe"
            | "applicationframehost.exe"
            | "wmiprvse.exe"
            | "smartscreen.exe"
            | "securityhealthservice.exe"
    ) || exe_lower.contains(r"\windows\system32\")
        || exe_lower.contains(r"\windows\systemapps\")
}

#[cfg(windows)]
fn visible_window_titles() -> std::collections::HashMap<u32, String> {
    use std::collections::HashMap;
    use windows::core::BOOL;
    use windows::Win32::{
        Foundation::{HWND, LPARAM},
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
            IsWindowVisible,
        },
    };

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 {
                return BOOL(1);
            }
            let mut buf = vec![0u16; (len as usize) + 1];
            let copied = GetWindowTextW(hwnd, &mut buf);
            if copied > 0 {
                let title = String::from_utf16_lossy(&buf[..copied as usize])
                    .trim()
                    .to_string();
                if !title.is_empty() {
                    let map = &mut *(lparam.0 as *mut HashMap<u32, String>);
                    map.entry(pid).or_insert(title);
                }
            }
            BOOL(1)
        }
    }

    let mut map: HashMap<u32, String> = HashMap::new();
    let ptr = (&mut map as *mut HashMap<u32, String>) as isize;
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(ptr));
    }
    map
}

#[cfg(windows)]
fn active_audio_pids() -> std::collections::HashSet<u32> {
    use std::collections::HashSet;
    use windows::Win32::{
        Media::Audio::{
            AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2,
            IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender,
        },
        System::Com::{
            CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
        },
    };
    use windows::core::Interface;

    let mut pids = HashSet::new();
    unsafe {
        let co_hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let should_uninit = co_hr.is_ok();
        let res: windows::core::Result<()> = (|| {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            let count = sessions.GetCount()?;
            for i in 0..count {
                if let Ok(ctrl) = sessions.GetSession(i) {
                    if let Ok(state) = ctrl.GetState() {
                        if state == AudioSessionStateActive {
                            if let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() {
                                if let Ok(pid) = ctrl2.GetProcessId() {
                                    if pid > 4 {
                                        pids.insert(pid);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Ok(())
        })();
        let _ = res;
        if should_uninit {
            CoUninitialize();
        }
    }
    pids
}

#[cfg(windows)]
pub fn applications() -> Result<Vec<CaptureApp>> {
    use std::collections::HashMap;
    use sysinfo::{ProcessRefreshKind, RefreshKind, System, UpdateKind};

    let system = System::new_with_specifics(
        RefreshKind::nothing()
            .with_processes(ProcessRefreshKind::nothing().with_exe(UpdateKind::Always)),
    );
    let own_pid = std::process::id();
    let window_titles = visible_window_titles();
    let raw_audio_pids = active_audio_pids();

    let rows = system
        .processes()
        .values()
        .filter_map(|process| {
            let pid = process.pid().as_u32();
            let exe = process.exe()?.to_string_lossy().into_owned();
            if pid == own_pid || pid <= 4 || exe.is_empty() {
                return None;
            }
            let identity = CaptureIdentity {
                pid,
                exe,
                started: process.start_time(),
            };
            Some((
                identity,
                process.parent().map(|p| p.as_u32()),
                process.name().to_string_lossy().into_owned(),
            ))
        })
        .collect::<Vec<_>>();

    let tree = rows
        .iter()
        .map(|(id, parent, _)| (id.pid, *parent, id.started, id.exe.as_str()))
        .collect::<Vec<_>>();

    let mut pid_to_idx = HashMap::with_capacity(rows.len());
    for (idx, (id, _, _)) in rows.iter().enumerate() {
        pid_to_idx.insert(id.pid, idx);
    }

    let mut root_windows: HashMap<usize, String> = HashMap::new();
    for (pid, title) in &window_titles {
        if let Some(&idx) = pid_to_idx.get(pid) {
            let r = root_index(&tree, idx);
            root_windows.entry(r).or_insert_with(|| title.clone());
        }
    }

    let mut root_audio = std::collections::HashSet::new();
    for pid in &raw_audio_pids {
        if let Some(&idx) = pid_to_idx.get(pid) {
            root_audio.insert(root_index(&tree, idx));
        }
    }

    let mut apps = rows
        .iter()
        .enumerate()
        .filter(|(i, _)| root_index(&tree, *i) == *i)
        .map(|(i, (identity, _, name))| {
            let window_title = root_windows.get(&i).cloned();
            let has_window = window_title.is_some();
            let audio_active = root_audio.contains(&i);
            let is_browser = is_browser_exe(&identity.exe);
            let is_system = is_background_system_process(name, &identity.exe);
            let warning = is_browser.then(|| {
                "Браузер: WASAPI Process Loopback захватывает весь звук дерева процесса (все вкладки этого браузера).".to_string()
            });
            CaptureApp {
                identity: identity.clone(),
                name: name.clone(),
                window_title,
                has_window,
                audio_active,
                is_browser,
                is_system,
                warning,
            }
        })
        .collect::<Vec<_>>();

    apps.sort_by_key(|app| {
        (
            !app.audio_active,
            !app.has_window,
            app.is_system,
            app.name.to_ascii_lowercase(),
            app.identity.pid,
        )
    });
    Ok(apps)
}

#[cfg(not(windows))]
pub fn applications() -> Result<Vec<CaptureApp>> {
    bail!("Application capture requires Windows")
}

#[cfg(windows)]
pub fn verify(identity: &CaptureIdentity) -> Result<()> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    if identity.pid <= 4
        || identity.pid == std::process::id()
        || identity.started == 0
        || identity.exe.is_empty()
    {
        bail!("Invalid application capture target");
    }
    let mut system = System::new();
    let pid = Pid::from_u32(identity.pid);
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    if system.process(pid).is_some_and(|process| {
        process
            .exe()
            .is_some_and(|exe| identity.matches(process.start_time(), &exe.to_string_lossy()))
    }) {
        Ok(())
    } else {
        bail!(
            "Selected application exited or restarted (PID {}); refresh the application list",
            identity.pid
        )
    }
}

#[cfg(not(windows))]
pub fn verify(_: &CaptureIdentity) -> Result<()> {
    bail!("Application capture requires Windows")
}

#[cfg(test)]
#[test]
fn identity_requires_real_executable_and_matching_start_time() {
    let target = CaptureIdentity {
        pid: 42,
        started: 100,
        exe: r"D:\Apps\AyuGram.exe".into(),
    };
    assert!(target.matches(100, r"d:\apps\AYUGRAM.EXE"));
    assert!(!target.matches(101, r"D:\Apps\AyuGram.exe"));
    assert!(!target.matches(100, r"D:\Other\AyuGram.exe"));
    assert!(!target.matches(100, ""));
}

type ProcessRow<'a> = (u32, Option<u32>, u64, &'a str);

pub(crate) fn root_index(processes: &[ProcessRow<'_>], selected: usize) -> usize {
    let mut current = selected;
    for _ in 0..processes.len() {
        let (_, parent, started, exe) = processes[current];
        let Some(parent) = parent else {
            return current;
        };
        let Some(index) = processes
            .iter()
            .position(|&(pid, _, parent_started, parent_exe)| {
                pid == parent && parent_started <= started && exe.eq_ignore_ascii_case(parent_exe)
            })
        else {
            return current;
        };
        current = index;
    }
    // A snapshot with a cycle is not a basis for changing the target.
    selected
}

#[cfg(test)]
mod tests {
    use super::root_index;

    #[test]
    fn chromium_helper_resolves_to_oldest_same_executable_ancestor() {
        let processes = [
            (2, None, 1, r"C:\Shell\explorer.exe"),
            (10, Some(2), 9, r"D:\Brave\brave.exe"),
            (12, Some(10), 11, r"D:\Brave\brave.exe"),
            (14, Some(12), 14, r"d:\brave\BRAVE.EXE"),
            (22, Some(2), 6, r"D:\Brave\brave.exe"),
        ];
        assert_eq!(root_index(&processes, 3), 1);
        assert_eq!(root_index(&processes, 4), 4);
    }

    #[test]
    fn reused_parent_pid_does_not_retarget_capture() {
        let processes = [
            (10, Some(2), 9, r"D:\AyuGram\AyuGram.exe"),
            (2, None, 20, r"D:\AyuGram\AyuGram.exe"),
        ];
        assert_eq!(root_index(&processes, 0), 0);
    }

    #[test]
    fn incomplete_or_cyclic_parent_data_does_not_hang_or_cross_executables() {
        let processes = [
            (10, Some(20), 42, r"D:\AyuGram\AyuGram.exe"),
            (20, Some(10), 42, r"D:\AyuGram\AyuGram.exe"),
            (30, Some(10), 45, r"D:\Other\AyuGram.exe"),
            (40, Some(0), 45, r"D:\AyuGram\AyuGram.exe"),
        ];
        assert_eq!(root_index(&processes, 0), 0);
        assert_eq!(root_index(&processes, 2), 2);
        assert_eq!(root_index(&processes, 3), 3);
    }
}
