use std::{
    collections::{BTreeSet, HashMap},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, OnceLock},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};
use ort::{
    ep,
    session::{Session, builder::GraphOptimizationLevel},
};
use serde::{Deserialize, Serialize};
use sysinfo::{Pid, ProcessesToUpdate, System};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Minimum gap between byte-level install progress events (~10/s). Stage
/// transitions and the final `downloaded == total` event bypass this throttle.
const DOWNLOAD_EVENT_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

static PRELOADED_CUDA_DIRS: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();
static PROBE_CACHE: OnceLock<Mutex<Option<GpuProbeCache>>> = OnceLock::new();

#[derive(Clone, Debug)]
struct GpuProbeCache {
    config: DeviceConfig,
    cuda_dir: PathBuf,
    cuda_error: Option<String>,
    cuda_available_now: bool,
    directml_available_now: bool,
    checked_at_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DeviceMode {
    #[default]
    Auto,
    GpuOnly,
    CpuOnly,
}

impl DeviceMode {
    pub fn label_ru(self) -> &'static str {
        match self {
            Self::Auto => "Авто (GPU → CPU)",
            Self::GpuOnly => "Только GPU",
            Self::CpuOnly => "Только CPU",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PreferredGpuProvider {
    #[default]
    Auto,
    Cuda,
    DirectMl,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceConfig {
    pub mode: DeviceMode,
    pub preferred_gpu: PreferredGpuProvider,
    pub cuda_device_id: i32,
    pub directml_device_id: Option<i32>,
    pub simulate_gpu_unavailable: bool,
    pub capture_profile_on_first_run: bool,
}

impl Default for DeviceConfig {
    fn default() -> Self {
        Self {
            mode: DeviceMode::Auto,
            preferred_gpu: PreferredGpuProvider::Auto,
            cuda_device_id: 0,
            directml_device_id: None,
            simulate_gpu_unavailable: false,
            capture_profile_on_first_run: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GpuDeviceInfo {
    pub name: String,
    pub driver_version: Option<String>,
    pub cuda_driver_version: Option<String>,
    pub total_vram_mb: Option<u64>,
    pub used_vram_mb: Option<u64>,
    pub free_vram_mb: Option<u64>,
    pub compute_capability: Option<String>,
    pub cuda_runtime_installed: bool,
    pub cuda_runtime_dir: String,
    pub directml_dll_available: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GpuStatusReport {
    pub config: DeviceConfig,
    pub gpus: Vec<GpuDeviceInfo>,
    pub recommended_variant: String,
    pub active_backend: Option<String>,
    pub active_provider: Option<String>,
    pub active_device: Option<String>,
    pub fallback_reason: Option<String>,
    pub warning: Option<String>,
    pub cuda_available_now: bool,
    pub directml_available_now: bool,
    pub cuda_runtime_installed: bool,
    pub cuda_runtime_dir: String,
    pub cuda_error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AsrRunTelemetry {
    pub transcription_id: Option<String>,
    pub variant_id: String,
    pub backend: String,
    pub provider: String,
    pub device_name: String,
    pub precision: String,
    pub device_mode: DeviceMode,
    pub fallback_reason: Option<String>,
    pub audio_duration_s: f64,
    pub cold_load_ms: u64,
    pub process_ms: u64,
    pub rtf: f64,
    pub peak_vram_mb: Option<u64>,
    pub peak_ram_mb: Option<u64>,
    pub gpu_nodes: usize,
    pub cpu_nodes: usize,
    pub hybrid_execution: bool,
    pub vad_provider: String,
    pub profile_path: Option<String>,
    pub created_at_ms: i64,
}

pub struct BuiltAsrSession {
    pub session: Session,
    pub provider: String,
    pub device_name: String,
    pub fallback_reason: Option<String>,
    pub cold_load_ms: u64,
    pub profiling_enabled: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct OrtProfileSummary {
    pub total_node_events: usize,
    pub gpu_nodes: usize,
    pub cpu_nodes: usize,
    pub providers_seen: Vec<String>,
}

pub fn cuda_runtime_dir(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("gpu-runtime").join("cuda13")
}

pub fn is_cuda_runtime_installed(dir: &Path) -> bool {
    CUDA13_DLLS.iter().all(|name| dir.join(name).is_file())
}

const CUDA13_DLLS: &[&str] = &[
    "cudart64_13.dll",
    "cublasLt64_13.dll",
    "cublas64_13.dll",
    "cufft64_12.dll",
    "cudnn64_9.dll",
    "cudnn_ops64_9.dll",
    "cudnn_graph64_9.dll",
    "cudnn_heuristic64_9.dll",
    "cudnn_adv64_9.dll",
    "cudnn_cnn64_9.dll",
    // cuDNN loads these lazily for FP32 convolutions. Loading the main DLL by
    // absolute path does not retain its directory for subsequent LoadLibrary
    // calls, so keep these handles alive alongside the other cuDNN engines.
    "cudnn_ext64_9.dll",
    "cudnn_engines_tensor_ir64_9.dll",
    "cudnn_engines_precompiled64_9.dll",
    "cudnn_engines_runtime_compiled64_9.dll",
];

pub fn has_system_cuda_runtime() -> bool {
    #[cfg(windows)]
    {
        use libloading::os::windows::{LOAD_LIBRARY_SEARCH_SYSTEM32, Library};
        CUDA13_DLLS.iter().all(|name| unsafe {
            Library::load_with_flags(*name, LOAD_LIBRARY_SEARCH_SYSTEM32).is_ok()
        })
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn directml_dll_available() -> bool {
    #[cfg(windows)]
    {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                if parent.join("DirectML.dll").is_file() {
                    return true;
                }
            }
        }
        if let Some(sysroot) = std::env::var_os("SystemRoot") {
            let sys_dml = PathBuf::from(sysroot).join("System32").join("DirectML.dll");
            if sys_dml.is_file() {
                return true;
            }
        }
        unsafe { libloading::Library::new("DirectML.dll") }.is_ok()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn preload_cuda_runtime(dir: &Path) -> Result<bool> {
    #[cfg(windows)]
    {
        use libloading::os::windows::{
            LOAD_LIBRARY_SEARCH_APPLICATION_DIR, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
            LOAD_LIBRARY_SEARCH_SYSTEM32, Library,
        };
        if !dir.is_dir() {
            return Ok(false);
        }
        let missing: Vec<_> = CUDA13_DLLS
            .iter()
            .filter(|name| !dir.join(**name).is_file())
            .copied()
            .collect();
        anyhow::ensure!(
            missing.is_empty(),
            "CUDA 13 runtime missing: {}",
            missing.join(", ")
        );
        let dir = fs::canonicalize(dir)?;
        let cache = PRELOADED_CUDA_DIRS.get_or_init(|| Mutex::new(Vec::new()));
        let mut loaded = cache.lock().unwrap_or_else(|e| e.into_inner());
        if loaded.contains(&dir) {
            return Ok(true);
        }
        anyhow::ensure!(
            loaded.is_empty(),
            "Restart VØXSTEN before switching CUDA runtime directories"
        );
        let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR
            | LOAD_LIBRARY_SEARCH_APPLICATION_DIR
            | LOAD_LIBRARY_SEARCH_SYSTEM32;
        let mut paths = Vec::new();
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    let name = name.to_ascii_lowercase();
                    (name.starts_with("nvjitlink") || name.starts_with("nvrtc"))
                        && name.ends_with(".dll")
                })
            {
                paths.push(path);
            }
        }
        paths.sort();
        paths.extend(CUDA13_DLLS.iter().map(|dll| dir.join(dll)));
        let mut libs = Vec::new();
        for path in paths {
            libs.push(
                unsafe { Library::load_with_flags(&path, flags) }
                    .with_context(|| format!("failed loading {}", path.display()))?,
            );
        }
        // Keep handles for cuDNN's deferred loading and ORT sessions.
        for lib in libs {
            std::mem::forget(lib);
        }
        loaded.push(dir);
        Ok(true)
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        Ok(false)
    }
}

fn find_nvidia_smi() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let candidates = [
            PathBuf::from(std::env::var_os("SystemRoot")?).join("System32/nvidia-smi.exe"),
            PathBuf::from(r"C:\Program Files\NVIDIA Corporation\NVSMI\nvidia-smi.exe"),
        ];
        for path in candidates {
            if path.is_file() {
                return Some(path);
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        Some(PathBuf::from("nvidia-smi"))
    }
}

pub fn nvidia_smi_gpus(cuda_dir: Option<&Path>) -> Vec<GpuDeviceInfo> {
    let Some(smi) = find_nvidia_smi() else {
        return Vec::new();
    };
    let mut cmd = Command::new(&smi);
    cmd.args([
        "--query-gpu=name,driver_version,memory.total,memory.used,memory.free,compute_cap",
        "--format=csv,noheader,nounits",
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let Ok(out) = cmd.output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }

    let cuda_driver_version = detect_cuda_driver_version(&smi);
    let dir_str = cuda_dir
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let cuda_installed =
        cuda_dir.is_some_and(is_cuda_runtime_installed) || has_system_cuda_runtime();
    let dml_ok = directml_dll_available();

    let stdout = String::from_utf8_lossy(&out.stdout);
    stdout
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return None;
            }
            let parts: Vec<&str> = trimmed.split(',').map(|s| s.trim()).collect();
            if parts.len() < 6 {
                return None;
            }
            Some(GpuDeviceInfo {
                name: parts[0].to_string(),
                driver_version: Some(parts[1].to_string()),
                cuda_driver_version: cuda_driver_version.clone(),
                total_vram_mb: parts[2].parse::<u64>().ok(),
                used_vram_mb: parts[3].parse::<u64>().ok(),
                free_vram_mb: parts[4].parse::<u64>().ok(),
                compute_capability: Some(parts[5].to_string()),
                cuda_runtime_installed: cuda_installed,
                cuda_runtime_dir: dir_str.clone(),
                directml_dll_available: dml_ok,
            })
        })
        .collect()
}

fn detect_cuda_driver_version(smi: &Path) -> Option<String> {
    let mut cmd = Command::new(smi);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if let Some(pos) = line.find("CUDA Version:") {
            let tail = &line[pos + "CUDA Version:".len()..];
            let ver = tail
                .split_whitespace()
                .next()
                .map(|s| s.trim_matches('|').trim().to_string());
            if ver.as_ref().is_some_and(|v| !v.is_empty()) {
                return ver;
            }
        }
    }
    None
}

pub fn current_vram_used_mb() -> Option<u64> {
    let gpus = nvidia_smi_gpus(None);
    gpus.first().and_then(|g| g.used_vram_mb)
}

pub fn current_process_ram_mb() -> Option<u64> {
    let mut sys = System::new();
    let pid = Pid::from_u32(std::process::id());
    sys.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    sys.process(pid).map(|p| p.memory() / (1024 * 1024))
}

pub fn recommend_variant_for_gpus(gpus: &[GpuDeviceInfo]) -> &'static str {
    let Some(first) = gpus.first() else {
        return "v3_e2e_ctc.int8";
    };
    let total = first.total_vram_mb.unwrap_or(0);
    let free = first.free_vram_mb.unwrap_or(total);
    // Keep 6 GB VRAM cards safe when Ollama or browser holds VRAM; INT8 fits in ~350-600 MB.
    if total >= 10_000 && free >= 3_000 {
        "v3_e2e_ctc.fp32"
    } else {
        "v3_e2e_ctc.int8"
    }
}

pub fn build_gpu_status_report(
    config: &DeviceConfig,
    app_data_dir: &Path,
    active_backend: Option<String>,
    active_provider: Option<String>,
    active_device: Option<String>,
    fallback_reason: Option<String>,
) -> GpuStatusReport {
    let cuda_dir = cuda_runtime_dir(app_data_dir);
    let cuda_installed = is_cuda_runtime_installed(&cuda_dir) || has_system_cuda_runtime();
    let gpus = nvidia_smi_gpus(Some(&cuda_dir));
    let simulated = simulated_no_gpu(config);

    let now_ms = now_unix_ms();
    let cache_lock = PROBE_CACHE.get_or_init(|| Mutex::new(None));
    let (cuda_ok, dml_ok, cuda_error) = if simulated || config.mode == DeviceMode::CpuOnly {
        (false, false, None)
    } else {
        let mut guard = cache_lock.lock().unwrap_or_else(|e| e.into_inner());
        let cached = guard.as_ref().filter(|cached| {
            now_ms - cached.checked_at_ms < 30_000
                && cached.config == *config
                && cached.cuda_dir == cuda_dir
        });
        if let Some(cached) = cached {
            (
                cached.cuda_available_now,
                cached.directml_available_now,
                cached.cuda_error.clone(),
            )
        } else {
            #[cfg(windows)]
            let cuda = prepare_cuda(Some(&cuda_dir))
                .and_then(|()| probe_ep(cuda_ep(config.cuda_device_id)));
            #[cfg(not(windows))]
            let cuda: Result<()> = Err(anyhow::anyhow!("CUDA probe is Windows-only"));
            #[cfg(windows)]
            let dml = probe_ep(directml_ep(config.directml_device_id)).is_ok();
            #[cfg(not(windows))]
            let dml = directml_dll_available();
            let cuda_ok = cuda.is_ok();
            let error = cuda.err().map(|e| format!("{e:#}"));
            *guard = Some(GpuProbeCache {
                config: config.clone(),
                cuda_dir: cuda_dir.clone(),
                cuda_error: error.clone(),
                cuda_available_now: cuda_ok,
                directml_available_now: dml,
                checked_at_ms: now_ms,
            });
            (cuda_ok, dml, error)
        }
    };

    let mut warning = fallback_reason.clone().or_else(|| {
        (config.preferred_gpu == PreferredGpuProvider::Cuda && config.mode != DeviceMode::CpuOnly)
            .then(|| cuda_error.clone())
            .flatten()
    });
    if warning.is_none() {
        if let Some(gpu) = gpus.first() {
            if gpu.free_vram_mb.is_some_and(|free| free < 900) {
                warning = Some(format!(
                    "Свободно {} МБ из {} МБ VRAM на {} — для стабильной работы на GPU рекомендуется INT8 (или освободите VRAM от других моделей)",
                    gpu.free_vram_mb.unwrap_or(0),
                    gpu.total_vram_mb.unwrap_or(0),
                    gpu.name
                ));
            }
        } else if !dml_ok && !cuda_ok {
            warning =
                Some("Совместимый GPU не обнаружен или недоступен; используется CPU".to_string());
        }
    }

    GpuStatusReport {
        config: config.clone(),
        recommended_variant: recommend_variant_for_gpus(&gpus).to_string(),
        gpus,
        active_backend,
        active_provider,
        active_device,
        fallback_reason,
        warning,
        cuda_available_now: cuda_ok && !simulated,
        directml_available_now: dml_ok && !simulated,
        cuda_runtime_installed: cuda_installed,
        cuda_runtime_dir: cuda_dir.display().to_string(),
        cuda_error,
    }
}

pub fn invalidate_probe_cache() {
    if let Some(lock) = PROBE_CACHE.get() {
        if let Ok(mut guard) = lock.lock() {
            *guard = None;
        }
    }
}

fn simulated_no_gpu(config: &DeviceConfig) -> bool {
    config.simulate_gpu_unavailable
        || std::env::var("GIGAAM_SIMULATE_NO_GPU").ok().as_deref() == Some("1")
}

#[cfg(not(target_os = "android"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GpuCandidate {
    Cuda,
    DirectMl,
}

#[cfg(not(target_os = "android"))]
fn gpu_candidates_for(config: &DeviceConfig, cuda_dir: Option<&Path>) -> Vec<GpuCandidate> {
    match config.preferred_gpu {
        PreferredGpuProvider::Cuda => vec![GpuCandidate::Cuda],
        PreferredGpuProvider::DirectMl => vec![GpuCandidate::DirectMl],
        PreferredGpuProvider::Auto => {
            let cuda_ready =
                cuda_dir.is_some_and(is_cuda_runtime_installed) || has_system_cuda_runtime();
            if cuda_ready {
                vec![GpuCandidate::Cuda, GpuCandidate::DirectMl]
            } else {
                vec![GpuCandidate::DirectMl, GpuCandidate::Cuda]
            }
        }
    }
}

#[cfg(not(target_os = "android"))]
fn primary_gpu_name(cuda_dir: Option<&Path>) -> String {
    nvidia_smi_gpus(cuda_dir)
        .into_iter()
        .next()
        .map(|g| g.name)
        .unwrap_or_else(|| "Windows DirectML GPU".to_string())
}

pub fn build_asr_session(
    model_path: &Path,
    config: &DeviceConfig,
    cuda_dir: Option<&Path>,
    intra_threads: Option<usize>,
    profile_prefix: Option<&Path>,
) -> Result<BuiltAsrSession> {
    let start = Instant::now();

    // Android has no usable CUDA/DirectML execution provider and no way to install
    // one, so any non-CPU session request is either satisfied by the always-on CPU
    // session (Auto) or rejected with a clear error (GPU-only). This also keeps the
    // unavailable `ep::CUDA`/`ep::DirectML` symbols out of the Android build.
    // `cuda_dir` is intentionally not consulted here; the CUDA runtime is a
    // desktop-only, downloadable dependency.
    #[cfg(target_os = "android")]
    {
        let _ = cuda_dir;
        if config.mode == DeviceMode::GpuOnly {
            anyhow::bail!(
                "GPU-ускорение недоступно на Android: ONNX Runtime собран только с CPU EP. \
                 Выбран режим «Только GPU», переход на CPU запрещён."
            );
        }
        let session = build_cpu_session(model_path, intra_threads, profile_prefix)?;
        Ok(BuiltAsrSession {
            session,
            provider: "CPUExecutionProvider".to_string(),
            device_name: "CPU".to_string(),
            fallback_reason: None,
            cold_load_ms: start.elapsed().as_millis() as u64,
            profiling_enabled: profile_prefix.is_some(),
        })
    }

    #[cfg(not(target_os = "android"))]
    {
        if config.mode == DeviceMode::CpuOnly {
            let session = build_cpu_session(model_path, intra_threads, profile_prefix)?;
            return Ok(BuiltAsrSession {
                session,
                provider: "CPUExecutionProvider".to_string(),
                device_name: "CPU".to_string(),
                fallback_reason: None,
                cold_load_ms: start.elapsed().as_millis() as u64,
                profiling_enabled: profile_prefix.is_some(),
            });
        }

        if simulated_no_gpu(config) {
            let reason = "GPU недоступен (эмуляция недоступности GPU или GIGAAM_SIMULATE_NO_GPU=1)"
                .to_string();
            if config.mode == DeviceMode::GpuOnly {
                anyhow::bail!("{reason}. Выбран режим «Только GPU», переход на CPU запрещён.");
            }
            let session = build_cpu_session(model_path, intra_threads, profile_prefix)?;
            return Ok(BuiltAsrSession {
                session,
                provider: "CPUExecutionProvider".to_string(),
                device_name: "CPU".to_string(),
                fallback_reason: Some(format!("{reason}; выполнен переход на CPU")),
                cold_load_ms: start.elapsed().as_millis() as u64,
                profiling_enabled: profile_prefix.is_some(),
            });
        }

        let mut errors = Vec::new();
        for candidate in gpu_candidates_for(config, cuda_dir) {
            match candidate {
                GpuCandidate::Cuda => {
                    if let Err(err) = prepare_cuda(cuda_dir) {
                        errors.push(format!("CUDAExecutionProvider: {err:#}"));
                        continue;
                    }
                    match try_build_cuda_session(model_path, config.cuda_device_id, profile_prefix)
                    {
                        Ok(session) => {
                            return Ok(BuiltAsrSession {
                                session,
                                provider: "CUDAExecutionProvider".to_string(),
                                device_name: primary_gpu_name(cuda_dir),
                                fallback_reason: None,
                                cold_load_ms: start.elapsed().as_millis() as u64,
                                profiling_enabled: profile_prefix.is_some(),
                            });
                        }
                        Err(err) => {
                            errors.push(format!("CUDAExecutionProvider: {err}"));
                        }
                    }
                }
                GpuCandidate::DirectMl => {
                    match try_build_directml_session(
                        model_path,
                        config.directml_device_id,
                        profile_prefix,
                    ) {
                        Ok(session) => {
                            return Ok(BuiltAsrSession {
                                session,
                                provider: "DmlExecutionProvider".to_string(),
                                device_name: primary_gpu_name(cuda_dir),
                                fallback_reason: None,
                                cold_load_ms: start.elapsed().as_millis() as u64,
                                profiling_enabled: profile_prefix.is_some(),
                            });
                        }
                        Err(err) => {
                            errors.push(format!("DmlExecutionProvider: {err}"));
                        }
                    }
                }
            }
        }

        // The remaining body is desktop-only: it consumes the GPU candidate loop above,
        // which does not exist on Android (handled and returned before this point).
        let detail = if errors.is_empty() {
            "GPU-провайдеры не инициализировались".to_string()
        } else {
            errors.join(" | ")
        };

        if config.mode == DeviceMode::GpuOnly {
            anyhow::bail!("Не удалось запустить ASR-модель на GPU в режиме «Только GPU»: {detail}");
        }

        let session = build_cpu_session(model_path, intra_threads, profile_prefix)?;
        Ok(BuiltAsrSession {
            session,
            provider: "CPUExecutionProvider".to_string(),
            device_name: "CPU".to_string(),
            fallback_reason: Some(format!(
                "GPU-инициализация не удалась ({detail}); выполнен переход на CPU"
            )),
            cold_load_ms: start.elapsed().as_millis() as u64,
            profiling_enabled: profile_prefix.is_some(),
        })
    }
}

pub fn fallback_cpu_after_runtime_failure(
    model_path: &Path,
    config: &DeviceConfig,
    intra_threads: Option<usize>,
    profile_prefix: Option<&Path>,
    runtime_error: &anyhow::Error,
) -> Result<BuiltAsrSession> {
    if config.mode == DeviceMode::GpuOnly {
        anyhow::bail!("Ошибка инференса на GPU в режиме «Только GPU»: {runtime_error}");
    }
    let start = Instant::now();
    let session = build_cpu_session(model_path, intra_threads, profile_prefix)?;
    Ok(BuiltAsrSession {
        session,
        provider: "CPUExecutionProvider".to_string(),
        device_name: "CPU".to_string(),
        fallback_reason: Some(format!(
            "Сбой инференса на GPU ({runtime_error}); выполнен переход на CPU"
        )),
        cold_load_ms: start.elapsed().as_millis() as u64,
        profiling_enabled: profile_prefix.is_some(),
    })
}

fn ort_err<T>(err: ort::Error<T>) -> anyhow::Error {
    anyhow::anyhow!("{err}")
}

#[cfg(windows)]
fn probe_ep(provider: ep::ExecutionProviderDispatch) -> Result<()> {
    // ONNX IR 8 / opset 13: x[1,1,2,2] -> Relu -> y[1,1,2,2], all FP32.
    const MODEL: &[u8] = &[
        8, 8, 58, 86, 10, 12, 10, 1, 120, 18, 1, 121, 34, 4, 82, 101, 108, 117, 18, 12, 86, 111,
        120, 115, 116, 101, 110, 80, 114, 111, 98, 101, 90, 27, 10, 1, 120, 18, 22, 10, 20, 8, 1,
        18, 16, 10, 2, 8, 1, 10, 2, 8, 1, 10, 2, 8, 2, 10, 2, 8, 2, 98, 27, 10, 1, 121, 18, 22, 10,
        20, 8, 1, 18, 16, 10, 2, 8, 1, 10, 2, 8, 1, 10, 2, 8, 2, 10, 2, 8, 2, 66, 2, 16, 13,
    ];
    let mut session = Session::builder()?
        .with_parallel_execution(false)
        .map_err(ort_err)?
        .with_memory_pattern(false)
        .map_err(ort_err)?
        .with_config_entry("session.disable_cpu_ep_fallback", "1")
        .map_err(ort_err)?
        .with_execution_providers([provider])
        .map_err(ort_err)?
        .commit_from_memory(MODEL)?;
    let input = ort::value::Tensor::from_array(([1usize, 1, 2, 2], vec![-1f32, 2., -3., 4.]))?;
    let outputs = session.run(ort::inputs!["x" => input])?;
    let (_, values) = outputs[0].try_extract_tensor::<f32>()?;
    anyhow::ensure!(values == [0., 2., 0., 4.], "Incorrect GPU probe output");
    Ok(())
}

#[cfg(not(target_os = "android"))]
fn prepare_cuda(dir: Option<&Path>) -> Result<()> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe()?;
        let app = exe.parent().context("executable directory unavailable")?;
        for name in [
            "onnxruntime_providers_cuda.dll",
            "onnxruntime_providers_shared.dll",
        ] {
            anyhow::ensure!(
                app.join(name).is_file(),
                "Missing {} next to executable",
                name
            );
        }
    }
    if let Some(dir) = dir.filter(|dir| is_cuda_runtime_installed(dir)) {
        if preload_cuda_runtime(dir)? {
            return Ok(());
        }
    }
    if has_system_cuda_runtime() {
        return Ok(());
    }
    let missing = CUDA13_DLLS
        .iter()
        .filter(|name| !dir.is_some_and(|dir| dir.join(**name).is_file()))
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    anyhow::bail!("Install/repair CUDA 13 + cuDNN 9 runtime. Missing: {missing}")
}

#[cfg(not(target_os = "android"))]
fn cuda_ep(device_id: i32) -> ep::ExecutionProviderDispatch {
    ep::CUDA::default()
        .with_device_id(device_id)
        .with_conv_algorithm_search(ep::cuda::ConvAlgorithmSearch::Heuristic)
        .with_arena_extend_strategy(ep::ArenaExtendStrategy::SameAsRequested)
        .build()
        .error_on_failure()
}

/// Proves that the CUDA runtime at `dir` actually executes an ONNX node on the
/// requested GPU: preloads the runtime DLLs, then runs a real tensor through
/// `CUDAExecutionProvider` with `session.disable_cpu_ep_fallback=1` (as in
/// [`probe_ep`]). The status probe cache is invalidated after the attempt so the
/// next `gpu_status` reflects the freshly installed runtime rather than a stale
/// CPU-fallback verdict.
///
/// Non-Windows builds return an error instead of claiming success: CUDA EP is
/// only wired for Windows x64 here.
pub fn verify_cuda_runtime(dir: &Path, device_id: i32) -> Result<()> {
    let result = verify_cuda_runtime_inner(dir, device_id);
    invalidate_probe_cache();
    result
}

#[cfg(windows)]
fn verify_cuda_runtime_inner(dir: &Path, device_id: i32) -> Result<()> {
    anyhow::ensure!(
        is_cuda_runtime_installed(dir),
        "CUDA 13 + cuDNN 9 runtime is not installed at {}",
        dir.display()
    );
    prepare_cuda(Some(dir)).context("CUDA runtime preload failed")?;
    probe_ep(cuda_ep(device_id))
        .context("CUDAExecutionProvider could not run a tensor on the GPU")
}

#[cfg(not(windows))]
fn verify_cuda_runtime_inner(_dir: &Path, _device_id: i32) -> Result<()> {
    anyhow::bail!("CUDA runtime verification requires Windows x64 with an NVIDIA GPU")
}

#[cfg(not(target_os = "android"))]
fn try_build_cuda_session(
    model_path: &Path,
    device_id: i32,
    profile_prefix: Option<&Path>,
) -> Result<Session> {
    let ep = cuda_ep(device_id);
    let mut builder = Session::builder()?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(ort_err)?
        .with_execution_providers([ep])
        .map_err(ort_err)?;
    if let Some(prefix) = profile_prefix {
        builder = builder.with_profiling(prefix).map_err(ort_err)?;
    }
    Ok(builder.commit_from_file(model_path)?)
}

#[cfg(not(target_os = "android"))]
fn directml_ep(device_id: Option<i32>) -> ep::ExecutionProviderDispatch {
    let mut dml = ep::DirectML::default();
    dml = match device_id {
        Some(id) => dml.with_device_id(id),
        None => dml
            .with_device_filter(ep::directml::DeviceFilter::Gpu)
            .with_performance_preference(ep::directml::PerformancePreference::HighPerformance),
    };
    dml.build().error_on_failure()
}

#[cfg(not(target_os = "android"))]
fn try_build_directml_session(
    model_path: &Path,
    device_id: Option<i32>,
    profile_prefix: Option<&Path>,
) -> Result<Session> {
    let ep = directml_ep(device_id);
    let mut builder = Session::builder()?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(ort_err)?
        .with_memory_pattern(false)
        .map_err(ort_err)?
        .with_parallel_execution(false)
        .map_err(ort_err)?
        .with_execution_providers([ep])
        .map_err(ort_err)?;
    if let Some(prefix) = profile_prefix {
        builder = builder.with_profiling(prefix).map_err(ort_err)?;
    }
    Ok(builder.commit_from_file(model_path)?)
}

pub fn build_cpu_session(
    model_path: &Path,
    intra_threads: Option<usize>,
    profile_prefix: Option<&Path>,
) -> Result<Session> {
    let ep = ep::CPU::default().build();
    let mut builder = Session::builder()?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(ort_err)?
        .with_execution_providers([ep])
        .map_err(ort_err)?;
    if let Some(threads) = intra_threads.filter(|t| *t > 0) {
        builder = builder.with_intra_threads(threads).map_err(ort_err)?;
    }
    if let Some(prefix) = profile_prefix {
        builder = builder.with_profiling(prefix).map_err(ort_err)?;
    }
    Ok(builder.commit_from_file(model_path)?)
}

pub fn build_vad_session(vad_path: &Path, intra_threads: Option<usize>) -> Result<Session> {
    build_cpu_session(vad_path, intra_threads, None)
}

pub fn parse_ort_profile(path: &Path) -> Result<OrtProfileSummary> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("не удалось прочитать профиль ORT {}", path.display()))?;
    let events: Vec<serde_json::Value> = serde_json::from_str(&raw)
        .with_context(|| format!("некорректный JSON профиля ORT {}", path.display()))?;
    let mut summary = OrtProfileSummary::default();
    let mut providers = BTreeSet::new();
    for event in events {
        if event.get("cat").and_then(|v| v.as_str()) != Some("Node") {
            continue;
        }
        summary.total_node_events += 1;
        if let Some(provider) = event
            .get("args")
            .and_then(|a| a.get("provider"))
            .and_then(|p| p.as_str())
        {
            providers.insert(provider.to_string());
            if provider == "CPUExecutionProvider" {
                summary.cpu_nodes += 1;
            } else if provider.contains("CUDA")
                || provider.contains("Dml")
                || provider.contains("Tensorrt")
            {
                summary.gpu_nodes += 1;
            }
        }
    }
    summary.providers_seen = providers.into_iter().collect();
    Ok(summary)
}

#[derive(Debug, Deserialize)]
struct PypiPackage {
    #[serde(default)]
    urls: Vec<PypiFile>,
    #[serde(default)]
    releases: HashMap<String, Vec<PypiFile>>,
}

#[derive(Debug, Clone, Deserialize)]
struct PypiFile {
    filename: String,
    url: String,
    packagetype: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    yanked: bool,
}

fn is_win_amd64_wheel(file: &PypiFile) -> bool {
    !file.yanked && file.packagetype == "bdist_wheel" && file.filename.ends_with("win_amd64.whl")
}

/// Wheel filename version segment: `nvidia_cublas-13.6.0.2-py3-none-win_amd64.whl`
/// -> `13.6.0.2`. Distribution names in wheel filenames use underscores, so the
/// second dash-separated field is always the version.
fn wheel_filename_version(filename: &str) -> Option<&str> {
    filename.split('-').nth(1)
}

fn wheel_matches_pinned_version(file: &PypiFile, version: &str) -> bool {
    wheel_filename_version(&file.filename) == Some(version)
}

/// Selects the `win_amd64` wheel for an explicitly pinned version. The caller
/// pins the version and checks a SHA-256 for that version only, so this must
/// never substitute another release from the `releases` map: a newer wheel has
/// a different SHA-256 and would fail the pin check after a full download.
fn select_win_amd64_wheel(pkg: &str, version: &str, meta: PypiPackage) -> Result<PypiFile> {
    if let Some(wheel) = meta
        .urls
        .into_iter()
        .find(|file| is_win_amd64_wheel(file) && wheel_matches_pinned_version(file, version))
    {
        return Ok(wheel);
    }
    let pinned = meta.releases.get(version).cloned().unwrap_or_default();
    pinned
        .into_iter()
        .find(|file| is_win_amd64_wheel(file) && wheel_matches_pinned_version(file, version))
        .with_context(|| format!("не найден win_amd64 wheel для {pkg} {version}"))
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CudaRuntimeInstallResult {
    pub install_dir: String,
    pub extracted_dlls: Vec<String>,
}

/// Downloads CUDA 13 + cuDNN 9 DLLs from official NVIDIA PyPI wheels (`win_amd64`)
/// into `<app_data>/gpu-runtime/cuda13` so ORT CUDA EP can run without system CUDA Toolkit.
pub fn install_cuda_runtime<F>(
    dest_dir: &Path,
    mut on_progress: F,
) -> Result<CudaRuntimeInstallResult>
where
    F: FnMut(&str, u64, u64),
{
    anyhow::ensure!(
        cfg!(windows),
        "CUDA runtime installation is available only on Windows x64"
    );
    static INSTALL: Mutex<()> = Mutex::new(());
    let _guard = INSTALL
        .try_lock()
        .map_err(|_| anyhow::anyhow!("CUDA runtime installation already running"))?;
    let loaded = PRELOADED_CUDA_DIRS.get_or_init(|| Mutex::new(Vec::new()));
    anyhow::ensure!(
        loaded.lock().unwrap_or_else(|e| e.into_inner()).is_empty(),
        "CUDA is in use; restart in CPU mode before repair"
    );
    let parent = dest_dir.parent().context("CUDA runtime parent missing")?;
    fs::create_dir_all(parent)?;
    let stage = parent.join(format!(
        "cuda-stage-{}-{}",
        std::process::id(),
        now_unix_ms()
    ));
    fs::create_dir(&stage)?;
    struct Stage(PathBuf);
    impl Drop for Stage {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _stage = Stage(stage.clone());
    let packages = [
        (
            "nvidia-cuda-runtime",
            "13.3.29",
            "0667ec61c3d897388efa305ed4f7609ace88849a753ba9c6311d06dca55fff4f",
        ),
        (
            "nvidia-cublas",
            "13.6.0.2",
            "3b5bcd6bfb6f65010ebf195851bcb9b2aa34b9fe08479432002991c1fe84b67d",
        ),
        (
            "nvidia-cufft",
            "12.3.0.29",
            "510036a2bbab5c83ae93dc5c907c3a49d3518e3066ac3a2052ff0f7f9b27dfc4",
        ),
        (
            "nvidia-cudnn-cu13",
            "9.26.1.1",
            "8c73be203ea71f9560b062bccfc0df7a5974b9ccf61ba941b926a3237cb76afc",
        ),
        (
            "nvidia-cuda-nvrtc",
            "13.3.33",
            "7d2af818851c0c224d5f92221e9226e51ee23c236df4b51f9194563979c888be",
        ),
        (
            "nvidia-nvjitlink",
            "13.3.33",
            "4297ee49639b4f2e07255a1d69b3acc7ab2d011bb892b403e91ac98368962e3b",
        ),
    ];
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(600))
        .build()?;

    let tmp_root = stage.join(".tmp-wheels");
    if tmp_root.exists() {
        let _ = fs::remove_dir_all(&tmp_root);
    }
    fs::create_dir_all(&tmp_root)?;

    let mut extracted = BTreeSet::new();
    for (pkg, version, expected_sha) in packages {
        on_progress(&format!("Получение метаданных {pkg}..."), 0, 0);
        let meta_url = format!("https://pypi.org/pypi/{pkg}/{version}/json");
        let meta: PypiPackage = client.get(&meta_url).send()?.error_for_status()?.json()?;
        let wheel = select_win_amd64_wheel(pkg, version, meta)?;
        let url = reqwest::Url::parse(&wheel.url)?;
        anyhow::ensure!(
            url.scheme() == "https"
                && url.host_str() == Some("files.pythonhosted.org")
                && url.path_segments().and_then(|mut parts| parts.next_back())
                    == Some(wheel.filename.as_str())
                && wheel
                    .filename
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c)),
            "Unexpected URL or file name for pinned package {pkg}"
        );

        let whl_path = tmp_root.join(&wheel.filename);
        let mut resp = client.get(&wheel.url).send()?.error_for_status()?;
        let mut total = resp.content_length().unwrap_or(wheel.size);
        let mut out = fs::File::create(&whl_path)?;
        let mut downloaded = 0u64;
        let mut buf = vec![0u8; 64 * 1024];
        let mut hasher = <sha2::Sha256 as sha2::Digest>::new();
        let mut last_emit: Option<Instant> = None;
        loop {
            let n = resp.read(&mut buf)?;
            if n == 0 {
                break;
            }
            use sha2::Digest;
            hasher.update(&buf[..n]);
            out.write_all(&buf[..n])?;
            downloaded += n as u64;
            // Byte-level events are throttled to ~10/s; stage transitions and the
            // final event are never throttled.
            if last_emit.is_none_or(|at| at.elapsed() >= DOWNLOAD_EVENT_INTERVAL) {
                on_progress(&format!("Загрузка {pkg}"), downloaded, total);
                last_emit = Some(Instant::now());
            }
        }
        out.flush()?;
        drop(out);
        total = total.max(downloaded);
        on_progress(&format!("Загрузка {pkg}"), downloaded, total);
        on_progress(&format!("Проверка SHA-256 {pkg}..."), 0, 0);
        use sha2::Digest;
        anyhow::ensure!(
            hex_lower(&hasher.finalize()) == expected_sha,
            "SHA-256 mismatch for pinned wheel {}",
            wheel.filename
        );

        let unpack_dir = tmp_root.join(format!("unpack-{pkg}"));
        fs::create_dir_all(&unpack_dir)?;
        on_progress(&format!("Распаковка {pkg}..."), 0, 0);
        let sysroot = std::env::var_os("SystemRoot").context("SystemRoot unavailable")?;
        let mut tar_cmd = Command::new(PathBuf::from(sysroot).join("System32").join("tar.exe"));
        tar_cmd
            .args(["-xf"])
            .arg(&whl_path)
            .arg("-C")
            .arg(&unpack_dir);
        #[cfg(windows)]
        tar_cmd.creation_flags(CREATE_NO_WINDOW);
        let status = tar_cmd
            .status()
            .with_context(|| format!("не удалось распаковать {}", wheel.filename))?;
        if !status.success() {
            anyhow::bail!("tar вернул ошибку при распаковке {}", wheel.filename);
        }

        collect_dlls_recursive(&unpack_dir, &stage, &mut extracted)?;
        let license_dir = stage.join("licenses").join(pkg);
        fs::create_dir_all(&license_dir)?;
        for entry in fs::read_dir(&unpack_dir)? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().ends_with(".dist-info") {
                fs::rename(entry.path(), license_dir.join(entry.file_name()))?;
            }
        }
        let _ = fs::remove_file(&whl_path);
        let _ = fs::remove_dir_all(&unpack_dir);
    }

    let _ = fs::remove_dir_all(&tmp_root);
    let dll_list: Vec<String> = extracted.into_iter().collect();
    anyhow::ensure!(
        is_cuda_runtime_installed(&stage),
        "Pinned CUDA packages did not supply all required DLLs"
    );
    let manifest_path = stage.join(".cuda_runtime_ready.json");
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&serde_json::json!({
            "installed_at_ms": now_unix_ms(),
            "dlls": dll_list,
        }))?,
    )?;
    let backup = stage.with_extension("backup");
    let had_previous = dest_dir.exists();
    on_progress("Публикация CUDA runtime...", 0, 0);
    if had_previous {
        let cache = PRELOADED_CUDA_DIRS.get_or_init(|| Mutex::new(Vec::new()));
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        anyhow::ensure!(
            guard.is_empty(),
            "CUDA is in use; restart in CPU mode before repair"
        );
        fs::rename(dest_dir, &backup)
            .context("Cannot move old CUDA runtime; close other VØXSTEN processes")?;
    }
    if let Err(err) = fs::rename(&stage, dest_dir) {
        if had_previous {
            fs::rename(&backup, dest_dir).context("Cannot restore previous CUDA runtime")?;
        }
        return Err(err.into());
    }
    if had_previous {
        let _ = fs::remove_dir_all(&backup);
    }
    invalidate_probe_cache();

    Ok(CudaRuntimeInstallResult {
        install_dir: dest_dir.display().to_string(),
        extracted_dlls: dll_list,
    })
}

fn collect_dlls_recursive(
    src_dir: &Path,
    dest_dir: &Path,
    collected: &mut BTreeSet<String>,
) -> Result<()> {
    for entry in fs::read_dir(src_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_dlls_recursive(&path, dest_dir, collected)?;
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("dll"))
        {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                let target = dest_dir.join(name);
                fs::copy(&path, &target)?;
                collected.insert(name.to_string());
            }
        }
    }
    Ok(())
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn cuda13_does_not_accept_cuda12_or_partial_install() {
        let dir = std::env::temp_dir().join(format!(
            "voxsten-cuda-test-{}-{}",
            std::process::id(),
            now_unix_ms()
        ));
        fs::create_dir(&dir).unwrap();
        for name in ["cudart64_12.dll", "cublas64_12.dll", "cudnn64_9.dll"] {
            fs::write(dir.join(name), []).unwrap();
        }
        let accepts_cuda12 = is_cuda_runtime_installed(&dir);
        for name in ["cudart64_13.dll", "cublas64_13.dll"] {
            fs::write(dir.join(name), []).unwrap();
        }
        let accepts_partial_cuda13 = is_cuda_runtime_installed(&dir);
        fs::remove_dir_all(&dir).unwrap();
        assert!(
            !accepts_cuda12,
            "CUDA 12 cannot satisfy this CUDA 13 provider"
        );
        assert!(
            !accepts_partial_cuda13,
            "missing dependencies must not report installed"
        );
    }

    #[cfg(target_os = "android")]
    #[test]
    fn android_auto_session_uses_cpu_and_never_fakes_gpu() {
        // Real session creation against a missing model must not be reached: on
        // Android an Auto request builds the CPU session directly, so the failure
        // is a plain file error, and no GPU provider/device may be reported.
        let cfg = DeviceConfig {
            mode: DeviceMode::Auto,
            preferred_gpu: PreferredGpuProvider::Cuda,
            ..Default::default()
        };
        let outcome =
            build_asr_session(Path::new("nonexistent-model.onnx"), &cfg, None, None, None);
        match outcome {
            Ok(built) => {
                assert_eq!(built.provider, "CPUExecutionProvider");
                assert_eq!(built.device_name, "CPU");
                assert!(built.fallback_reason.is_none());
            }
            Err(err) => {
                let msg = err.to_string();
                assert!(
                    !msg.contains("Только GPU"),
                    "Auto on Android must not surface the GPU-only rejection: {msg}"
                );
            }
        }
    }

    #[cfg(target_os = "android")]
    #[test]
    fn android_gpu_only_reports_clear_unavailability() {
        let cfg = DeviceConfig {
            mode: DeviceMode::GpuOnly,
            ..Default::default()
        };
        let err = build_asr_session(Path::new("nonexistent-model.onnx"), &cfg, None, None, None)
            .err()
            .expect("GPU-only must fail on Android instead of falling back");
        let msg = err.to_string();
        assert!(msg.contains("Android"), "missing platform context: {msg}");
        assert!(msg.contains("CPU"), "missing CPU fallback statement: {msg}");
        assert!(
            !msg.contains("CUDAExecutionProvider") && !msg.contains("DmlExecutionProvider"),
            "error must not mention desktop EP probing: {msg}"
        );
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn gpu_only_rejects_when_simulated_unavailable() {
        let cfg = DeviceConfig {
            mode: DeviceMode::GpuOnly,
            simulate_gpu_unavailable: true,
            ..Default::default()
        };
        let err = build_asr_session(Path::new("nonexistent-model.onnx"), &cfg, None, None, None)
            .err()
            .expect("GpuOnly must fail instead of falling back");
        assert!(err.to_string().contains("Только GPU"));
    }

    #[test]
    fn parse_ort_profile_counts_gpu_and_cpu_nodes() {
        let dir = std::env::temp_dir().join(format!("ort-prof-test-{}", now_unix_ms()));
        fs::create_dir_all(&dir).unwrap();
        let prof = dir.join("profile.json");
        fs::write(
            &prof,
            r#"[
              {"cat":"Session","name":"session_initialization"},
              {"cat":"Node","name":"Conv1","args":{"provider":"DmlExecutionProvider"}},
              {"cat":"Node","name":"MatMul2","args":{"provider":"CUDAExecutionProvider"}},
              {"cat":"Node","name":"Cast3","args":{"provider":"CPUExecutionProvider"}}
            ]"#,
        )
        .unwrap();
        let parsed = parse_ort_profile(&prof).unwrap();
        assert_eq!(parsed.total_node_events, 3);
        assert_eq!(parsed.gpu_nodes, 2);
        assert_eq!(parsed.cpu_nodes, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn recommend_variant_prefers_int8_on_6gb_gpu() {
        let gpus = vec![GpuDeviceInfo {
            name: "NVIDIA GeForce RTX 2060".to_string(),
            driver_version: Some("610.74".to_string()),
            cuda_driver_version: Some("13.3".to_string()),
            total_vram_mb: Some(6144),
            used_vram_mb: Some(500),
            free_vram_mb: Some(5644),
            compute_capability: Some("7.5".to_string()),
            cuda_runtime_installed: false,
            cuda_runtime_dir: String::new(),
            directml_dll_available: true,
        }];
        assert_eq!(recommend_variant_for_gpus(&gpus), "v3_e2e_ctc.int8");
    }

    fn pinned_cublas_metadata() -> PypiPackage {
        serde_json::from_str(
            r#"{
              "urls": [
                {
                  "filename": "nvidia_cublas-13.10.1.6-py3-none-manylinux1_x86_64.whl",
                  "url": "https://example.invalid/linux.whl",
                  "packagetype": "bdist_wheel",
                  "digests": {},
                  "size": 100
                }
              ],
              "releases": {
                "13.8.0.4": [
                  {
                    "filename": "nvidia_cublas-13.8.0.4-py3-none-win_amd64.whl",
                    "url": "https://example.invalid/13.8.whl",
                    "packagetype": "bdist_wheel",
                    "digests": {},
                    "size": 100
                  }
                ],
                "13.10.0.20": [
                  {
                    "filename": "nvidia_cublas-13.10.0.20-py3-none-win_amd64.whl",
                    "url": "https://example.invalid/13.10.whl",
                    "packagetype": "bdist_wheel",
                    "digests": {},
                    "size": 100
                  }
                ],
                "13.11.0.1rc1": [
                  {
                    "filename": "nvidia_cublas-13.11.0.1rc1-py3-none-win_amd64.whl",
                    "url": "https://example.invalid/13.11rc1.whl",
                    "packagetype": "bdist_wheel",
                    "digests": {},
                    "size": 100
                  }
                ],
                "13.10.1.6": [
                  {
                    "filename": "nvidia_cublas-13.10.1.6-py3-none-manylinux1_x86_64.whl",
                    "url": "https://example.invalid/linux.whl",
                    "packagetype": "bdist_wheel",
                    "digests": {},
                    "size": 100
                  }
                ]
              }
            }"#,
        )
        .unwrap()
    }

    /// Regression: the pinned version is 13.10.1.6, for which the metadata has
    /// only a Linux wheel. The old selector silently substituted 13.10.0.20 from
    /// `releases`; that wheel has a different SHA-256, so a pinned install failed
    /// only after a full download.
    #[test]
    fn select_win_amd64_wheel_never_substitutes_another_pinned_version() {
        let meta = pinned_cublas_metadata();
        let err = select_win_amd64_wheel("nvidia-cublas", "13.10.1.6", meta)
            .expect_err("must not fall back to a different release");
        assert!(
            err.to_string().contains("13.10.1.6"),
            "error must name the pinned version: {err}"
        );
    }

    #[test]
    fn select_win_amd64_wheel_uses_only_the_requested_release() {
        let meta = pinned_cublas_metadata();
        let chosen = select_win_amd64_wheel("nvidia-cublas", "13.8.0.4", meta).unwrap();
        assert_eq!(
            chosen.filename,
            "nvidia_cublas-13.8.0.4-py3-none-win_amd64.whl",
            "newer releases must never be substituted under a pinned SHA"
        );
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn explicit_gpu_preference_is_honoured_without_fallback_ordering() {
        let cuda = DeviceConfig {
            preferred_gpu: PreferredGpuProvider::Cuda,
            ..Default::default()
        };
        assert_eq!(gpu_candidates_for(&cuda, None), vec![GpuCandidate::Cuda]);
        let dml = DeviceConfig {
            preferred_gpu: PreferredGpuProvider::DirectMl,
            ..Default::default()
        };
        assert_eq!(gpu_candidates_for(&dml, None), vec![GpuCandidate::DirectMl]);
    }

    #[test]
    fn cuda_runtime_requires_fp32_deferred_cudnn_engines() {
        let dir = std::env::temp_dir().join(format!("voxsten-cudnn-{}", crate::new_id()));
        fs::create_dir_all(&dir).unwrap();
        for name in CUDA13_DLLS {
            fs::write(dir.join(name), []).unwrap();
        }
        assert!(is_cuda_runtime_installed(&dir));
        for name in ["cudnn_ext64_9.dll", "cudnn_engines_tensor_ir64_9.dll"] {
            fs::remove_file(dir.join(name)).unwrap();
            assert!(!is_cuda_runtime_installed(&dir), "must require {name}");
            fs::write(dir.join(name), []).unwrap();
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(windows))]
    #[test]
    fn verify_cuda_runtime_reports_unsupported_platform_instead_of_fake_success() {
        let err = verify_cuda_runtime(Path::new("nonexistent-cuda-runtime"), 0)
            .expect_err("non-Windows must not claim CUDA verification succeeded");
        assert!(
            err.to_string().contains("Windows"),
            "error must state the platform requirement: {err}"
        );
    }

    /// Real Windows/RTX acceptance. Requires an isolated app-data directory and
    /// verified weights; it fails (never silently passes) if the runtime falls
    /// back to CPU or the model is missing. The package harness in
    /// `scripts/verify-windows-runtime.ps1` exercises the same API end to end.
    #[cfg(windows)]
    #[test]
    #[ignore = "real Windows/RTX acceptance: needs VOXSTEN_CUDA_TEST_APPDATA and GIGAAM_TEST_MODELS"]
    fn cuda_runtime_live_verify_and_gpu_only_asr() {
        let app_data = PathBuf::from(
            std::env::var_os("VOXSTEN_CUDA_TEST_APPDATA")
                .expect("set VOXSTEN_CUDA_TEST_APPDATA to an isolated app-data directory"),
        );
        let models = PathBuf::from(
            std::env::var_os("GIGAAM_TEST_MODELS")
                .expect("set GIGAAM_TEST_MODELS to the verified GigaAM model directory"),
        );
        let dest = cuda_runtime_dir(&app_data);
        if !is_cuda_runtime_installed(&dest) {
            let res = install_cuda_runtime(&dest, |stage, dl, total| {
                println!("CUDA_INSTALL stage={stage} {dl}/{total}");
            })
            .expect("CUDA 13 runtime installation failed");
            println!("CUDA_INSTALL_DLLS={:?}", res.extracted_dlls);
        }
        assert!(is_cuda_runtime_installed(&dest), "CUDA runtime still missing");
        verify_cuda_runtime(&dest, 0)
            .expect("CUDA runtime must execute an ONNX tensor on the GPU");

        let model_name = std::env::var("VOXSTEN_CUDA_TEST_MODEL")
            .unwrap_or_else(|_| "v3_e2e_ctc.onnx".to_string());
        let asr_model = models.join(&model_name);
        assert!(
            asr_model.is_file(),
            "verified weights are required at {}",
            asr_model.display()
        );
        let cfg = DeviceConfig {
            mode: DeviceMode::GpuOnly,
            preferred_gpu: PreferredGpuProvider::Cuda,
            ..Default::default()
        };
        let mut built = build_asr_session(&asr_model, &cfg, Some(&dest), None, None)
            .expect("GPU-only CUDA ASR session must be built");
        println!(
            "CUDA_SESSION provider={} device={} cold_ms={} fallback={:?}",
            built.provider, built.device_name, built.cold_load_ms, built.fallback_reason
        );
        assert_eq!(built.provider, "CUDAExecutionProvider");
        assert!(
            built.fallback_reason.is_none(),
            "GPU-only must not report a fallback: {:?}",
            built.fallback_reason
        );
        // The small runtime probe has no convolution. Exercise the exact
        // live chunk shapes that failed in the encoder's first Conv1d.
        for frames in [131usize, 259, 336, 423, 131] {
            let features = ort::value::Tensor::from_array((
                [1usize, 64, frames],
                vec![0f32; 64 * frames].into_boxed_slice(),
            ))
            .unwrap();
            let lengths = ort::value::Tensor::from_array(([1usize], vec![frames as i64])).unwrap();
            built
                .session
                .run(ort::inputs![
                    "features" => features,
                    "feature_lengths" => lengths,
                ])
                .unwrap_or_else(|err| panic!("CUDA Conv failed at {frames} frames: {err}"));
            println!("CUDA_CONV_PASS frames={frames}");
        }
    }
}
