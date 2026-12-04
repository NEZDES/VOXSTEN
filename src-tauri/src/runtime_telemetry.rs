//! Lightweight runtime telemetry for the workstation UI.
//!
//! A single background sampler refreshes CPU/RAM every two seconds with a
//! persistent [`sysinfo::System`]. GPU metrics come from NVIDIA NVML loaded
//! dynamically on Windows; DirectML, non-NVIDIA and unsupported hosts report
//! `null` instead of guessing. The Tauri command only reads the cached sample
//! plus the engine-activity state, so polling never blocks inference and never
//! launches helper processes.
//!
//! Units and normalization:
//! - `process_ram_mb` is MiB (1 MiB = 1024 * 1024 bytes).
//! - `gpu_vram_used_mb` / `gpu_vram_total_mb` are MiB.
//! - `cpu_utilization_percent` is 0-100 over total logical CPU capacity
//!   (`sysinfo` global average), not a per-core value. The first sample is
//!   `null` because CPU usage is a delta and needs a baseline interval.
//! - `gpu_utilization_percent` is device-wide NVML utilization, not the
//!   process share.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, OnceLock,
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::gpu_runtime::{AsrRunTelemetry, DeviceMode};

const SAMPLE_INTERVAL_MS: u64 = 2_000;
const SLEEP_STEP_MS: u64 = 200;
const MIB: u64 = 1024 * 1024;
const CPU_VAD_PROVIDER: &str = "CPUExecutionProvider";

/// Provenance of the engine activity fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionState {
    /// No engine activity since launch, or activity was cleared by a cancel.
    #[default]
    Idle,
    /// A model/session is being loaded; provider fields are not verified yet.
    Loading,
    /// Inference is executing with the reported provider.
    Running,
    /// No engine is executing; the fields describe the last completed run.
    LastRun,
    /// The engine could not be verified (for example a load failure).
    Unavailable,
}

/// Exact shared IPC schema. `None` serializes as `null`; unknown values stay
/// `null` rather than being guessed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RuntimeTelemetry {
    pub sampled_at_ms: i64,
    pub cpu_utilization_percent: Option<f64>,
    pub process_ram_mb: Option<u64>,
    pub gpu_utilization_percent: Option<u32>,
    pub gpu_vram_used_mb: Option<u64>,
    pub gpu_vram_total_mb: Option<u64>,
    pub gpu_device: Option<String>,
    pub selected_mode: String,
    pub selected_model: Option<String>,
    pub active_model: Option<String>,
    pub execution_provider: Option<String>,
    pub execution_backend: Option<String>,
    pub execution_device: Option<String>,
    pub hybrid_execution: Option<bool>,
    pub vad_provider: Option<String>,
    pub fallback_reason: Option<String>,
    pub execution_state: ExecutionState,
}

/// Dynamic fields written by the sampler thread.
#[derive(Clone, Debug, Default, PartialEq)]
struct TelemetrySample {
    sampled_at_ms: i64,
    cpu_utilization_percent: Option<f64>,
    process_ram_mb: Option<u64>,
    gpu_index: Option<u32>,
    gpu_utilization_percent: Option<u32>,
    gpu_vram_used_mb: Option<u64>,
    gpu_vram_total_mb: Option<u64>,
    gpu_device: Option<String>,
}

/// Verified engine activity. Only fields sourced from an actual session are
/// populated; provider availability alone never fills these in.
#[derive(Clone, Debug, PartialEq)]
struct Activity {
    state: ExecutionState,
    model: Option<String>,
    backend: Option<String>,
    provider: Option<String>,
    device: Option<String>,
    hybrid: Option<bool>,
    vad: Option<String>,
    fallback: Option<String>,
    gpu_index: Option<u32>,
}

impl Activity {
    fn idle() -> Self {
        Self {
            state: ExecutionState::Idle,
            model: None,
            backend: None,
            provider: None,
            device: None,
            hybrid: None,
            vad: None,
            fallback: None,
            gpu_index: None,
        }
    }
}

#[derive(Clone, Debug)]
struct GpuReading {
    index: u32,
    utilization_percent: u32,
    vram_used_mb: u64,
    vram_total_mb: u64,
    device: String,
}

struct Sampler {
    stop: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
}

static ACTIVITY: OnceLock<Mutex<Activity>> = OnceLock::new();
static SAMPLE: OnceLock<Mutex<TelemetrySample>> = OnceLock::new();
static SAMPLER: OnceLock<Mutex<Option<Sampler>>> = OnceLock::new();

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn bytes_to_mib(bytes: u64) -> u64 {
    bytes / MIB
}

/// Serializes the selected [`DeviceMode`] with the same names as its serde
/// representation (`auto`, `gpu_only`, `cpu_only`).
pub fn mode_label(mode: DeviceMode) -> &'static str {
    match mode {
        DeviceMode::Auto => "auto",
        DeviceMode::GpuOnly => "gpu_only",
        DeviceMode::CpuOnly => "cpu_only",
    }
}

/// NVML is only meaningful for the CUDA provider. DirectML and CPU sessions
/// intentionally produce no GPU index, so their GPU fields stay `null`.
fn gpu_index_for(provider: &str, cuda_device_id: i32) -> Option<u32> {
    (cuda_device_id >= 0 && provider.to_ascii_lowercase().contains("cuda"))
        .then_some(cuda_device_id as u32)
}

fn transition_begin(model: &str) -> Activity {
    Activity {
        state: ExecutionState::Loading,
        model: Some(model.to_string()),
        ..Activity::idle()
    }
}

fn transition_running_unknown(model: &str) -> Activity {
    Activity {
        state: ExecutionState::Running,
        model: Some(model.to_string()),
        ..Activity::idle()
    }
}

fn transition_running(
    model: &str,
    backend: &str,
    provider: &str,
    device: &str,
    fallback: Option<&str>,
    cuda_device_id: i32,
) -> Activity {
    Activity {
        state: ExecutionState::Running,
        model: Some(model.to_string()),
        backend: Some(backend.to_string()),
        provider: Some(provider.to_string()),
        device: Some(device.to_string()),
        // Matches `AsrRunTelemetry`: GPU ASR with the CPU VAD.
        hybrid: Some(provider != CPU_VAD_PROVIDER),
        vad: Some(CPU_VAD_PROVIDER.to_string()),
        fallback: fallback.map(|value| value.to_string()),
        gpu_index: gpu_index_for(provider, cuda_device_id),
    }
}

fn transition_last_run(telemetry: &AsrRunTelemetry, cuda_device_id: i32) -> Activity {
    Activity {
        state: ExecutionState::LastRun,
        model: Some(telemetry.variant_id.clone()),
        backend: Some(telemetry.backend.clone()),
        provider: Some(telemetry.provider.clone()),
        device: Some(telemetry.device_name.clone()),
        hybrid: Some(telemetry.hybrid_execution),
        vad: Some(telemetry.vad_provider.clone()),
        fallback: telemetry.fallback_reason.clone(),
        gpu_index: gpu_index_for(&telemetry.provider, cuda_device_id),
    }
}

fn transition_finish(previous: &Activity) -> Activity {
    let mut next = previous.clone();
    if next.state == ExecutionState::Running {
        next.state = ExecutionState::LastRun;
    }
    next
}

fn transition_unavailable(reason: &str) -> Activity {
    Activity {
        state: ExecutionState::Unavailable,
        fallback: Some(reason.to_string()),
        ..Activity::idle()
    }
}

fn activity() -> &'static Mutex<Activity> {
    ACTIVITY.get_or_init(|| Mutex::new(Activity::idle()))
}

fn sample_store() -> &'static Mutex<TelemetrySample> {
    SAMPLE.get_or_init(|| Mutex::new(TelemetrySample::default()))
}

fn sampler_slot() -> &'static Mutex<Option<Sampler>> {
    SAMPLER.get_or_init(|| Mutex::new(None))
}

fn set_activity(next: Activity) {
    let mut guard = match activity().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    *guard = next;
}

fn publish_sample(sample: TelemetrySample) {
    let mut guard = match sample_store().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    *guard = sample;
}

fn activity_gpu_index() -> Option<u32> {
    let guard = match activity().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.gpu_index
}

/// Marks a model/session load as started. Previous active engine fields are
/// dropped so they cannot be attributed to the new session.
pub fn begin_run(model: &str) {
    set_activity(transition_begin(model));
}

/// Marks an external/sidecar run as executing before its provider is known.
/// Provider-specific fields stay `null` until the run reports them.
pub fn mark_running_unknown(model: &str) {
    set_activity(transition_running_unknown(model));
}

/// Marks a native session as executing with the verified provider/device.
pub fn mark_running(
    model: &str,
    backend: &str,
    provider: &str,
    device: &str,
    fallback: Option<&str>,
    cuda_device_id: i32,
) {
    set_activity(transition_running(
        model,
        backend,
        provider,
        device,
        fallback,
        cuda_device_id,
    ));
}

/// Records the actual telemetry of a completed run, reusing its
/// `hybrid_execution` / `vad_provider` values instead of inventing a split.
pub fn record_last_run(telemetry: &AsrRunTelemetry, cuda_device_id: i32) {
    set_activity(transition_last_run(telemetry, cuda_device_id));
}

/// Promotes a still-running session to `last_run` when it stops normally.
pub fn finish_run() {
    let mut guard = match activity().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    let next = transition_finish(&guard);
    *guard = next;
}

/// Clears activity after a cancellation. The fields no longer describe any
/// engine, and `execution_state` makes that provenance explicit.
pub fn clear_activity() {
    set_activity(Activity::idle());
}

/// Marks the engine as unverifiable after a failure, keeping the reason.
pub fn mark_unavailable(reason: &str) {
    set_activity(transition_unavailable(reason));
}

/// Starts the single persistent sampler. Idempotent; never spawns a second
/// thread while one is alive.
pub fn init() {
    let slot = sampler_slot();
    let mut guard = match slot.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    if guard.is_some() {
        return;
    }
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    if let Ok(join) = std::thread::Builder::new()
        .name("runtime-telemetry".to_string())
        .spawn(move || sampler_loop(thread_stop))
    {
        *guard = Some(Sampler {
            stop,
            join: Some(join),
        });
    }
}

/// Stops and joins the sampler. Called from the window-destroyed hook so the
/// thread cannot outlive the application.
pub fn shutdown() {
    let Some(slot) = SAMPLER.get() else {
        return;
    };
    let mut guard = match slot.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    if let Some(mut sampler) = guard.take() {
        sampler.stop.store(true, Ordering::Relaxed);
        if let Some(join) = sampler.join.take() {
            let _ = join.join();
        }
    }
}

/// Builds the command response from the cached sample and current activity.
/// This is a lock-and-clone path only: no sysinfo, NVML or subprocess calls.
pub fn snapshot(selected_mode: &str, selected_model: Option<&str>) -> RuntimeTelemetry {
    let activity = {
        let guard = match activity().lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.clone()
    };
    let mut sample = {
        let guard = match sample_store().lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.clone()
    };
    if sample.sampled_at_ms == 0 {
        sample.sampled_at_ms = now_ms();
    }
    build_telemetry(&sample, &activity, selected_mode, selected_model)
}

fn build_telemetry(
    sample: &TelemetrySample,
    activity: &Activity,
    selected_mode: &str,
    selected_model: Option<&str>,
) -> RuntimeTelemetry {
    // Only expose GPU values when the sampler read the same device the engine
    // actually used. This prevents a stale or GPU-0 reading from being
    // attributed to a different CUDA ordinal.
    let gpu_matches = sample.gpu_index.is_some() && sample.gpu_index == activity.gpu_index;
    let (gpu_utilization_percent, gpu_vram_used_mb, gpu_vram_total_mb, gpu_device) = if gpu_matches
    {
        (
            sample.gpu_utilization_percent,
            sample.gpu_vram_used_mb,
            sample.gpu_vram_total_mb,
            sample.gpu_device.clone(),
        )
    } else {
        (None, None, None, None)
    };
    RuntimeTelemetry {
        sampled_at_ms: sample.sampled_at_ms,
        cpu_utilization_percent: sample.cpu_utilization_percent,
        process_ram_mb: sample.process_ram_mb,
        gpu_utilization_percent,
        gpu_vram_used_mb,
        gpu_vram_total_mb,
        gpu_device,
        selected_mode: selected_mode.to_string(),
        selected_model: selected_model.map(|value| value.to_string()),
        active_model: activity.model.clone(),
        execution_provider: activity.provider.clone(),
        execution_backend: activity.backend.clone(),
        execution_device: activity.device.clone(),
        hybrid_execution: activity.hybrid,
        vad_provider: activity.vad.clone(),
        fallback_reason: activity.fallback.clone(),
        execution_state: activity.state,
    }
}

fn sampler_loop(stop: Arc<AtomicBool>) {
    let mut system = System::new();
    // Baseline refresh populates the CPU list; the first published sample
    // intentionally reports CPU as unavailable because usage needs a delta.
    system.refresh_cpu_usage();
    let pid = Pid::from_u32(std::process::id());
    let nvml = nvml::Nvml::load();
    publish_sample(collect_sample(
        &mut system,
        pid,
        &nvml,
        activity_gpu_index(),
        false,
    ));
    while !wait_for_next_tick(&stop) {
        system.refresh_cpu_usage();
        publish_sample(collect_sample(
            &mut system,
            pid,
            &nvml,
            activity_gpu_index(),
            true,
        ));
    }
}

/// Sleeps in small steps so shutdown is observed promptly. Returns `true` when
/// a stop was requested.
fn wait_for_next_tick(stop: &AtomicBool) -> bool {
    let mut waited = 0u64;
    while waited < SAMPLE_INTERVAL_MS {
        if stop.load(Ordering::Relaxed) {
            return true;
        }
        let step = SLEEP_STEP_MS.min(SAMPLE_INTERVAL_MS - waited);
        std::thread::sleep(Duration::from_millis(step));
        waited += step;
    }
    stop.load(Ordering::Relaxed)
}

fn collect_sample(
    system: &mut System,
    pid: Pid,
    nvml: &Option<nvml::Nvml>,
    gpu_index: Option<u32>,
    cpu_available: bool,
) -> TelemetrySample {
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );
    let process_ram_mb = system
        .process(pid)
        .map(|process| bytes_to_mib(process.memory()));
    let cpu_utilization_percent = if cpu_available {
        let usage = system.global_cpu_usage();
        usage
            .is_finite()
            .then(|| (f64::from(usage).clamp(0.0, 100.0) * 10.0).round() / 10.0)
    } else {
        None
    };
    let reading = gpu_index.and_then(|index| nvml.as_ref().and_then(|nvml| nvml.read(index)));
    match reading {
        Some(reading) => TelemetrySample {
            sampled_at_ms: now_ms(),
            cpu_utilization_percent,
            process_ram_mb,
            gpu_index: Some(reading.index),
            gpu_utilization_percent: Some(reading.utilization_percent),
            gpu_vram_used_mb: Some(reading.vram_used_mb),
            gpu_vram_total_mb: Some(reading.vram_total_mb),
            gpu_device: Some(reading.device),
        },
        None => TelemetrySample {
            sampled_at_ms: now_ms(),
            cpu_utilization_percent,
            process_ram_mb,
            gpu_index: None,
            gpu_utilization_percent: None,
            gpu_vram_used_mb: None,
            gpu_vram_total_mb: None,
            gpu_device: None,
        },
    }
}

#[cfg(windows)]
mod nvml {
    use super::GpuReading;
    use std::ffi::{c_void, CStr};
    use std::os::raw::{c_char, c_int, c_uint, c_ulonglong};

    #[repr(C)]
    struct NvmlUtilization {
        gpu: c_uint,
        memory: c_uint,
    }

    #[repr(C)]
    struct NvmlMemory {
        total: c_ulonglong,
        free: c_ulonglong,
        used: c_ulonglong,
    }

    type NvmlInit = unsafe extern "C" fn() -> c_int;
    type NvmlShutdown = unsafe extern "C" fn() -> c_int;
    type NvmlDeviceGetCount = unsafe extern "C" fn(*mut c_uint) -> c_int;
    type NvmlDeviceGetHandleByIndex = unsafe extern "C" fn(c_uint, *mut *mut c_void) -> c_int;
    type NvmlDeviceGetName = unsafe extern "C" fn(*mut c_void, *mut c_char, c_uint) -> c_int;
    type NvmlDeviceGetUtilizationRates =
        unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> c_int;
    type NvmlDeviceGetMemoryInfo = unsafe extern "C" fn(*mut c_void, *mut NvmlMemory) -> c_int;
    type NvmlHandleByPciBusId = unsafe extern "C" fn(*const c_char, *mut *mut c_void) -> c_int;
    type CuInit = unsafe extern "system" fn(c_uint) -> c_int;
    type CuDeviceGet = unsafe extern "system" fn(*mut c_int, c_int) -> c_int;
    type CuDevicePciBusId = unsafe extern "system" fn(*mut c_char, c_int, c_int) -> c_int;

    pub struct Nvml {
        // Kept alive for as long as any copied function pointer is callable.
        _lib: libloading::Library,
        _cuda_lib: libloading::Library,
        cuda_device: CuDeviceGet,
        cuda_pci: CuDevicePciBusId,
        handle_by_pci: NvmlHandleByPciBusId,
        get_count: NvmlDeviceGetCount,
        get_handle: NvmlDeviceGetHandleByIndex,
        get_name: NvmlDeviceGetName,
        get_utilization: NvmlDeviceGetUtilizationRates,
        get_memory: NvmlDeviceGetMemoryInfo,
        shutdown: NvmlShutdown,
    }

    fn load_symbol<T: Copy + 'static>(lib: &libloading::Library, names: &[&[u8]]) -> Option<T> {
        for name in names {
            // SAFETY: the symbol comes from `lib`, which is retained by `Nvml`
            // for the lifetime of every copied function pointer.
            if let Ok(symbol) = unsafe { lib.get::<T>(*name) } {
                return Some(*symbol);
            }
        }
        None
    }

    impl Nvml {
        pub fn load() -> Option<Self> {
            // SAFETY: normal dynamic-library load; the handle is retained.
            let lib = unsafe { libloading::Library::new("nvml.dll") }.ok()?;
            // CUDA and NVML ordinal ordering can differ. Resolve the actual
            // CUDA device's PCI identity rather than borrowing NVML GPU 0.
            let cuda_lib = unsafe { libloading::Library::new("nvcuda.dll") }.ok()?;
            let cuda_init: CuInit = load_symbol(&cuda_lib, &[b"cuInit\0"])?;
            let cuda_device: CuDeviceGet = load_symbol(&cuda_lib, &[b"cuDeviceGet\0"])?;
            let cuda_pci: CuDevicePciBusId = load_symbol(&cuda_lib, &[b"cuDeviceGetPCIBusId\0"])?;
            let handle_by_pci: NvmlHandleByPciBusId = load_symbol(&lib, &[b"nvmlDeviceGetHandleByPciBusId_v2\0", b"nvmlDeviceGetHandleByPciBusId\0"])?;
            if unsafe { cuda_init(0) } != 0 { return None; }
            let init: NvmlInit = load_symbol(&lib, &[b"nvmlInit_v2\0", b"nvmlInit\0"])?;
            let shutdown: NvmlShutdown = load_symbol(&lib, &[b"nvmlShutdown\0"])?;
            let get_count: NvmlDeviceGetCount =
                load_symbol(&lib, &[b"nvmlDeviceGetCount_v2\0", b"nvmlDeviceGetCount\0"])?;
            let get_handle: NvmlDeviceGetHandleByIndex = load_symbol(
                &lib,
                &[
                    b"nvmlDeviceGetHandleByIndex_v2\0",
                    b"nvmlDeviceGetHandleByIndex\0",
                ],
            )?;
            let get_name: NvmlDeviceGetName =
                load_symbol(&lib, &[b"nvmlDeviceGetName\0"])?;
            let get_utilization: NvmlDeviceGetUtilizationRates =
                load_symbol(&lib, &[b"nvmlDeviceGetUtilizationRates\0"])?;
            let get_memory: NvmlDeviceGetMemoryInfo =
                load_symbol(&lib, &[b"nvmlDeviceGetMemoryInfo\0"])?;
            // SAFETY: entry point resolved from the loaded library.
            if unsafe { init() } != 0 {
                return None;
            }
            Some(Self {
                _lib: lib,
                _cuda_lib: cuda_lib,
                cuda_device,
                cuda_pci,
                handle_by_pci,
                get_count,
                get_handle,
                get_name,
                get_utilization,
                get_memory,
                shutdown,
            })
        }

        pub fn read(&self, index: u32) -> Option<GpuReading> {
            let mut count: c_uint = 0;
            // SAFETY: NVML is initialized and every pointer references a valid
            // stack value for the duration of the call.
            if unsafe { (self.get_count)(&mut count) } != 0 || index >= count {
                return None;
            }
            let mut cuda_device: c_int = 0;
            let mut pci_bus_id = [0 as c_char; 32];
            if unsafe { (self.cuda_device)(&mut cuda_device, index as c_int) } != 0
                || unsafe { (self.cuda_pci)(pci_bus_id.as_mut_ptr(), pci_bus_id.len() as c_int, cuda_device) } != 0 {
                return None;
            }
            let mut handle: *mut c_void = std::ptr::null_mut();
            if unsafe { (self.handle_by_pci)(pci_bus_id.as_ptr(), &mut handle) } != 0 || handle.is_null() {
                return None;
            }
            let mut utilization = NvmlUtilization { gpu: 0, memory: 0 };
            if unsafe { (self.get_utilization)(handle, &mut utilization) } != 0 {
                return None;
            }
            let mut memory = NvmlMemory {
                total: 0,
                free: 0,
                used: 0,
            };
            if unsafe { (self.get_memory)(handle, &mut memory) } != 0 {
                return None;
            }
            let mut name = [0 as c_char; 128];
            if unsafe { (self.get_name)(handle, name.as_mut_ptr(), name.len() as c_uint) } != 0 {
                return None;
            }
            let device = unsafe { CStr::from_ptr(name.as_ptr()) }
                .to_string_lossy()
                .into_owned();
            Some(GpuReading {
                index,
                utilization_percent: utilization.gpu.min(100),
                vram_used_mb: super::bytes_to_mib(memory.used),
                vram_total_mb: super::bytes_to_mib(memory.total),
                device,
            })
        }
    }

    impl Drop for Nvml {
        fn drop(&mut self) {
            // SAFETY: balanced with the successful `nvmlInit_v2` in `load`.
            unsafe { (self.shutdown)() };
        }
    }
}

#[cfg(not(windows))]
mod nvml {
    use super::GpuReading;

    /// Non-NVIDIA hosts have no NVML surface; every GPU field stays `null`.
    pub struct Nvml;

    impl Nvml {
        pub fn load() -> Option<Self> {
            None
        }

        pub fn read(&self, _index: u32) -> Option<GpuReading> {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_telemetry() -> AsrRunTelemetry {
        AsrRunTelemetry {
            transcription_id: Some("t1".to_string()),
            variant_id: "v3_ctc.int8".to_string(),
            backend: "native-ort".to_string(),
            provider: "CUDAExecutionProvider".to_string(),
            device_name: "NVIDIA GeForce RTX 3060".to_string(),
            precision: "INT8".to_string(),
            device_mode: DeviceMode::Auto,
            fallback_reason: None,
            audio_duration_s: 1.0,
            cold_load_ms: 0,
            process_ms: 0,
            rtf: 0.0,
            peak_vram_mb: None,
            peak_ram_mb: None,
            gpu_nodes: 0,
            cpu_nodes: 0,
            hybrid_execution: true,
            vad_provider: CPU_VAD_PROVIDER.to_string(),
            profile_path: None,
            created_at_ms: 0,
        }
    }

    fn sample_with_gpu(index: u32, utilization: u32) -> TelemetrySample {
        TelemetrySample {
            sampled_at_ms: 1_700_000_000_000,
            cpu_utilization_percent: Some(12.5),
            process_ram_mb: Some(256),
            gpu_index: Some(index),
            gpu_utilization_percent: Some(utilization),
            gpu_vram_used_mb: Some(1024),
            gpu_vram_total_mb: Some(8192),
            gpu_device: Some("NVIDIA GeForce RTX 3060".to_string()),
        }
    }

    #[test]
    fn mode_labels_match_contract() {
        assert_eq!(mode_label(DeviceMode::Auto), "auto");
        assert_eq!(mode_label(DeviceMode::GpuOnly), "gpu_only");
        assert_eq!(mode_label(DeviceMode::CpuOnly), "cpu_only");
    }

    #[test]
    fn gpu_index_only_for_cuda() {
        assert_eq!(gpu_index_for("CUDAExecutionProvider", 1), Some(1));
        assert_eq!(gpu_index_for("DmlExecutionProvider", 0), None);
        assert_eq!(gpu_index_for("CPUExecutionProvider", 0), None);
        assert_eq!(gpu_index_for("CUDAExecutionProvider", -1), None);
    }

    #[test]
    fn begin_run_clears_previous_engine_fields() {
        let previous = transition_last_run(&sample_telemetry(), 0);
        let next = transition_begin("v3_e2e_ctc.int8");
        assert_eq!(next.state, ExecutionState::Loading);
        assert_eq!(next.model.as_deref(), Some("v3_e2e_ctc.int8"));
        assert!(next.provider.is_none());
        assert!(next.backend.is_none());
        assert!(next.device.is_none());
        assert!(next.hybrid.is_none());
        assert!(next.gpu_index.is_none());
        assert!(previous.provider.is_some());
    }

    #[test]
    fn last_run_preserves_telemetry_hybrid_and_vad() {
        let activity = transition_last_run(&sample_telemetry(), 1);
        assert_eq!(activity.state, ExecutionState::LastRun);
        assert_eq!(activity.hybrid, Some(true));
        assert_eq!(activity.vad.as_deref(), Some(CPU_VAD_PROVIDER));
        assert_eq!(activity.gpu_index, Some(1));
        assert_eq!(activity.fallback, None);
    }

    #[test]
    fn running_uses_actual_provider_and_cpu_vad() {
        let activity = transition_running(
            "v3_ctc.int8",
            "native-ort",
            "CUDAExecutionProvider",
            "NVIDIA GeForce RTX 3060",
            None,
            2,
        );
        assert_eq!(activity.state, ExecutionState::Running);
        assert_eq!(activity.provider.as_deref(), Some("CUDAExecutionProvider"));
        assert_eq!(activity.hybrid, Some(true));
        assert_eq!(activity.vad.as_deref(), Some(CPU_VAD_PROVIDER));
        assert_eq!(activity.gpu_index, Some(2));
    }

    #[test]
    fn directml_reports_no_nvml_index() {
        let activity = transition_running(
            "v3_ctc.int8",
            "native-ort",
            "DmlExecutionProvider",
            "Windows DirectML GPU",
            None,
            0,
        );
        assert_eq!(activity.gpu_index, None);
        assert_eq!(activity.hybrid, Some(true));
    }

    #[test]
    fn finish_promotes_only_running() {
        let running = transition_running_unknown("v3_ctc.int8");
        assert_eq!(transition_finish(&running).state, ExecutionState::LastRun);

        let last = transition_last_run(&sample_telemetry(), 0);
        assert_eq!(transition_finish(&last).state, ExecutionState::LastRun);

        let idle = Activity::idle();
        assert_eq!(transition_finish(&idle).state, ExecutionState::Idle);
    }

    #[test]
    fn clear_activity_drops_engine_fields() {
        let cleared = transition_begin("v3_ctc.int8");
        assert!(cleared.model.is_some());
        let idle = Activity::idle();
        assert_eq!(idle.state, ExecutionState::Idle);
        assert!(idle.model.is_none());
        assert!(idle.provider.is_none());
        assert!(idle.gpu_index.is_none());
    }

    #[test]
    fn unavailable_keeps_reason_without_engine() {
        let activity = transition_unavailable("model load failed");
        assert_eq!(activity.state, ExecutionState::Unavailable);
        assert_eq!(activity.fallback.as_deref(), Some("model load failed"));
        assert!(activity.provider.is_none());
        assert!(activity.model.is_none());
    }

    #[test]
    fn snapshot_masks_gpu_for_mismatched_index() {
        let activity = transition_running(
            "v3_ctc.int8",
            "native-ort",
            "CUDAExecutionProvider",
            "NVIDIA GeForce RTX 3060",
            None,
            1,
        );
        let telemetry = build_telemetry(
            &sample_with_gpu(0, 55),
            &activity,
            "auto",
            Some("v3_e2e_ctc.int8"),
        );
        assert_eq!(telemetry.gpu_utilization_percent, None);
        assert_eq!(telemetry.gpu_vram_used_mb, None);
        assert_eq!(telemetry.gpu_device, None);
        assert_eq!(
            telemetry.execution_provider.as_deref(),
            Some("CUDAExecutionProvider")
        );
    }

    #[test]
    fn snapshot_exposes_matching_gpu_metrics() {
        let activity = transition_running(
            "v3_ctc.int8",
            "native-ort",
            "CUDAExecutionProvider",
            "NVIDIA GeForce RTX 3060",
            None,
            0,
        );
        let telemetry =
            build_telemetry(&sample_with_gpu(0, 55), &activity, "gpu_only", None);
        assert_eq!(telemetry.gpu_utilization_percent, Some(55));
        assert_eq!(telemetry.gpu_vram_used_mb, Some(1024));
        assert_eq!(telemetry.gpu_vram_total_mb, Some(8192));
        assert_eq!(
            telemetry.gpu_device.as_deref(),
            Some("NVIDIA GeForce RTX 3060")
        );
        assert_eq!(telemetry.execution_state, ExecutionState::Running);
    }

    #[test]
    fn snapshot_keeps_selected_and_active_models_distinct() {
        let activity = transition_last_run(&sample_telemetry(), 0);
        let telemetry = build_telemetry(
            &sample_with_gpu(0, 10),
            &activity,
            "auto",
            Some("v3_e2e_ctc.int8"),
        );
        assert_eq!(telemetry.selected_model.as_deref(), Some("v3_e2e_ctc.int8"));
        assert_eq!(telemetry.active_model.as_deref(), Some("v3_ctc.int8"));
        assert_eq!(telemetry.selected_mode, "auto");
        assert_eq!(telemetry.execution_state, ExecutionState::LastRun);
    }

    #[test]
    fn idle_snapshot_keeps_selection_but_has_no_active_engine() {
        let telemetry = build_telemetry(
            &sample_with_gpu(0, 0),
            &Activity::idle(),
            "cpu_only",
            Some("v3_ctc.int8"),
        );
        assert_eq!(telemetry.execution_state, ExecutionState::Idle);
        assert_eq!(telemetry.selected_model.as_deref(), Some("v3_ctc.int8"));
        assert!(telemetry.active_model.is_none());
        assert!(telemetry.execution_provider.is_none());
        assert!(telemetry.gpu_device.is_none());
        assert!(telemetry.gpu_utilization_percent.is_none());
    }

    #[test]
    fn serialized_shape_matches_shared_contract() {
        let telemetry = build_telemetry(
            &sample_with_gpu(0, 42),
            &transition_last_run(&sample_telemetry(), 0),
            "auto",
            Some("v3_e2e_ctc.int8"),
        );
        let value = serde_json::to_value(&telemetry).expect("telemetry serializes");
        for key in [
            "sampled_at_ms",
            "cpu_utilization_percent",
            "process_ram_mb",
            "gpu_utilization_percent",
            "gpu_vram_used_mb",
            "gpu_vram_total_mb",
            "gpu_device",
            "selected_mode",
            "selected_model",
            "active_model",
            "execution_provider",
            "execution_backend",
            "execution_device",
            "hybrid_execution",
            "vad_provider",
            "fallback_reason",
            "execution_state",
        ] {
            assert!(value.get(key).is_some(), "missing contract field {key}");
        }
        assert_eq!(
            value["execution_state"].as_str(),
            Some("last_run"),
            "last-run provenance must be explicit"
        );
        assert_eq!(value["selected_mode"].as_str(), Some("auto"));
        assert_eq!(value["selected_model"].as_str(), Some("v3_e2e_ctc.int8"));
        assert_eq!(value["active_model"].as_str(), Some("v3_ctc.int8"));
        assert_eq!(
            value["execution_provider"].as_str(),
            Some("CUDAExecutionProvider")
        );
        assert_eq!(value["hybrid_execution"].as_bool(), Some(true));
        assert_eq!(value["vad_provider"].as_str(), Some(CPU_VAD_PROVIDER));
        assert!(value["fallback_reason"].is_null());
    }

    #[test]
    fn bytes_convert_to_mib() {
        assert_eq!(bytes_to_mib(0), 0);
        assert_eq!(bytes_to_mib(MIB), 1);
        assert_eq!(bytes_to_mib(1_500_000), 1);
        assert_eq!(bytes_to_mib(8 * MIB), 8);
    }
}
