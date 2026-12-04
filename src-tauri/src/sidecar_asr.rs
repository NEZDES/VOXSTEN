use std::{
    collections::VecDeque,
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    sync::{atomic::AtomicU64, atomic::Ordering, mpsc, Arc, Mutex, OnceLock},
    thread,
    time::{Duration, Instant},
};

use anyhow::{anyhow, bail, Context, Result};
use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::{
    domain::{SegmentState, SourceTrack, TranscriptSegment},
    gpu_runtime::{DeviceConfig, DeviceMode, PreferredGpuProvider},
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const WORKER_PY: &str = r#"import argparse
import os
import time
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

TOKEN = None

# STATE_LOCK guards LOADED and FLAGS and is only ever held for short in-memory
# critical sections -- never across a model load, an inference or any socket
# write. INFER_LOCK serializes load+recognize so a model can never be mutated
# while it is in use and only one inference touches the ONNX session at a time.
STATE_LOCK = threading.Lock()
INFER_LOCK = threading.Lock()

LOADED = {"key": None, "model": None, "provider": None}
FLAGS = {"busy": False, "pending_unload": False, "shutting_down": False}


def clear_loaded_locked():
    LOADED["key"] = None
    LOADED["model"] = None
    LOADED["provider"] = None


def pick_providers(mode: str, preferred: str, cuda_dir: str):
    if cuda_dir and os.path.isdir(cuda_dir):
        os.environ["PATH"] = cuda_dir + os.pathsep + os.environ.get("PATH", "")
        if hasattr(os, "add_dll_directory"):
            try:
                os.add_dll_directory(cuda_dir)
            except Exception:
                pass

    import onnxruntime as ort
    avail = ort.get_available_providers()
    if mode == "cpu_only":
        return ["CPUExecutionProvider"], avail

    ordered = []
    if preferred == "cuda":
        ordered = ["CUDAExecutionProvider"]
    elif preferred == "direct_ml":
        ordered = ["DmlExecutionProvider"]
    else:
        ordered = ["CUDAExecutionProvider", "DmlExecutionProvider"]

    chosen = [p for p in ordered if p in avail]
    if not chosen and mode == "gpu_only":
        raise RuntimeError(f"Нет доступного GPU провайдера в sidecar (доступны: {avail})")
    if mode != "gpu_only" and "CPUExecutionProvider" not in chosen:
        chosen.append("CPUExecutionProvider")
    return chosen, avail


def load_onnx_asr_model(model_name: str, quant: str, model_dir: str, mode: str, preferred: str, cuda_dir: str):
    import onnx_asr
    providers, avail = pick_providers(mode, preferred, cuda_dir)
    key = (model_name, quant or "", model_dir or "", tuple(providers))
    with STATE_LOCK:
        if LOADED["key"] == key and LOADED["model"] is not None:
            return LOADED["model"], LOADED["provider"], 0
        # Drop the old session before loading the new one (caller holds
        # INFER_LOCK, so nothing is using it).
        clear_loaded_locked()
    t0 = time.perf_counter()
    kwargs = {"providers": providers}
    if quant:
        kwargs["quantization"] = quant
    local_dir = None
    if model_dir:
        # A non-empty model dir is ALWAYS offline-only: never fall back to the
        # network. A missing directory is a hard error, not a silent
        # local_dir=None that would trigger a network download.
        local_dir = model_dir
        if not os.path.isdir(model_dir):
            raise RuntimeError(
                "Каталог локальной модели onnx-asr не найден: "
                f"{model_dir}. Сетевая загрузка для локального каталога модели отключена."
            )
        # A local model directory must load fully offline and a missing
        # config.json silently switches onnx-asr to preprocessing v2.
        config_path = os.path.join(local_dir, "config.json")
        if not os.path.isfile(config_path):
            raise RuntimeError(
                "В каталоге локальной модели onnx-asr отсутствует config.json "
                f"({config_path}). Без него выбирается preprocessing v2 и результат "
                "будет неверным; переустановите модель, чтобы получить pinned config.json."
            )
        kwargs["path"] = local_dir

    try:
        model = onnx_asr.load_model(model_name, **kwargs)
    except Exception as exc:
        if local_dir:
            raise RuntimeError(
                f"Не удалось загрузить локальную модель onnx-asr из {local_dir}: {exc}. "
                "Сетевая загрузка для локального каталога модели отключена."
            ) from exc
        raise
    load_ms = int((time.perf_counter() - t0) * 1000)

    active_provider = providers[0] if providers else "CPUExecutionProvider"
    try:
        for attr in ("encoder", "model", "_model", "asr"):
            sub = getattr(model, attr, None)
            if sub is not None and hasattr(sub, "get_providers"):
                provs = sub.get_providers()
                if provs:
                    active_provider = provs[0]
                    break
    except Exception:
        pass

    with STATE_LOCK:
        LOADED["key"] = key
        LOADED["model"] = model
        LOADED["provider"] = active_provider
    return model, active_provider, load_ms


class Handler(BaseHTTPRequestHandler):
    def log_message(self, format, *args):
        return

    def _auth_ok(self):
        hdr = self.headers.get("Authorization", "")
        return hdr == f"Bearer {TOKEN}"

    def _send_json(self, code, payload):
        body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if not self._auth_ok():
            self._send_json(401, {"error": "unauthorized"})
            return
        if self.path == "/health":
            import onnxruntime as ort
            providers = ort.get_available_providers()
            with STATE_LOCK:
                payload = {
                    "ok": True,
                    "providers": providers,
                    "loaded_provider": LOADED["provider"],
                    "loaded": LOADED["model"] is not None,
                    "busy": FLAGS["busy"],
                    "shutting_down": FLAGS["shutting_down"],
                }
            # Never takes INFER_LOCK: /health must answer while a slow
            # recognize is running.
            self._send_json(200, payload)
            return
        self._send_json(404, {"error": "not found"})

    def do_POST(self):
        if not self._auth_ok():
            self._send_json(401, {"error": "unauthorized"})
            return
        length = int(self.headers.get("Content-Length", "0") or "0")
        raw = self.rfile.read(length) if length > 0 else b"{}"
        try:
            req = json.loads(raw.decode("utf-8"))
        except Exception as exc:
            self._send_json(400, {"error": str(exc)})
            return

        if self.path == "/unload":
            if INFER_LOCK.acquire(blocking=False):
                try:
                    with STATE_LOCK:
                        clear_loaded_locked()
                        FLAGS["pending_unload"] = False
                    payload = {"unloaded": True}
                finally:
                    INFER_LOCK.release()
            else:
                # Inference owns the model: never yank it out from under a
                # running recognize. Drop it as soon as that request finishes.
                with STATE_LOCK:
                    FLAGS["pending_unload"] = True
                payload = {"unloaded": False, "deferred": True, "busy": True}
            self._send_json(200, payload)
            return

        if self.path == "/shutdown":
            with STATE_LOCK:
                FLAGS["shutting_down"] = True
            self._send_json(200, {"shutting_down": True})
            try:
                self.wfile.flush()
            except Exception:
                pass
            # Give an in-flight inference up to 2s to finish instead of
            # tearing the interpreter down mid-recognize. The parent kills the
            # process if it is still busy after that.
            INFER_LOCK.acquire(timeout=2.0)
            os._exit(0)

        if self.path == "/transcribe":
            # Queue behind a running inference in this (per-connection) thread
            # so /health and /unload stay answerable.
            INFER_LOCK.acquire()
            try:
                with STATE_LOCK:
                    if FLAGS["shutting_down"]:
                        self._send_json(503, {"error": "sidecar is shutting down"})
                        return
                    FLAGS["busy"] = True
                try:
                    model_name = req["model_name"]
                    quant = req.get("quantization") or ""
                    model_dir = req.get("model_dir") or ""
                    audio_path = req["audio_path"]
                    mode = req.get("device_mode") or "auto"
                    preferred = req.get("preferred_gpu") or "auto"
                    cuda_dir = req.get("cuda_dir") or ""

                    model, active_provider, load_ms = load_onnx_asr_model(
                        model_name, quant, model_dir, mode, preferred, cuda_dir
                    )
                    t0 = time.perf_counter()
                    res = model.recognize(audio_path)
                    proc_ms = int((time.perf_counter() - t0) * 1000)

                    text = ""
                    if isinstance(res, str):
                        text = res
                    elif isinstance(res, dict):
                        text = res.get("text", "")
                    elif hasattr(res, "text"):
                        text = getattr(res, "text", "") or ""
                    else:
                        text = str(res)

                    self._send_json(200, {
                        "text": text.strip(),
                        "provider": active_provider,
                        "cold_load_ms": load_ms,
                        "process_ms": proc_ms,
                    })
                except Exception as exc:
                    self._send_json(500, {"error": str(exc)})
            finally:
                with STATE_LOCK:
                    FLAGS["busy"] = False
                    if FLAGS["pending_unload"]:
                        FLAGS["pending_unload"] = False
                        clear_loaded_locked()
                INFER_LOCK.release()
            return

        self._send_json(404, {"error": "not found"})


def main():
    global TOKEN
    parser = argparse.ArgumentParser()
    parser.add_argument("--port", type=int, default=0)
    parser.add_argument("--token", required=True)
    args = parser.parse_args()
    TOKEN = args.token
    # ThreadingHTTPServer: one thread per connection, so /health, /unload and
    # /shutdown stay answerable while /transcribe is blocked inside recognize.
    server = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    server.daemon_threads = True
    port = server.server_address[1]
    print(f"READY {port}", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()
"#;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SidecarStatus {
    pub installed: bool,
    pub running: bool,
    pub sidecar_dir: String,
    pub python_path: Option<String>,
    pub providers: Vec<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SidecarTranscribeResult {
    pub text: String,
    pub segments: Vec<TranscriptSegment>,
    pub provider: String,
    pub cold_load_ms: u64,
    pub process_ms: u64,
}

struct RunningSidecar {
    child: Child,
    port: u16,
    token: String,
    /// Monotonic id of this worker instance. Cancellation of a stale request
    /// must never kill a worker started after it.
    generation: u64,
    /// Ring buffer of the last stderr lines, drained continuously so the child
    /// never blocks on a full pipe; included in error messages.
    stderr_tail: Arc<Mutex<VecDeque<String>>>,
}

static SIDECAR_PROC: OnceLock<Mutex<Option<RunningSidecar>>> = OnceLock::new();
/// Bumped for every successfully started worker.
static SIDECAR_GENERATION: AtomicU64 = AtomicU64::new(0);
/// Serializes the slow start path (spawn + READY + first /health) and install,
/// so the process mutex is never held across that I/O.
static SIDECAR_START: OnceLock<Mutex<()>> = OnceLock::new();

const STDERR_TAIL_LINES: usize = 120;

#[derive(Debug, Deserialize)]
struct HealthResponse {
    #[serde(default)]
    ok: bool,
    #[serde(default)]
    providers: Vec<String>,
}

impl HealthResponse {
    /// A sidecar is only "running" when it answers 200 with `ok=true` and a
    /// non-empty provider list — a live OS process alone is not enough.
    fn is_ready(&self) -> bool {
        self.ok && !self.providers.is_empty()
    }
}

fn query_health(port: u16, token: &str, timeout: Duration) -> Result<HealthResponse> {
    let client = reqwest::blocking::Client::builder()
        .timeout(timeout)
        .build()
        .context("не удалось создать HTTP-клиент для sidecar health")?;
    let resp = client
        .get(format!("http://127.0.0.1:{port}/health"))
        .bearer_auth(token)
        .send()
        .context("sidecar health: запрос не выполнен")?;
    if !resp.status().is_success() {
        bail!("sidecar health вернул HTTP {}", resp.status());
    }
    resp.json::<HealthResponse>()
        .context("sidecar health: некорректный JSON-ответ")
}

fn push_tail(tail: &Arc<Mutex<VecDeque<String>>>, line: String) {
    let mut guard = tail.lock().unwrap_or_else(|error| error.into_inner());
    guard.push_back(line);
    while guard.len() > STDERR_TAIL_LINES {
        guard.pop_front();
    }
}

fn tail_text(tail: &Arc<Mutex<VecDeque<String>>>, max_lines: usize) -> String {
    let guard = tail.lock().unwrap_or_else(|error| error.into_inner());
    let mut lines: Vec<String> = guard.iter().rev().take(max_lines).cloned().collect();
    lines.reverse();
    lines.join("\n")
}

/// Formats drained sidecar stderr as a `; stderr:\n...` suffix for error
/// messages, or an empty string when the tail is empty.
fn stderr_suffix(tail: &str) -> String {
    if tail.is_empty() {
        String::new()
    } else {
        format!("; stderr:\n{tail}")
    }
}

fn sidecar_lock() -> &'static Mutex<Option<RunningSidecar>> {
    SIDECAR_PROC.get_or_init(|| Mutex::new(None))
}

/// Serializes the slow start path so two callers cannot spawn two workers, and
/// so the process mutex is never held across spawn/READY/health I/O.
fn sidecar_start_guard() -> &'static Mutex<()> {
    SIDECAR_START.get_or_init(|| Mutex::new(()))
}

/// `(port, token, generation)` of the tracked worker. The lock is held only for
/// this in-memory clone.
fn sidecar_handle() -> Option<(u16, String, u64)> {
    let guard = sidecar_lock().lock().unwrap_or_else(|e| e.into_inner());
    guard
        .as_ref()
        .map(|proc| (proc.port, proc.token.clone(), proc.generation))
}

/// Take the tracked worker out of the slot. With `Some(generation)` the worker
/// is removed only when it is still that exact instance, so a stale cancelled
/// request can never kill a worker started after it.
fn take_process(generation: Option<u64>) -> Option<RunningSidecar> {
    let mut guard = sidecar_lock().lock().unwrap_or_else(|e| e.into_inner());
    let matches = match guard.as_ref() {
        Some(proc) => generation.is_none_or(|expected| proc.generation == expected),
        None => false,
    };
    if matches {
        guard.take()
    } else {
        None
    }
}

fn stderr_tail_snapshot() -> String {
    let guard = sidecar_lock().lock().unwrap_or_else(|e| e.into_inner());
    guard
        .as_ref()
        .map(|proc| tail_text(&proc.stderr_tail, 40))
        .unwrap_or_default()
}

fn stop_child(proc: &mut RunningSidecar) {
    let _ = proc.child.kill();
    let _ = proc.child.wait();
}

/// Reuse the tracked worker only if its process is alive AND it answers a ready
/// `/health`. The health request runs outside the process mutex.
fn healthy_existing(timeout: Duration) -> Option<(u16, String, u64)> {
    let mut handle: Option<(u16, String, u64)> = None;
    let mut dead = false;
    {
        let mut guard = sidecar_lock().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(proc) = guard.as_mut() {
            match proc.child.try_wait() {
                // Dead or unqueryable: drop it, then let the caller restart.
                Ok(None) => handle = Some((proc.port, proc.token.clone(), proc.generation)),
                _ => dead = true,
            }
        }
        if dead {
            guard.take();
        }
    }
    let (port, token, generation) = handle?;
    query_health(port, &token, timeout)
        .ok()
        .filter(HealthResponse::is_ready)
        .map(|_| (port, token, generation))
}

/// Last `limit` characters of a process' combined stdout+stderr, for error
/// messages. Never panics on non-UTF8 output.
fn output_tail(output: &Output, limit: usize) -> String {
    let mut combined = String::new();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stdout.trim().is_empty() {
        combined.push_str(stdout.trim());
    }
    if !stderr.trim().is_empty() {
        if !combined.is_empty() {
            combined.push('\n');
        }
        combined.push_str(stderr.trim());
    }
    let count = combined.chars().count();
    if count > limit {
        return combined
            .chars()
            .rev()
            .take(limit)
            .collect::<Vec<char>>()
            .into_iter()
            .rev()
            .collect();
    }
    combined
}

pub fn sidecar_dir(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("onnx-asr-sidecar")
}

fn venv_python(dir: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        dir.join("venv").join("Scripts").join("python.exe")
    }
    #[cfg(not(windows))]
    {
        dir.join("venv").join("bin").join("python")
    }
}

struct PythonCandidate {
    program: String,
    /// Extra args inserted before `-m ...` (e.g. `-3.12` for the Windows `py` launcher).
    prefix: Vec<String>,
    version: String,
}

/// The version range the sidecar onnx-asr stack supports.
const PY_VERSION_CHECK: &str = "import sys\n(maj, mnr) = sys.version_info[:2]\nif not ((3, 10) <= (maj, mnr) <= (3, 13)):\n    sys.exit(3)\nsys.stdout.write('%d.%d.%d' % sys.version_info[:3])\n";

fn command_for(program: &str, prefix: &[String]) -> Command {
    let mut cmd = Command::new(program);
    cmd.args(prefix);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

fn find_system_python() -> Option<PythonCandidate> {
    let mut candidates: Vec<(String, Vec<String>)> = Vec::new();
    for program in [
        "python",
        "python3",
        "python3.13",
        "python3.12",
        "python3.11",
        "python3.10",
    ] {
        candidates.push((program.to_string(), Vec::new()));
    }
    for version in ["3.13", "3.12", "3.11", "3.10"] {
        candidates.push(("py".to_string(), vec![format!("-{version}")]));
    }
    for (program, prefix) in candidates {
        let mut cmd = command_for(&program, &prefix);
        cmd.args(["-c", PY_VERSION_CHECK]);
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !version.is_empty() {
                    return Some(PythonCandidate {
                        program,
                        prefix,
                        version,
                    });
                }
            }
        }
    }
    None
}

fn run_python(py: &Path, args: &[&str]) -> Result<Output> {
    let mut cmd = Command::new(py);
    cmd.args(args);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.output()
        .with_context(|| format!("не удалось запустить {}", py.display()))
}

fn venv_python_version_ok(py: &Path) -> bool {
    const CHECK: &str = "import sys\n(maj, mnr) = sys.version_info[:2]\nsys.exit(0 if ((3, 10) <= (maj, mnr) <= (3, 13)) else 3)\n";
    run_python(py, &["-c", CHECK])
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn venv_imports_ok(py: &Path) -> bool {
    run_python(py, &["-c", "import onnx_asr, onnxruntime"])
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn create_venv(sys: &PythonCandidate, venv_dir: &Path, py: &Path) -> Result<()> {
    if venv_dir.exists() {
        // Stop the managed sidecar before deleting the venv: on Windows a
        // running interpreter or a DLL loaded from the venv keeps the tree
        // locked, so a repair would fail with "file in use". shutdown_sidecar
        // kills and reaps the child so the directory can be removed.
        shutdown_sidecar();
        fs::remove_dir_all(venv_dir).with_context(|| {
            format!(
                "не удалось удалить несовместимый/повреждённый venv {}",
                venv_dir.display()
            )
        })?;
    }
    let mut cmd = command_for(&sys.program, &sys.prefix);
    cmd.args(["-m", "venv"]).arg(venv_dir);
    let out = cmd
        .output()
        .context("не удалось запустить python -m venv для onnx-asr")?;
    if !out.status.success() {
        bail!(
            "python -m venv завершился с ошибкой (Python {}):\n{}",
            sys.version,
            output_tail(&out, 800)
        );
    }
    if !py.is_file() {
        bail!(
            "после создания venv (Python {}) отсутствует python: {}",
            sys.version,
            py.display()
        );
    }
    Ok(())
}

fn pip_install(py: &Path) -> Result<()> {
    let mut pip = Command::new(py);
    pip.args([
        "-m",
        "pip",
        "install",
        "--upgrade",
        "--no-warn-script-location",
        "onnx-asr==0.12.0",
        "onnxruntime-directml==1.24.4",
        "soundfile",
    ]);
    #[cfg(windows)]
    pip.creation_flags(CREATE_NO_WINDOW);
    let out = pip
        .output()
        .context("ошибка запуска pip install onnx-asr")?;
    if !out.status.success() {
        bail!("не удалось установить onnx-asr:\n{}", output_tail(&out, 800));
    }
    Ok(())
}

/// Real import of both packages — the only trustworthy "installed" signal.
fn verify_imports(py: &Path) -> Result<()> {
    let out = run_python(py, &["-c", "import onnx_asr, onnxruntime; print('import-ok')"])
        .context("не удалось проверить импорт onnx-asr в venv")?;
    if !out.status.success() {
        bail!(
            "onnx-asr установлен, но import onnx_asr + onnxruntime не проходит:\n{}",
            output_tail(&out, 800)
        );
    }
    Ok(())
}

pub fn is_sidecar_installed(app_data_dir: &Path) -> bool {
    let dir = sidecar_dir(app_data_dir);
    venv_python(&dir).is_file() && dir.join(".sidecar_ready").is_file()
}

pub fn sidecar_status(app_data_dir: &Path) -> SidecarStatus {
    let dir = sidecar_dir(app_data_dir);
    let py = venv_python(&dir);
    let installed = is_sidecar_installed(app_data_dir);
    let mut running = false;
    let mut providers = Vec::new();
    let mut error = None;

    // Liveness probing (try_wait) is a non-blocking syscall, so it may happen
    // under the lock; the /health request runs outside it. Status must never
    // block a start or a transcribe for seconds.
    let mut live: Option<(u16, String)> = None;
    {
        let mut guard = sidecar_lock().lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_mut() {
            Some(proc) => match proc.child.try_wait() {
                Ok(None) => live = Some((proc.port, proc.token.clone())),
                Ok(Some(status)) => {
                    let tail = tail_text(&proc.stderr_tail, 40);
                    *guard = None;
                    error = Some(format!(
                        "sidecar процесс завершился ({status}){}",
                        stderr_suffix(&tail)
                    ));
                }
                Err(err) => {
                    let tail = tail_text(&proc.stderr_tail, 40);
                    *guard = None;
                    error = Some(format!(
                        "не удалось опросить процесс sidecar: {err}{}",
                        stderr_suffix(&tail)
                    ));
                }
            },
            None => {}
        }
    }

    if let Some((port, token)) = live {
        // A live process is NOT a working sidecar: require a passing
        // authenticated /health before reporting running=true.
        match query_health(port, &token, Duration::from_secs(3)) {
            Ok(resp) if resp.is_ready() => {
                running = true;
                providers = resp.providers;
            }
            Ok(resp) => {
                let tail = stderr_tail_snapshot();
                error = Some(format!(
                    "sidecar не прошёл health-проверку: ok={}, providers={:?}{}",
                    resp.ok,
                    resp.providers,
                    stderr_suffix(&tail)
                ));
            }
            Err(err) => {
                let tail = stderr_tail_snapshot();
                error = Some(format!(
                    "sidecar не отвечает на /health: {err}{}",
                    stderr_suffix(&tail)
                ));
            }
        }
    }

    if !installed && find_system_python().is_none() {
        error = Some("Python 3.10–3.13 не найден в PATH для установки sidecar onnx-asr".into());
    }

    SidecarStatus {
        installed,
        running,
        sidecar_dir: dir.display().to_string(),
        python_path: py.is_file().then(|| py.display().to_string()),
        providers,
        error,
    }
}

pub fn install_sidecar<F>(app_data_dir: &Path, mut on_progress: F) -> Result<SidecarStatus>
where
    F: FnMut(&str),
{
    let dir = sidecar_dir(app_data_dir);
    fs::create_dir_all(&dir)?;
    let venv_dir = dir.join("venv");
    let py = venv_python(&dir);

    let compatible = py.is_file() && venv_python_version_ok(&py);
    if !compatible {
        // Missing venv, or one built by an out-of-range/broken interpreter.
        let sys_py = find_system_python().context(
            "Для sidecar onnx-asr требуется Python 3.10–3.13 в системе (или Docker-режим).",
        )?;
        on_progress(&format!(
            "Создание/пересоздание Python venv для onnx-asr (Python {})...",
            sys_py.version
        ));
        create_venv(&sys_py, &venv_dir, &py)?;
        on_progress("Установка onnx-asr==0.12.0 и onnxruntime-directml (GPU)...");
        pip_install(&py)?;
    } else if venv_imports_ok(&py) {
        // Packages already import: reuse the working environment, never re-pip.
        on_progress("onnx-asr уже установлен и импортируется, повторная установка не нужна.");
    } else {
        // Compatible interpreter but broken imports → repair, and if that fails
        // the venv is genuinely broken: recreate it once and retry.
        on_progress("Восстановление пакетов onnx-asr (import не проходит)...");
        let first_error = pip_install(&py)
            .and_then(|()| verify_imports(&py))
            .err();
        if let Some(first_error) = first_error {
            on_progress("Пересоздание повреждённого venv onnx-asr...");
            let sys_py = find_system_python().context(
                "Python 3.10–3.13 не найден для пересоздания venv onnx-asr.",
            )?;
            create_venv(&sys_py, &venv_dir, &py)?;
            pip_install(&py).map_err(|retry_error| {
                anyhow!(
                    "не удалось восстановить onnx-asr ({first_error}); повтор после пересоздания venv тоже не удался: {retry_error}"
                )
            })?;
        }
    }

    // Mandatory final gate: a real `import onnx_asr, onnxruntime` must succeed.
    on_progress("Проверка импорта onnx_asr и onnxruntime...");
    verify_imports(&py)?;

    // Marker only after the interpreter imports the packages successfully.
    fs::write(dir.join("sidecar_worker.py"), WORKER_PY)?;
    fs::write(dir.join(".sidecar_ready"), b"onnx-asr==0.12.0\n")?;

    // Only a worker answering authenticated /health (HTTP 200, ok=true,
    // non-empty providers) counts as a working install.
    on_progress("Запуск sidecar onnx-asr и проверка /health...");
    ensure_running(app_data_dir)
        .context("sidecar установлен, но не запустился с рабочим /health")?;

    Ok(sidecar_status(app_data_dir))
}

fn ensure_running(app_data_dir: &Path) -> Result<(u16, String, u64)> {
    let dir = sidecar_dir(app_data_dir);
    if !is_sidecar_installed(app_data_dir) {
        bail!("Sidecar onnx-asr не установлен. Установите его в Настройки → Модели и GPU.");
    }
    let worker_script = dir.join("sidecar_worker.py");
    fs::write(&worker_script, WORKER_PY)?;

    // Fast path: live worker that answers /health. Neither the process mutex
    // nor the start guard is held across that request.
    if let Some(handle) = healthy_existing(Duration::from_secs(5)) {
        return Ok(handle);
    }

    // The slow path (spawn + READY + first health) is serialized on its own
    // guard so two callers cannot spawn two workers, while SIDECAR_PROC stays
    // free for status/unload/cancel.
    let start_guard = sidecar_start_guard();
    let _starting = start_guard.lock().unwrap_or_else(|e| e.into_inner());

    // Another caller may have started a healthy worker while we waited.
    if let Some(handle) = healthy_existing(Duration::from_secs(5)) {
        return Ok(handle);
    }

    // Retire any stale/unhealthy worker outside the process mutex.
    if let Some(mut stale) = take_process(None) {
        stop_child(&mut stale);
    }

    let py = venv_python(&dir);
    if !py.is_file() {
        bail!("В venv sidecar отсутствует python: {}", py.display());
    }
    let token_bytes: [u8; 16] = rand::rng().random();
    let token: String = token_bytes.iter().map(|b| format!("{b:02x}")).collect();

    let mut cmd = Command::new(&py);
    cmd.arg(&worker_script)
        .args(["--port", "0", "--token", &token])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().context("не удалось запустить sidecar onnx-asr")?;
    let stdout = child.stdout.take().context("sidecar stdout отсутствует")?;
    let stderr = child.stderr.take().context("sidecar stderr отсутствует")?;

    // Drain stderr continuously so the child can never block on a full pipe.
    let stderr_tail: Arc<Mutex<VecDeque<String>>> =
        Arc::new(Mutex::new(VecDeque::with_capacity(STDERR_TAIL_LINES)));
    {
        let tail = Arc::clone(&stderr_tail);
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines() {
                match line {
                    Ok(text) => push_tail(&tail, text),
                    Err(_) => break,
                }
            }
        });
    }

    // Read readiness on a worker thread and wait through a channel with a real
    // timeout, so a silent worker cannot block forever on read_line.
    let (tx, rx) = mpsc::channel::<String>();
    {
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) => {
                        if tx.send(line.clone()).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    }

    let deadline = Instant::now() + Duration::from_secs(30);
    let port = loop {
        let now = Instant::now();
        if now >= deadline {
            let tail = tail_text(&stderr_tail, 40);
            let _ = child.kill();
            let _ = child.wait();
            bail!(
                "sidecar onnx-asr не сообщил готовность за 30с{}",
                stderr_suffix(&tail)
            );
        }
        let remaining = deadline - now;
        match rx.recv_timeout(remaining) {
            Ok(line) => {
                if let Some(rest) = line.trim().strip_prefix("READY ") {
                    if let Ok(parsed) = rest.trim().parse::<u16>() {
                        break parsed;
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                let status = child.wait().ok();
                let tail = tail_text(&stderr_tail, 40);
                bail!(
                    "sidecar onnx-asr завершился до готовности (status {:?}){}",
                    status,
                    stderr_suffix(&tail)
                );
            }
        }
    };

    // Authenticated /health is the only signal that the worker is truly usable.
    match query_health(port, &token, Duration::from_secs(20)) {
        Ok(resp) if resp.is_ready() => {
            let generation = SIDECAR_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
            {
                let mut guard = sidecar_lock().lock().unwrap_or_else(|e| e.into_inner());
                *guard = Some(RunningSidecar {
                    child,
                    port,
                    token: token.clone(),
                    generation,
                    stderr_tail,
                });
            }
            Ok((port, token, generation))
        }
        Ok(resp) => {
            let tail = tail_text(&stderr_tail, 40);
            let _ = child.kill();
            let _ = child.wait();
            bail!(
                "sidecar onnx-asr не прошёл health-проверку (ok={}, providers={:?}){}",
                resp.ok,
                resp.providers,
                if tail.is_empty() {
                    String::new()
                } else {
                    format!("; stderr:\n{tail}")
                }
            );
        }
        Err(err) => {
            let tail = tail_text(&stderr_tail, 40);
            let _ = child.kill();
            let _ = child.wait();
            bail!(
                "sidecar onnx-asr health-запрос не удался: {err}{}",
                if tail.is_empty() {
                    String::new()
                } else {
                    format!("; stderr:\n{tail}")
                }
            );
        }
    }
}

pub fn unload_sidecar() {
    // Snapshot under the lock, then do the HTTP call without it. The worker
    // itself defers the unload if an inference is in flight, so this can never
    // yank a busy model away.
    let Some((port, token, _generation)) = sidecar_handle() else {
        return;
    };
    if let Ok(client) = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
    {
        let _ = client
            .post(format!("http://127.0.0.1:{port}/unload"))
            .bearer_auth(&token)
            .body("{}")
            .send();
    }
}

pub fn shutdown_sidecar() {
    // Take the worker out of the slot first so no new request can start
    // against it, then stop it without holding the process mutex.
    let Some(mut proc) = take_process(None) else {
        return;
    };
    if let Ok(client) = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
    {
        let _ = client
            .post(format!("http://127.0.0.1:{}/shutdown", proc.port))
            .bearer_auth(&proc.token)
            .body("{}")
            .send();
    }
    stop_child(&mut proc);
}

/// Kill the tracked worker if it is still the instance that served a cancelled
/// request. A stale cancel (older generation) is a no-op, so it can never kill
/// a worker that was restarted in the meantime.
fn cancel_running(generation: u64) {
    if let Some(mut proc) = take_process(Some(generation)) {
        stop_child(&mut proc);
    }
}

/// True only for a file onnx-asr can read directly: a mono 16-bit PCM WAV at
/// 16 kHz. Anything else (stereo, other rates, Ogg/mp3/flac/webm) must be
/// transcoded first, because `onnx-asr` uses Python's `wave` reader + mono resampler.
fn is_mono_pcm16_16k_wav(path: &Path) -> bool {
    let is_wav = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"));
    if !is_wav {
        return false;
    }
    match hound::WavReader::open(path) {
        Ok(reader) => {
            let spec = reader.spec();
            spec.channels == 1
                && spec.sample_rate == 16_000
                && spec.sample_format == hound::SampleFormat::Int
                && spec.bits_per_sample == 16
        }
        Err(_) => false,
    }
}

fn write_sample_i16(
    writer: &mut hound::WavWriter<std::io::BufWriter<std::fs::File>>,
    sample: f32,
) -> Result<()> {
    let clamped = if sample.is_finite() {
        sample.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let value = (clamped * i16::MAX as f32)
        .round()
        .clamp(i16::MIN as f32, i16::MAX as f32) as i16;
    writer
        .write_sample(value)
        .map_err(|e| anyhow!("ошибка записи временного WAV: {e}"))?;
    Ok(())
}

/// Stream-decode any supported container (Ogg/mp3/flac/webm/WAV, mono or
/// stereo) and write a mono 16 kHz PCM16 WAV block by block, without ever
/// loading the whole file into memory.
fn transcode_to_mono_16k_pcm16_wav(src: &Path, dest: &Path) -> Result<()> {
    let mut source = crate::streaming::open_audio_blocks(src)
        .with_context(|| format!("не удалось открыть аудио {} для декодирования", src.display()))?;
    let input_rate = source.sample_rate();
    if input_rate == 0 {
        bail!("аудио {} имеет нулевую частоту дискретизации", src.display());
    }
    let mut resampler = crate::streaming::BlockResampler::new(input_rate, 16_000).with_context(
        || format!("не удалось создать ресемплер {input_rate}->16000 Гц для {}", src.display()),
    )?;
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(dest, spec)
        .with_context(|| format!("не удалось создать временный WAV {}", dest.display()))?;
    while let Some(block) = source.next_block()? {
        for sample in resampler.push(&block)? {
            write_sample_i16(&mut writer, sample)?;
        }
    }
    for sample in resampler.finish()? {
        write_sample_i16(&mut writer, sample)?;
    }
    writer
        .finalize()
        .with_context(|| format!("не удалось завершить временный WAV {}", dest.display()))?;
    Ok(())
}

/// Audio prepared for onnx-asr. When `temporary` is set the file is deleted on
/// drop (after the request completes, success or error).
struct PreparedAudio {
    path: PathBuf,
    temporary: Option<PathBuf>,
}

impl Drop for PreparedAudio {
    fn drop(&mut self) {
        if let Some(path) = self.temporary.take() {
            let _ = fs::remove_file(path);
        }
    }
}

fn prepare_audio_for_sidecar(app_data_dir: &Path, audio_path: &Path) -> Result<PreparedAudio> {
    if is_mono_pcm16_16k_wav(audio_path) {
        // Already in the exact format onnx-asr wants — reuse without copying.
        return Ok(PreparedAudio {
            path: audio_path.to_path_buf(),
            temporary: None,
        });
    }
    let tmp_dir = sidecar_dir(app_data_dir).join("tmp");
    fs::create_dir_all(&tmp_dir).with_context(|| {
        format!(
            "не удалось создать каталог временных файлов sidecar {}",
            tmp_dir.display()
        )
    })?;
    let unique: u64 = rand::rng().random();
    let dest = tmp_dir.join(format!("audio-{}-{unique}.wav", std::process::id()));
    if let Err(error) = transcode_to_mono_16k_pcm16_wav(audio_path, &dest) {
        // Remove a partially written temp WAV so a failed transcode never leaves
        // junk behind in the sidecar tmp dir.
        let _ = fs::remove_file(&dest);
        return Err(error);
    }
    Ok(PreparedAudio {
        path: dest.clone(),
        temporary: Some(dest),
    })
}

/// Blocking POST to the worker. No whole-request timeout: the caller bounds the
/// wait with cancellation and a health watchdog, and a killed worker makes this
/// fail immediately. Only the connect phase is bounded.
fn post_transcribe(
    port: u16,
    token: String,
    body: serde_json::Value,
) -> std::result::Result<(u16, String), String> {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .build()
        .map_err(|err| format!("ошибка создания HTTP-клиента sidecar: {err}"))?;
    let resp = client
        .post(format!("http://127.0.0.1:{port}/transcribe"))
        .bearer_auth(&token)
        .json(&body)
        .send()
        .map_err(|err| format!("ошибка запроса к sidecar onnx-asr: {err}"))?;
    let status = resp.status().as_u16();
    let text = resp.text().map_err(|err| {
        format!("sidecar onnx-asr: не удалось прочитать ответ (HTTP {status}): {err}")
    })?;
    Ok((status, text))
}

pub fn transcribe_with_sidecar(
    transcription_id: &str,
    app_data_dir: &Path,
    model_dir: Option<&Path>,
    model_name: &str,
    quantization: Option<&str>,
    audio_path: &Path,
    audio_duration_s: f64,
    device_config: &DeviceConfig,
) -> Result<SidecarTranscribeResult> {
    transcribe_with_sidecar_cancellable(
        transcription_id,
        app_data_dir,
        model_dir,
        model_name,
        quantization,
        audio_path,
        audio_duration_s,
        device_config,
        &|| Ok(false),
    )
}

/// Same as [`transcribe_with_sidecar`], but polls `is_cancelled` while the
/// blocking POST is in flight.
///
/// Cancellation kills the worker process: an onnxruntime `recognize()` that is
/// already running cannot be interrupted from Python, so killing the process is
/// the only way to actually stop the inference. The next request restarts it
/// (cold model load). The kill is generation-checked, so a stale cancelled
/// request can never kill a worker that was restarted after it.
///
/// There is no whole-job timeout: the wait is bounded by cancellation, by the
/// 5s connect timeout, and by a health watchdog that reports a worker which
/// stops answering `/health` mid-request.
pub fn transcribe_with_sidecar_cancellable(
    transcription_id: &str,
    app_data_dir: &Path,
    model_dir: Option<&Path>,
    model_name: &str,
    quantization: Option<&str>,
    audio_path: &Path,
    audio_duration_s: f64,
    device_config: &DeviceConfig,
    is_cancelled: &dyn Fn() -> Result<bool, String>,
) -> Result<SidecarTranscribeResult> {
    // Prepare mono 16 kHz PCM16 audio (reuse a valid WAV, transcode otherwise).
    // `prepared` lives for the whole request, so the temp file exists until the
    // sidecar answers, then is deleted.
    let prepared = prepare_audio_for_sidecar(app_data_dir, audio_path)?;
    let (port, token, generation) = ensure_running(app_data_dir)?;
    let mode_str = match device_config.mode {
        DeviceMode::Auto => "auto",
        DeviceMode::GpuOnly => "gpu_only",
        DeviceMode::CpuOnly => "cpu_only",
    };
    let pref_str = match device_config.preferred_gpu {
        PreferredGpuProvider::Auto => "auto",
        PreferredGpuProvider::Cuda => "cuda",
        PreferredGpuProvider::DirectMl => "direct_ml",
    };
    let cuda_dir = crate::gpu_runtime::cuda_runtime_dir(app_data_dir);
    let body = serde_json::json!({
        "model_name": model_name,
        "quantization": quantization.unwrap_or(""),
        "model_dir": model_dir.map(|p| p.display().to_string()).unwrap_or_default(),
        "audio_path": prepared.path.display().to_string(),
        "device_mode": mode_str,
        "preferred_gpu": pref_str,
        "cuda_dir": cuda_dir.display().to_string(),
    });

    // The blocking POST runs on its own thread so this thread can keep polling
    // `is_cancelled` (which is not Send and therefore must stay here).
    let (tx, rx) = mpsc::channel::<std::result::Result<(u16, String), String>>();
    {
        let post_token = token.clone();
        thread::spawn(move || {
            let _ = tx.send(post_transcribe(port, post_token, body));
        });
    }

    let mut health_failures = 0u32;
    let mut last_health = Instant::now();
    let (status_code, body_text) = loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(Ok(response)) => break response,
            Ok(Err(err)) => return Err(anyhow!("{err}")),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(anyhow!(
                    "sidecar onnx-asr: поток запроса завершился без ответа"
                ));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if is_cancelled().map_err(anyhow::Error::msg)? {
                    cancel_running(generation);
                    bail!("transcription cancelled");
                }
                if last_health.elapsed() >= Duration::from_secs(10) {
                    last_health = Instant::now();
                    if query_health(port, &token, Duration::from_secs(2)).is_ok() {
                        health_failures = 0;
                    } else {
                        health_failures += 1;
                        if health_failures >= 3 {
                            let tail = stderr_tail_snapshot();
                            // A threaded server that ignores /health for ~30s is
                            // wedged: stop the process so the compute actually
                            // ends instead of leaving a ghost busy worker.
                            cancel_running(generation);
                            bail!(
                                "sidecar onnx-asr перестал отвечать на /health во время распознавания и был остановлен{}",
                                stderr_suffix(&tail)
                            );
                        }
                    }
                }
            }
        }
    };
    let status = reqwest::StatusCode::from_u16(status_code)
        .unwrap_or(reqwest::StatusCode::INTERNAL_SERVER_ERROR);
    // Read the raw body before parsing: a non-JSON error body must not mask the
    // real HTTP status behind a generic JSON-decode failure.
    let payload: serde_json::Value = match serde_json::from_str(&body_text) {
        Ok(value) => value,
        Err(parse_error) => {
            if status.is_success() {
                return Err(anyhow!(
                    "sidecar onnx-asr: некорректный JSON-ответ (HTTP {status}): {parse_error}"
                ));
            }
            let body = body_text.trim();
            return if body.is_empty() {
                Err(anyhow!("sidecar onnx-asr вернул HTTP {status}"))
            } else {
                Err(anyhow!("sidecar onnx-asr вернул HTTP {status}: {body}"))
            };
        }
    };
    if !status.is_success() {
        let err = payload
            .get("error")
            .and_then(|v| v.as_str())
            .map(|message| message.to_string())
            .unwrap_or_else(|| format!("sidecar onnx-asr вернул HTTP {status}"));
        bail!("{err}");
    }

    let text = payload
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let provider = payload
        .get("provider")
        .and_then(|v| v.as_str())
        .unwrap_or("CPUExecutionProvider")
        .to_string();
    let cold_load_ms = payload.get("cold_load_ms").and_then(|v| v.as_u64()).unwrap_or(0);
    let process_ms = payload.get("process_ms").and_then(|v| v.as_u64()).unwrap_or(0);

    let mut segments = Vec::new();
    if !text.is_empty() {
        segments.push(
            TranscriptSegment::new(
                transcription_id,
                0,
                0.0,
                audio_duration_s.max(0.1),
                text.clone(),
                SourceTrack::File,
                SegmentState::Final,
            )
            .map_err(anyhow::Error::msg)?,
        );
    }

    Ok(SidecarTranscribeResult {
        text,
        segments,
        provider,
        cold_load_ms,
        process_ms,
    })
}

#[cfg(test)]
mod audio_prep_tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixtures_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures")
    }

    fn temp_app_dir(name: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "gigaam-sidecar-audio-{name}-{}-{unique}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn spec_of(path: &Path) -> hound::WavSpec {
        hound::WavReader::open(path).unwrap().spec()
    }

    #[test]
    fn prepares_ogg_to_mono16k_pcm16_and_removes_temp() {
        let app = temp_app_dir("ogg");
        let src = fixtures_dir().join("besarab-ru.ogg");
        assert!(src.is_file(), "missing fixture {}", src.display());
        assert!(!is_mono_pcm16_16k_wav(&src), "Ogg must not be reused as-is");

        let temp_path;
        {
            let prepared = prepare_audio_for_sidecar(&app, &src).unwrap();
            assert!(
                prepared.temporary.is_some(),
                "Ogg must be transcoded to a temporary WAV"
            );
            assert!(prepared.path.is_file());
            let spec = spec_of(&prepared.path);
            assert_eq!(spec.channels, 1, "output must be mono");
            assert_eq!(spec.sample_rate, 16_000, "output must be 16 kHz");
            assert_eq!(spec.bits_per_sample, 16, "output must be PCM16");
            assert_eq!(spec.sample_format, hound::SampleFormat::Int);
            assert!(is_mono_pcm16_16k_wav(&prepared.path));

            let reader = hound::WavReader::open(&prepared.path).unwrap();
            let frames = reader.duration() as u64;
            // ~34.5 s source -> ~34.5 * 16000 frames; allow resampler edge slack.
            assert!(
                (500_000..600_000).contains(&frames),
                "unexpected frame count {frames}"
            );
            temp_path = prepared.path.clone();
        }
        assert!(
            !temp_path.exists(),
            "temporary WAV must be deleted once PreparedAudio drops"
        );
        let _ = fs::remove_dir_all(app);
    }

    #[test]
    fn prepares_stereo_wav_to_mono16k_pcm16() {
        let app = temp_app_dir("stereo");
        let src = fixtures_dir().join("besarab-dual.wav");
        assert!(src.is_file(), "missing fixture {}", src.display());
        assert!(
            !is_mono_pcm16_16k_wav(&src),
            "stereo source must not be reused as-is"
        );

        let prepared = prepare_audio_for_sidecar(&app, &src).unwrap();
        assert!(prepared.temporary.is_some(), "stereo WAV must be transcoded");
        let spec = spec_of(&prepared.path);
        assert_eq!(spec.channels, 1, "output must be mono");
        assert_eq!(spec.sample_rate, 16_000, "output must be 16 kHz");
        assert_eq!(spec.bits_per_sample, 16, "output must be PCM16");
        assert!(is_mono_pcm16_16k_wav(&prepared.path));
        let _ = fs::remove_dir_all(app);
    }

    #[test]
    fn reuses_valid_mono16k_pcm16_wav_without_temp() {
        let app = temp_app_dir("reuse");
        let src = fixtures_dir().join("besarab-clean.wav");
        assert!(src.is_file(), "missing fixture {}", src.display());
        assert!(
            is_mono_pcm16_16k_wav(&src),
            "besarab-clean.wav should already be mono 16k PCM16"
        );
        let prepared = prepare_audio_for_sidecar(&app, &src).unwrap();
        assert!(prepared.temporary.is_none(), "valid WAV must be reused");
        assert_eq!(prepared.path, src);
        let _ = fs::remove_dir_all(app);
    }
}
