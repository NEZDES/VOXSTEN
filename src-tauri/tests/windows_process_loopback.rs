#![cfg(windows)]

use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gigaam_desktop_lib::live::{ArchiveFormat, LiveCapture, LiveSource, platform};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

struct Player(Child);
impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

// Standalone synthetic audio only; no microphone or user recordings.
const PLAY: &str = r#"
import io, sys, time, wave, winsound, struct, math
from pathlib import Path
f = int(sys.argv[1]); marker = Path(sys.argv[2])
b = io.BytesIO()
with wave.open(b, 'wb') as w:
    w.setparams((1,2,48000,0,'NONE',''))
    w.writeframes(b''.join(struct.pack('<h', int(2500 * math.sin(2*math.pi*f*i/48000))) for i in range(72000)))
end = time.monotonic() + 10
while not marker.exists():
    if time.monotonic() >= end: sys.exit(2)
    time.sleep(0.02)
winsound.PlaySound(b.getvalue(), winsound.SND_MEMORY)
marker.with_name(str(f)).touch()
time.sleep(3)
"#;

fn tone_strength(samples: &[f32], hz: f64) -> f64 {
    let rad = 2. * std::f64::consts::PI * hz / 48_000.;
    let (re, im) = samples
        .iter()
        .enumerate()
        .fold((0., 0.), |(re, im), (i, value)| {
            let (sin, cos) = (i as f64 * rad).sin_cos();
            (re + cos * f64::from(*value), im + sin * f64::from(*value))
        });
    re.hypot(im) * 2. / samples.len().max(1) as f64
}

#[test]
#[ignore = "requires an interactive Windows audio endpoint and Python with winsound; plays two quiet synthetic tones"]
fn selected_process_tree_excludes_other_player_and_stops_on_exit() {
    let python = std::env::var_os("GIGAAM_SMOKE_PYTHON")
        .expect("set GIGAAM_SMOKE_PYTHON to the native Python executable");
    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let directory = Scratch(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("loopback-smoke-{}", std::process::id())),
    );
    std::fs::create_dir_all(&directory.0).unwrap();
    let marker = directory.0.join("play");
    let spawn = |hz: &str| {
        Player(
            Command::new(&python)
                .arg("-c")
                .arg(PLAY)
                .arg(hz)
                .arg(&marker)
                .spawn()
                .unwrap(),
        )
    };
    let mut target = spawn("440");
    let mut other = spawn("997");
    let pid = Pid::from_u32(target.0.id());
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    let process = system.process(pid).expect("player available");
    let mut capture = LiveCapture::new(
        "process-isolation".into(),
        0,
        LiveSource::Application,
        None,
        false,
        ArchiveFormat::Wav,
        1.,
        directory.0.clone(),
        None,
    );
    capture.target_application = Some(serde_json::from_value(serde_json::json!({"pid":pid.as_u32(), "started":process.start_time(), "exe":process.exe().unwrap()})).unwrap());
    capture.initialize_paths().unwrap();
    let capture = Arc::new(Mutex::new(capture));
    let handle = platform::start(capture.clone()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let state = capture.lock().unwrap();
        assert!(state.error.is_none(), "{:?}", state.error);
        if state.system_capture_state == "capturing" {
            break;
        }
        assert!(Instant::now() < deadline, "render loopback not ready");
        drop(state);
        std::thread::sleep(Duration::from_millis(30));
    }
    std::fs::write(&marker, []).unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    while !marker.with_file_name("440").exists() || !marker.with_file_name("997").exists() {
        assert!(
            target.0.try_wait().unwrap().is_none(),
            "selected renderer exited before playback completed"
        );
        assert!(
            other.0.try_wait().unwrap().is_none(),
            "excluded renderer exited before playback completed"
        );
        assert!(
            Instant::now() < deadline,
            "both renderers must finish playback"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    {
        let state = capture.lock().unwrap();
        let yes = tone_strength(&state.system, 440.);
        let no = tone_strength(&state.system, 997.);
        eprintln!(
            "frames={} selected_440={yes:.6} excluded_997={no:.6}",
            state.system.len()
        );
        assert!(state.error.is_none(), "{:?}", state.error);
        assert!(
            yes > 0.002 && no < yes * 0.1,
            "selected or excluded tone out of bounds"
        );
        assert!(state.microphone.is_empty());
    }
    target.0.kill().unwrap();
    target.0.wait().unwrap();
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let state = capture.lock().unwrap();
        if state.system_capture_state == "stopped" && state.error.is_some() {
            break;
        }
        assert!(Instant::now() < deadline, "target death not reported");
        drop(state);
        std::thread::sleep(Duration::from_millis(40));
    }
    handle.stop();
}
