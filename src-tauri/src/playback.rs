//! Pure Rust audio playback using `crate::streaming::open_audio_blocks` and
//! Windows WASAPI shared-mode render (`Direction::Render`, `autoconvert = true`).

use std::{
    path::PathBuf,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use wasapi::{
    DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat, deinitialize, initialize_mta,
};

use crate::{
    service::EventSink,
    streaming::{AudioBlockSource, open_audio_blocks},
};

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct PlaybackStatus {
    pub path: Option<String>,
    pub playing: bool,
    pub position_seconds: f64,
    pub duration_seconds: f64,
    pub error: Option<String>,
}

struct SharedState {
    path: Option<String>,
    playing: AtomicBool,
    stop_requested: AtomicBool,
    position_frames: AtomicU64,
    duration_frames: AtomicU64,
    sample_rate: AtomicU64,
    seek_target_frames: Mutex<Option<u64>>,
    error: Mutex<Option<String>>,
    wake: (Mutex<bool>, Condvar),
}

impl SharedState {
    fn new() -> Self {
        Self {
            path: None,
            playing: AtomicBool::new(false),
            stop_requested: AtomicBool::new(false),
            position_frames: AtomicU64::new(0),
            duration_frames: AtomicU64::new(0),
            sample_rate: AtomicU64::new(48_000),
            seek_target_frames: Mutex::new(None),
            error: Mutex::new(None),
            wake: (Mutex::new(false), Condvar::new()),
        }
    }

    fn status(&self) -> PlaybackStatus {
        let rate = self.sample_rate.load(Ordering::Acquire).max(1) as f64;
        let pos = self.position_frames.load(Ordering::Acquire) as f64 / rate;
        let dur = self.duration_frames.load(Ordering::Acquire) as f64 / rate;
        PlaybackStatus {
            path: self.path.clone(),
            playing: self.playing.load(Ordering::Acquire),
            position_seconds: pos.min(dur.max(pos)),
            duration_seconds: dur,
            error: self.error.lock().unwrap_or_else(|e| e.into_inner()).clone(),
        }
    }

    fn notify_worker(&self) {
        let (lock, cvar) = &self.wake;
        if let Ok(mut guard) = lock.lock() {
            *guard = true;
            cvar.notify_all();
        }
    }
}

pub struct AudioPlayer {
    sink: Arc<dyn EventSink>,
    state: Option<Arc<SharedState>>,
    thread: Option<JoinHandle<()>>,
}

impl AudioPlayer {
    pub fn new(sink: Arc<dyn EventSink>) -> Self {
        Self {
            sink,
            state: None,
            thread: None,
        }
    }

    pub fn open(&mut self, path: &str) -> Result<PlaybackStatus, String> {
        self.stop_worker();
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return Err("Путь к аудиофайлу пуст".into());
        }
        let pb = PathBuf::from(trimmed);
        if !pb.is_file() {
            return Err(format!("Аудиофайл не найден: {}", pb.display()));
        }

        let (sample_rate, total_frames) = probe_audio_geometry(&pb)?;
        let mut state = SharedState::new();
        state.path = Some(trimmed.to_owned());
        state.sample_rate.store(sample_rate as u64, Ordering::Release);
        state.duration_frames.store(total_frames, Ordering::Release);
        let shared = Arc::new(state);
        self.state = Some(shared.clone());

        let status = shared.status();
        self.emit_status(&status);
        Ok(status)
    }

    pub fn play(&mut self) -> Result<PlaybackStatus, String> {
        let shared = self
            .state
            .as_ref()
            .ok_or_else(|| "Сначала откройте аудиофайл".to_owned())?
            .clone();
        if shared.path.is_none() {
            return Err("Сначала откройте аудиофайл".into());
        }

        // Reset position to 0 if playback previously reached EOF
        let dur = shared.duration_frames.load(Ordering::Acquire);
        let pos = shared.position_frames.load(Ordering::Acquire);
        if dur > 0 && pos >= dur {
            shared.position_frames.store(0, Ordering::Release);
            *shared.seek_target_frames.lock().unwrap_or_else(|e| e.into_inner()) = Some(0);
        }

        *shared.error.lock().unwrap_or_else(|e| e.into_inner()) = None;
        shared.playing.store(true, Ordering::Release);

        let needs_spawn = match &self.thread {
            Some(handle) => handle.is_finished(),
            None => true,
        };
        if needs_spawn {
            if let Some(old) = self.thread.take() {
                let _ = old.join();
            }
            shared.stop_requested.store(false, Ordering::Release);
            let worker_state = shared.clone();
            let sink = self.sink.clone();
            let handle = thread::Builder::new()
                .name("voxsten-wasapi-playback".into())
                .spawn(move || render_worker(worker_state, sink))
                .map_err(|e| format!("Failed to start playback thread: {e}"))?;
            self.thread = Some(handle);
        } else {
            shared.notify_worker();
        }

        let status = shared.status();
        self.emit_status(&status);
        Ok(status)
    }

    pub fn pause(&mut self) -> Result<PlaybackStatus, String> {
        let shared = self
            .state
            .as_ref()
            .ok_or_else(|| "Нет активного воспроизведения".to_owned())?
            .clone();
        shared.playing.store(false, Ordering::Release);
        shared.notify_worker();
        let status = shared.status();
        self.emit_status(&status);
        Ok(status)
    }

    pub fn seek(&mut self, seconds: f64) -> Result<PlaybackStatus, String> {
        if !seconds.is_finite() {
            return Err("Некорректная позиция перемотки".into());
        }
        let shared = self
            .state
            .as_ref()
            .ok_or_else(|| "Сначала откройте аудиофайл".to_owned())?
            .clone();
        let rate = shared.sample_rate.load(Ordering::Acquire).max(1) as f64;
        let dur = shared.duration_frames.load(Ordering::Acquire);
        let target = ((seconds.max(0.0) * rate).round() as u64).min(dur);
        shared.position_frames.store(target, Ordering::Release);
        *shared.seek_target_frames.lock().unwrap_or_else(|e| e.into_inner()) = Some(target);
        shared.notify_worker();
        let status = shared.status();
        self.emit_status(&status);
        Ok(status)
    }

    pub fn stop(&mut self) -> Result<PlaybackStatus, String> {
        self.stop_worker();
        let status = if let Some(shared) = &self.state {
            shared.playing.store(false, Ordering::Release);
            shared.position_frames.store(0, Ordering::Release);
            shared.status()
        } else {
            PlaybackStatus::default()
        };
        self.emit_status(&status);
        Ok(status)
    }

    pub fn status(&self) -> PlaybackStatus {
        self.state
            .as_ref()
            .map(|s| s.status())
            .unwrap_or_default()
    }

    fn stop_worker(&mut self) {
        if let Some(shared) = &self.state {
            shared.playing.store(false, Ordering::Release);
            shared.stop_requested.store(true, Ordering::Release);
            shared.notify_worker();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }

    fn emit_status(&self, status: &PlaybackStatus) {
        if let Ok(val) = serde_json::to_value(status) {
            self.sink.emit("playback-status", val);
        }
    }
}

impl Drop for AudioPlayer {
    fn drop(&mut self) {
        self.stop_worker();
    }
}

pub fn probe_audio_geometry(path: &std::path::Path) -> Result<(usize, u64), String> {
    let mut source = open_audio_blocks(path).map_err(|e| format!("Не удалось открыть аудио: {e}"))?;
    let sample_rate = source.sample_rate();
    let total_frames = match source.total_frames_hint() {
        Some(hint) if hint > 0 => hint,
        _ => {
            let mut frames = 0u64;
            while let Some(block) = source
                .next_block()
                .map_err(|e| format!("Не удалось декодировать аудио: {e}"))?
            {
                frames += block.len() as u64;
            }
            frames
        }
    };
    Ok((sample_rate, total_frames))
}

struct BlockCursor {
    path: PathBuf,
    source: Box<dyn AudioBlockSource>,
    current_block: Vec<f32>,
    block_offset: usize,
    frame_pos: u64,
    eof: bool,
}

impl BlockCursor {
    fn open(path: PathBuf) -> Result<Self, String> {
        let source = open_audio_blocks(&path).map_err(|e| e.to_string())?;
        Ok(Self {
            path,
            source,
            current_block: Vec::new(),
            block_offset: 0,
            frame_pos: 0,
            eof: false,
        })
    }

    fn seek_to(&mut self, target: u64) -> Result<(), String> {
        if target < self.frame_pos {
            self.source = open_audio_blocks(&self.path).map_err(|e| e.to_string())?;
            self.current_block.clear();
            self.block_offset = 0;
            self.frame_pos = 0;
            self.eof = false;
        }
        while self.frame_pos < target && !self.eof {
            let remaining_in_block = self.current_block.len().saturating_sub(self.block_offset);
            if remaining_in_block == 0 {
                match self.source.next_block().map_err(|e| e.to_string())? {
                    Some(block) => {
                        self.current_block = block;
                        self.block_offset = 0;
                    }
                    None => {
                        self.eof = true;
                        break;
                    }
                }
            } else {
                let need = (target - self.frame_pos) as usize;
                let step = need.min(remaining_in_block);
                self.block_offset += step;
                self.frame_pos += step as u64;
            }
        }
        Ok(())
    }

    fn read_frames(&mut self, out: &mut Vec<f32>, count: usize) -> Result<usize, String> {
        out.clear();
        while out.len() < count && !self.eof {
            let remaining = self.current_block.len().saturating_sub(self.block_offset);
            if remaining == 0 {
                match self.source.next_block().map_err(|e| e.to_string())? {
                    Some(block) => {
                        self.current_block = block;
                        self.block_offset = 0;
                    }
                    None => {
                        self.eof = true;
                        break;
                    }
                }
            } else {
                let take = (count - out.len()).min(remaining);
                out.extend_from_slice(&self.current_block[self.block_offset..self.block_offset + take]);
                self.block_offset += take;
                self.frame_pos += take as u64;
            }
        }
        Ok(out.len())
    }
}

fn render_worker(shared: Arc<SharedState>, sink: Arc<dyn EventSink>) {
    let co_hr = initialize_mta();
    let should_uninit = co_hr.is_ok();

    if let Err(err) = render_loop(&shared, &sink) {
        *shared.error.lock().unwrap_or_else(|e| e.into_inner()) = Some(err);
        shared.playing.store(false, Ordering::Release);
        emit(&sink, &shared.status());
    }

    if should_uninit {
        deinitialize();
    }
}

fn render_loop(shared: &SharedState, sink: &Arc<dyn EventSink>) -> Result<(), String> {
    let path_str = shared
        .path
        .as_ref()
        .ok_or_else(|| "Путь воспроизведения отсутствует".to_owned())?
        .clone();
    let path = PathBuf::from(&path_str);
    let sample_rate = shared.sample_rate.load(Ordering::Acquire).max(1) as usize;

    let enumerator = DeviceEnumerator::new().map_err(|e| format!("WASAPI enumerator: {e}"))?;
    let device = enumerator
        .get_default_device(&Direction::Render)
        .map_err(|e| format!("WASAPI render device: {e}"))?;

    let (client, channels) = init_render_client(&device, sample_rate)?;
    let event = client
        .set_get_eventhandle()
        .map_err(|e| format!("WASAPI event handle: {e}"))?;
    let render_client = client
        .get_audiorenderclient()
        .map_err(|e| format!("WASAPI render client: {e}"))?;
    let buffer_frames = client
        .get_buffer_size()
        .map_err(|e| format!("WASAPI buffer size: {e}"))? as usize;

    let mut cursor = BlockCursor::open(path)?;
    let initial_pos = shared.position_frames.load(Ordering::Acquire);
    if initial_pos > 0 {
        cursor.seek_to(initial_pos)?;
    }

    let mut stream_started = false;
    let mut mono_buf = Vec::<f32>::with_capacity(buffer_frames);
    let mut byte_buf = Vec::<u8>::with_capacity(buffer_frames * channels * 4);
    let mut last_emit = Instant::now();

    while !shared.stop_requested.load(Ordering::Acquire) {
        // Handle pending seek
        let pending_seek = shared
            .seek_target_frames
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(target) = pending_seek {
            if stream_started {
                let _ = client.stop_stream();
                let _ = client.reset_stream();
                stream_started = false;
            }
            cursor.seek_to(target)?;
            shared
                .position_frames
                .store(cursor.frame_pos, Ordering::Release);
        }

        // Wait while paused
        if !shared.playing.load(Ordering::Acquire) {
            if stream_started {
                let _ = client.stop_stream();
                stream_started = false;
            }
            let (lock, cvar) = &shared.wake;
            if let Ok(mut guard) = lock.lock() {
                while !*guard
                    && !shared.playing.load(Ordering::Acquire)
                    && !shared.stop_requested.load(Ordering::Acquire)
                    && shared
                        .seek_target_frames
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .is_none()
                {
                    let (next, _) = cvar.wait_timeout(guard, Duration::from_millis(50)).unwrap();
                    guard = next;
                }
                *guard = false;
            }
            continue;
        }

        if !stream_started {
            let padding = client.get_current_padding().unwrap_or(0) as usize;
            let avail = buffer_frames.saturating_sub(padding);
            if avail > 0 {
                let n = cursor.read_frames(&mut mono_buf, avail)?;
                if n > 0 {
                    fill_pcm_bytes(&mono_buf[..n], channels, &mut byte_buf);
                    render_client
                        .write_to_device(n, &byte_buf, None)
                        .map_err(|e| format!("WASAPI write: {e}"))?;
                }
            }
            client
                .start_stream()
                .map_err(|e| format!("WASAPI start: {e}"))?;
            stream_started = true;
        }

        let _ = event.wait_for_event(40);
        if shared.stop_requested.load(Ordering::Acquire) || !shared.playing.load(Ordering::Acquire) {
            continue;
        }

        let padding = client.get_current_padding().unwrap_or(0) as usize;
        let avail = buffer_frames.saturating_sub(padding);
        if avail > 0 && !cursor.eof {
            let n = cursor.read_frames(&mut mono_buf, avail)?;
            if n > 0 {
                fill_pcm_bytes(&mono_buf[..n], channels, &mut byte_buf);
                render_client
                    .write_to_device(n, &byte_buf, None)
                    .map_err(|e| format!("WASAPI write: {e}"))?;
            }
        }

        let played_pos = cursor.frame_pos.saturating_sub(padding as u64);
        shared.position_frames.store(played_pos, Ordering::Release);

        // Throttle status updates to ~15 Hz (66 ms) while playing
        if last_emit.elapsed() >= Duration::from_millis(66) {
            emit(sink, &shared.status());
            last_emit = Instant::now();
        }

        if cursor.eof && padding == 0 {
            shared.playing.store(false, Ordering::Release);
            let dur = shared.duration_frames.load(Ordering::Acquire);
            shared.position_frames.store(dur, Ordering::Release);
            if stream_started {
                let _ = client.stop_stream();
                stream_started = false;
            }
            emit(sink, &shared.status());
        }
    }

    if stream_started {
        let _ = client.stop_stream();
    }
    Ok(())
}

fn init_render_client(
    device: &wasapi::Device,
    sample_rate: usize,
) -> Result<(wasapi::AudioClient, usize), String> {
    let mut last_err = None;
    for (ch, mask) in [(1usize, None), (1usize, Some(0)), (2usize, None)] {
        let mut client = device
            .get_iaudioclient()
            .map_err(|e| format!("WASAPI client: {e}"))?;
        let fmt = WaveFormat::new(32, 32, &SampleType::Float, sample_rate, ch, mask);
        match client.initialize_client(
            &fmt,
            &Direction::Render,
            &StreamMode::EventsShared {
                autoconvert: true,
                buffer_duration_hns: 400_000,
            },
        ) {
            Ok(()) => return Ok((client, ch)),
            Err(e) => last_err = Some(e),
        }
    }
    Err(format!(
        "WASAPI initialize_client failed: {}",
        last_err.map(|e| e.to_string()).unwrap_or_default()
    ))
}

fn fill_pcm_bytes(mono: &[f32], channels: usize, out: &mut Vec<u8>) {
    out.clear();
    out.reserve(mono.len() * channels * 4);
    for &s in mono {
        let clamped = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
        let b = clamped.to_le_bytes();
        for _ in 0..channels {
            out.extend_from_slice(&b);
        }
    }
}

fn emit(sink: &Arc<dyn EventSink>, status: &PlaybackStatus) {
    if let Ok(val) = serde_json::to_value(status) {
        sink.emit("playback-status", val);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    struct CaptureSink(StdMutex<Vec<(String, serde_json::Value)>>);
    impl EventSink for CaptureSink {
        fn emit(&self, event: &str, payload: serde_json::Value) {
            self.0.lock().unwrap().push((event.to_owned(), payload));
        }
    }

    #[test]
    fn probe_and_seek_wav_fixture() {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/fixtures/besarab-clean.wav");
        let (rate, frames) = probe_audio_geometry(&fixture).unwrap();
        assert!(rate > 0);
        assert!(frames > 0);

        let mut cursor = BlockCursor::open(fixture).unwrap();
        let half = frames / 2;
        cursor.seek_to(half).unwrap();
        assert_eq!(cursor.frame_pos, half);
        let mut buf = Vec::new();
        let read = cursor.read_frames(&mut buf, 512).unwrap();
        assert!(read > 0);
        // Seeking backwards re-opens cleanly
        cursor.seek_to(10).unwrap();
        assert_eq!(cursor.frame_pos, 10);
    }

    #[test]
    fn audio_player_open_seek_stop_and_drop_are_safe() {
        let sink = Arc::new(CaptureSink(StdMutex::new(Vec::new())));
        let mut player = AudioPlayer::new(sink.clone());
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/fixtures/besarab-clean.wav");
        let status = player.open(&fixture.to_string_lossy()).unwrap();
        assert!(!status.playing);
        assert!(status.duration_seconds > 0.0);

        let seeked = player.seek(0.25).unwrap();
        assert!((seeked.position_seconds - 0.25).abs() < 0.01);

        let stopped = player.stop().unwrap();
        assert!(!stopped.playing);
        assert_eq!(stopped.position_seconds, 0.0);
        assert!(!sink.0.lock().unwrap().is_empty());
    }
}
