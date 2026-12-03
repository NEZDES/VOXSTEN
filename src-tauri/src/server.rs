//! Isolated Rust HTTP adapter for the remote/browser contracts.
//!
//! The server is deliberately a library router: deployment owns the listener,
//! bind address, TLS proxy and process limits. No public socket is opened by
//! the desktop binary and no ASR work runs on the async reactor.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use axum::{
    Router,
    body::Body,
    extract::{
        Path as AxumPath, State, WebSocketUpgrade,
        ws::{CloseFrame, Message, Utf8Bytes, WebSocket},
    },
    http::{HeaderMap, HeaderValue, Request, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::{
    fs,
    fs::OpenOptions,
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt},
    sync::{OwnedMutexGuard, Semaphore, watch},
};

pub const MAX_UPLOAD_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_REQUEST_BYTES: usize = 1024 * 1024;

#[derive(Clone)]
pub struct ServerConfig {
    pub bearer_token: Arc<str>,
    pub data_dir: PathBuf,
    pub max_upload_bytes: u64,
    pub max_concurrent_jobs: usize,
}

#[derive(Clone)]
pub struct ServerState {
    pub config: ServerConfig,
    pub jobs: Arc<Semaphore>,
    /// One gate per spool path, so a session has a single durable writer.
    sessions: Arc<std::sync::Mutex<HashMap<PathBuf, Arc<SessionGate>>>>,
}

/// Serializes the durable spool writers of one session and hands the session to
/// the newest connection: an older connection sees the generation move and
/// stops instead of holding a half-open socket over a reconnect.
struct SessionGate {
    lock: Arc<tokio::sync::Mutex<()>>,
    generation: watch::Sender<u64>,
}

impl SessionGate {
    fn new() -> Self {
        let (generation, _) = watch::channel(0u64);
        Self {
            lock: Arc::new(tokio::sync::Mutex::new(())),
            generation,
        }
    }
}

/// The right to write one session's spool; dropped when the socket loop ends.
struct LiveClaim {
    _guard: OwnedMutexGuard<()>,
    takeover: watch::Receiver<u64>,
}

impl ServerState {
    /// Claims the live spool of `spool_path`. Returns `None` when a newer
    /// connection already owns the session.
    async fn claim_live(&self, spool_path: &Path) -> Option<LiveClaim> {
        let (gate, generation, mut takeover) = {
            let mut sessions = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let gate = sessions
                .entry(spool_path.to_path_buf())
                .or_insert_with(|| Arc::new(SessionGate::new()))
                .clone();
            // Every bump runs under `sessions`, so the generation is unique and
            // a receiver subscribed here cannot miss a concurrent claim.
            let generation = *gate.generation.borrow() + 1;
            gate.generation.send_replace(generation);
            let takeover = gate.generation.subscribe();
            if *takeover.borrow() != generation {
                return None;
            }
            (gate, generation, takeover)
        };
        let guard = gate.lock.clone().lock_owned().await;
        if *takeover.borrow() != generation {
            return None;
        }
        Some(LiveClaim {
            _guard: guard,
            takeover,
        })
    }
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: &'static str,
}

#[derive(Debug, Serialize)]
struct HealthBody {
    status: &'static str,
    model_enabled: bool,
}

#[derive(Debug, Serialize)]
struct UploadBody {
    session_id: String,
    bytes: u64,
    durable: bool,
}

#[derive(Debug, Serialize)]
struct SessionBody {
    session_id: String,
    recording: &'static str,
    upload: &'static str,
    recognition: &'static str,
    sync: &'static str,
}

#[derive(Debug, Serialize)]
struct ModelBody {
    enabled: bool,
    manifest: Option<&'static str>,
}

pub fn router(config: ServerConfig) -> Router {
    let state = ServerState {
        jobs: Arc::new(Semaphore::new(config.max_concurrent_jobs.max(1))),
        sessions: Arc::new(std::sync::Mutex::new(HashMap::new())),
        config,
    };
    Router::new()
        .route("/health", get(health))
        .route("/v1/model", get(model_status))
        .route("/v1/transcribe", post(transcribe_audio))
        .route("/v1/compact", post(compact_audio))
        .route("/v1/sessions/{session_id}/live", get(live_socket))
        .route("/v1/sessions", get(list_sessions))
        .route("/v1/sessions/{session_id}", get(session_status))
        .route(
            "/v1/sessions/{session_id}/recognition",
            put(start_recognition),
        )
        .route(
            "/v1/sessions/{session_id}/audio",
            post(upload_audio).get(download_audio),
        )
        .route_layer(middleware::from_fn_with_state(state.clone(), auth))
        .with_state(state)
}

async fn compact_audio(State(state): State<ServerState>, body: Body) -> Response {
    let permit = match state.jobs.clone().try_acquire_owned() { Ok(permit) => permit, Err(_) => return StatusCode::TOO_MANY_REQUESTS.into_response() };
    let bytes = match axum::body::to_bytes(body, 64 * 1024 * 1024).await { Ok(bytes) => bytes, Err(_) => return too_large() };
    let directory = state.config.data_dir.join("exports");
    if let Err(error) = fs::create_dir_all(&directory).await { return internal(error); }
    let input = directory.join(format!("{}.wav", crate::new_id()));
    let output = input.with_extension("ogg");
    if let Err(error) = fs::write(&input, bytes).await { return internal(error); }
    let result = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<u8>> {
        let _permit = permit;
        let result = (|| {
            let samples = crate::pipeline::decode_mono_48k(&input)?;
            crate::live::encode_mono_48k(&samples, &output, crate::live::ArchiveFormat::Ogg)?;
            Ok(std::fs::read(&output)?)
        })();
        let _ = std::fs::remove_file(input); let _ = std::fs::remove_file(output);
        result
    }).await;
    match result {
        Ok(Ok(bytes)) => ([(header::CONTENT_TYPE, "audio/ogg"), (header::CONTENT_DISPOSITION, "attachment; filename=recording.ogg")], bytes).into_response(),
        _ => (StatusCode::BAD_REQUEST, "Could not encode audio").into_response(),
    }
}

async fn transcribe_audio(State(state): State<ServerState>, body: Body) -> Response {
    let permit = match state.jobs.clone().try_acquire_owned() {
        Ok(permit) => permit,
        Err(_) => return StatusCode::TOO_MANY_REQUESTS.into_response(),
    };
    let models = match std::env::var_os("GIGAAM_SERVER_MODELS") {
        Some(path) => PathBuf::from(path),
        None => return (StatusCode::SERVICE_UNAVAILABLE, "ASR models are not configured").into_response(),
    };
    let bytes = match axum::body::to_bytes(body, state.config.max_upload_bytes.min(64 * 1024 * 1024) as usize).await {
        Ok(bytes) => bytes,
        Err(_) => return too_large(),
    };
    let directory = state.config.data_dir.join("inference");
    if let Err(error) = fs::create_dir_all(&directory).await { return internal(error); }
    let path = directory.join(format!("{}.audio", crate::new_id()));
    if let Err(error) = fs::write(&path, bytes).await { return internal(error); }
    let result = tokio::task::spawn_blocking(move || -> Result<Vec<crate::domain::TranscriptSegment>, String> {
        use crate::queue::FileProcessor;
        let _permit = permit;
        let run = (|| {
            let mut processor = crate::pipeline::NativeFileProcessor::load(&models).map_err(|e| e.to_string())?;
            let job = crate::domain::Transcription {
                id: "remote".into(), kind: crate::domain::TranscriptionKind::File,
                source_filename: "audio".into(), source_path: path.to_string_lossy().into(),
                source_size_bytes: 0, source_modified_ms: 0, created_ms: 0,
                started_ms: None, completed_ms: None, status: crate::domain::TranscriptionStatus::Transcribing,
                duration_seconds: None, model_version: "v3".into(), error: None,
                audio_path: None, completed_chunks: 0, total_chunks: None, queue_visible: false,
            };
            let mut segments = Vec::new();
            processor.process(&job, &mut |_| Ok(()), &mut |segment| { segments.push(segment); Ok(()) }, &|| Ok(false))?;
            Ok(segments)
        })();
        let _ = std::fs::remove_file(path);
        run
    }).await;
    match result {
        Ok(Ok(segments)) => axum::Json(segments).into_response(),
        _ => (StatusCode::INTERNAL_SERVER_ERROR, "Audio recognition failed").into_response(),
    }
}

async fn auth(State(state): State<ServerState>, request: Request<Body>, next: Next) -> Response {
    if request.uri().path() == "/health" {
        return next.run(request).await;
    }
    let authorized = bearer_authorized(request.headers(), &state.config.bearer_token);
    if !authorized {
        return (
            StatusCode::UNAUTHORIZED,
            axum::Json(ErrorBody {
                error: "unauthorized",
            }),
        )
            .into_response();
    }
    next.run(request).await
}

async fn health(State(_state): State<ServerState>) -> impl IntoResponse {
    axum::Json(HealthBody {
        status: "ok",
        model_enabled: false,
    })
}

async fn model_status(State(_state): State<ServerState>) -> impl IntoResponse {
    axum::Json(ModelBody {
        enabled: false,
        manifest: None,
    })
}

async fn live_socket(
    State(state): State<ServerState>,
    AxumPath(session_id): AxumPath<String>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    if !valid_session_id(&session_id) {
        return bad_request("invalid session id");
    }
    let authorized = bearer_authorized(&headers, &state.config.bearer_token);
    if !authorized {
        return (
            StatusCode::UNAUTHORIZED,
            axum::Json(ErrorBody {
                error: "unauthorized",
            }),
        )
            .into_response();
    }
    upgrade
        .on_upgrade(move |socket| handle_live_socket(socket, state, session_id))
        .into_response()
}

#[derive(Debug, Deserialize)]
struct LiveEnvelope {
    track_id: String,
    seq: u64,
    idempotency_key: String,
    checksum: String,
    #[serde(default)]
    duration_samples: u32,
}

/// Durable spool format for `/v1/sessions/{id}/live`.
///
/// The file starts with [`SPOOL_MAGIC`] and then holds one length-prefixed
/// record per accepted block, carrying the track id, the sequence and a payload
/// digest beside the audio. Audio and receipt are written in one record and
/// synced together, so an ACK always follows a durable commit, and a reconnect
/// or a server restart rebuilds the per-track cursor from disk instead of
/// restarting at zero. Headerless legacy spools stored only `u32 len + bytes`,
/// which cannot be reconstructed, so they are rejected instead of guessed at.
const SPOOL_MAGIC: &[u8; 8] = b"VXSPOOL2";
const RECORD_VERSION: u8 = 1;
const MAX_TRACK_ID_BYTES: usize = 64;
/// `version + track_len + track + seq + payload_len + digest + payload`.
const MAX_RECORD_BODY: usize = 2 + MAX_TRACK_ID_BYTES + 8 + 8 + 32 + MAX_REQUEST_BYTES;
/// WebSocket close code for protocol or data violations.
const CLOSE_PROTOCOL: u16 = 1008;
/// WebSocket close code for a spool that could not be written.
const CLOSE_STORAGE: u16 = 1011;

/// Why a live socket has to close; the reason doubles as the close frame text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LiveRejection {
    code: u16,
    reason: &'static str,
}

impl LiveRejection {
    fn protocol(reason: &'static str) -> Self {
        Self {
            code: CLOSE_PROTOCOL,
            reason,
        }
    }

    fn storage(reason: &'static str) -> Self {
        Self {
            code: CLOSE_STORAGE,
            reason,
        }
    }
}

/// What the socket loop does after a frame was handled.
#[derive(Debug)]
enum LiveAction {
    Continue,
    Ack(String),
    Pong(Vec<u8>),
    Close,
}

/// Events the live socket loop selects on.
enum LiveEvent {
    /// A newer connection claimed this session's spool.
    Superseded,
    Message(Message),
}

/// Durable state of one live session: the spool, the per-track cursor
/// recovered from it, and the pending block envelope.
struct LiveSession {
    session_id: String,
    file: tokio::fs::File,
    next_seq: HashMap<String, u64>,
    envelope: Option<LiveEnvelope>,
    #[cfg(test)]
    fail_write: bool,
    #[cfg(test)]
    fail_sync: bool,
}

struct Recovery {
    next_seq: HashMap<String, u64>,
    valid_len: u64,
}

impl LiveSession {
    /// Recovers the durable cursor from `path`, formats it when empty, and
    /// drops a torn tail that never reached an ACK.
    async fn open(session_id: String, path: PathBuf) -> Result<Self, LiveRejection> {
        let len = match fs::metadata(&path).await {
            Ok(metadata) => metadata.len(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
            Err(_) => return Err(LiveRejection::storage("spool stat failed")),
        };
        let mut next_seq = HashMap::new();
        let mut valid_len = 0;
        if len > 0 {
            let mut reader = fs::File::open(&path)
                .await
                .map_err(|_| LiveRejection::storage("spool open failed"))?;
            let recovery = recover(&mut reader).await?;
            next_seq = recovery.next_seq;
            valid_len = recovery.valid_len;
        }
        if len == 0 {
            let mut file = open_spool(&path).await?;
            file.write_all(SPOOL_MAGIC)
                .await
                .map_err(|_| LiveRejection::storage("spool format failed"))?;
            file.sync_data()
                .await
                .map_err(|_| LiveRejection::storage("spool format failed"))?;
            return Ok(Self::new(session_id, file, next_seq));
        }
        if valid_len < len {
            // Torn tail of an interrupted commit: it was never ACKed, so
            // dropping it keeps the cursor at the last durable record.
            let mut truncator = OpenOptions::new()
                .write(true)
                .open(&path)
                .await
                .map_err(|_| LiveRejection::storage("spool open failed"))?;
            truncator
                .set_len(valid_len)
                .await
                .map_err(|_| LiveRejection::storage("spool truncate failed"))?;
            truncator
                .sync_data()
                .await
                .map_err(|_| LiveRejection::storage("spool truncate failed"))?;
        }
        let file = open_spool(&path).await?;
        Ok(Self::new(session_id, file, next_seq))
    }

    fn new(session_id: String, file: tokio::fs::File, next_seq: HashMap<String, u64>) -> Self {
        Self {
            session_id,
            file,
            next_seq,
            envelope: None,
            #[cfg(test)]
            fail_write: false,
            #[cfg(test)]
            fail_sync: false,
        }
    }

    /// Handles one frame. An ACK is only produced once the audio and its
    /// receipt are durable; anything unexpected closes the socket with a reason.
    async fn handle(&mut self, message: Message) -> Result<LiveAction, LiveRejection> {
        match message {
            Message::Text(text) => {
                self.envelope = Some(
                    serde_json::from_str::<LiveEnvelope>(&text)
                        .map_err(|_| LiveRejection::protocol("invalid live envelope"))?,
                );
                Ok(LiveAction::Continue)
            }
            Message::Binary(bytes) => {
                let Some(envelope) = self.envelope.take() else {
                    return Err(LiveRejection::protocol("missing live envelope"));
                };
                let ack = self.commit(&envelope, &bytes).await?;
                Ok(LiveAction::Ack(ack))
            }
            Message::Ping(payload) => Ok(LiveAction::Pong(payload.to_vec())),
            Message::Pong(_) => Ok(LiveAction::Continue),
            Message::Close(_) => Ok(LiveAction::Close),
        }
    }

    /// Validates, durably commits and acknowledges one block. A replayed
    /// sequence is ACKed as a duplicate without appending anything again, a
    /// gap or a checksum mismatch rejects the socket instead of guessing.
    async fn commit(
        &mut self,
        envelope: &LiveEnvelope,
        bytes: &[u8],
    ) -> Result<String, LiveRejection> {
        if bytes.len() > MAX_REQUEST_BYTES {
            return Err(LiveRejection::protocol("live block exceeds size limit"));
        }
        if envelope.track_id.is_empty() || envelope.track_id.len() > MAX_TRACK_ID_BYTES {
            return Err(LiveRejection::protocol("invalid live track id"));
        }
        if format!("{:x}", Sha256::digest(bytes)) != envelope.checksum {
            return Err(LiveRejection::protocol("live block checksum mismatch"));
        }
        let track_id = envelope.track_id.clone();
        let expected = self.next_seq.get(&track_id).copied().unwrap_or(0);
        if envelope.seq < expected {
            return Ok(self.ack(envelope, None));
        }
        if envelope.seq > expected {
            return Err(LiveRejection::protocol("live sequence gap"));
        }
        let record = encode_record(&track_id, envelope.seq, bytes);
        #[cfg(test)]
        if self.fail_write {
            return Err(LiveRejection::storage("spool write failed"));
        }
        self.file
            .write_all(&record)
            .await
            .map_err(|_| LiveRejection::storage("spool write failed"))?;
        #[cfg(test)]
        if self.fail_sync {
            return Err(LiveRejection::storage("spool sync failed"));
        }
        self.file
            .sync_data()
            .await
            .map_err(|_| LiveRejection::storage("spool sync failed"))?;
        self.next_seq.insert(track_id, expected + 1);
        Ok(self.ack(envelope, Some(bytes.len())))
    }

    fn ack(&self, envelope: &LiveEnvelope, bytes: Option<usize>) -> String {
        let mut ack = serde_json::json!({
            "type": "ack",
            "session_id": self.session_id,
            "durable": true,
            "track_id": envelope.track_id,
            "seq": envelope.seq,
            "idempotency_key": envelope.idempotency_key,
        });
        match bytes {
            Some(bytes) => ack["bytes"] = serde_json::json!(bytes),
            None => ack["duplicate"] = serde_json::json!(true),
        }
        ack.to_string()
    }
}

async fn open_spool(path: &Path) -> Result<tokio::fs::File, LiveRejection> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .await
        .map_err(|_| LiveRejection::storage("spool open failed"))
}

/// Rebuilds the per-track cursor from disk and reports the last offset that
/// holds a complete, digest-verified record. A short read at a record boundary
/// is an interrupted commit (never ACKed) and is reported as the valid end;
/// anything else that does not verify is corruption and rejects the session.
async fn recover(reader: &mut tokio::fs::File) -> Result<Recovery, LiveRejection> {
    let mut magic = [0u8; 8];
    let read = fill(reader, &mut magic)
        .await
        .map_err(|_| LiveRejection::storage("spool read failed"))?;
    if read < SPOOL_MAGIC.len() || &magic != SPOOL_MAGIC {
        return Err(LiveRejection::protocol(
            "legacy spool has no replay receipts",
        ));
    }
    let mut next_seq: HashMap<String, u64> = HashMap::new();
    let mut offset = SPOOL_MAGIC.len() as u64;
    let mut head = [0u8; 4];
    loop {
        let read = fill(reader, &mut head)
            .await
            .map_err(|_| LiveRejection::storage("spool read failed"))?;
        if read < head.len() {
            return Ok(Recovery {
                next_seq,
                valid_len: offset,
            });
        }
        let body_len = u32::from_le_bytes(head) as usize;
        if !(51..=MAX_RECORD_BODY).contains(&body_len) {
            return Err(LiveRejection::protocol("spool receipt corrupt"));
        }
        let record_start = offset;
        offset += head.len() as u64;
        let mut body = vec![0u8; body_len];
        let read = fill(reader, &mut body)
            .await
            .map_err(|_| LiveRejection::storage("spool read failed"))?;
        if read < body_len {
            return Ok(Recovery {
                next_seq,
                valid_len: record_start,
            });
        }
        offset += body_len as u64;
        let (track_id, seq) = decode_record(&body)?;
        let expected = next_seq.entry(track_id).or_insert(0);
        if *expected != seq {
            return Err(LiveRejection::protocol("spool receipt corrupt"));
        }
        *expected = seq + 1;
    }
}

/// One durable record: audio and its per-track receipt in a single sync.
fn encode_record(track_id: &str, seq: u64, payload: &[u8]) -> Vec<u8> {
    let digest = Sha256::digest(payload);
    let body_len = (50 + track_id.len() + payload.len()) as u32;
    let mut record = Vec::with_capacity(4 + body_len as usize);
    record.extend_from_slice(&body_len.to_le_bytes());
    record.push(RECORD_VERSION);
    record.push(track_id.len() as u8);
    record.extend_from_slice(track_id.as_bytes());
    record.extend_from_slice(&seq.to_le_bytes());
    record.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    record.extend_from_slice(digest.as_slice());
    record.extend_from_slice(payload);
    record
}

fn decode_record(body: &[u8]) -> Result<(String, u64), LiveRejection> {
    if body.len() < 51 {
        return Err(LiveRejection::protocol("spool receipt corrupt"));
    }
    let track_len = body[1] as usize;
    if body[0] != RECORD_VERSION || track_len == 0 || track_len > MAX_TRACK_ID_BYTES {
        return Err(LiveRejection::protocol("spool receipt corrupt"));
    }
    let track_end = 2 + track_len;
    if body.len() < track_end + 48 {
        return Err(LiveRejection::protocol("spool receipt corrupt"));
    }
    let seq = u64_at(&body[track_end..track_end + 8]);
    let payload_len = u64_at(&body[track_end + 8..track_end + 16]);
    let digest = &body[track_end + 16..track_end + 48];
    let payload = &body[track_end + 48..];
    if payload_len != payload.len() as u64 || Sha256::digest(payload).as_slice() != digest {
        return Err(LiveRejection::protocol("spool receipt corrupt"));
    }
    let track_id = std::str::from_utf8(&body[2..track_end])
        .map_err(|_| LiveRejection::protocol("spool receipt corrupt"))?
        .to_owned();
    Ok((track_id, seq))
}

fn u64_at(bytes: &[u8]) -> u64 {
    let mut value = [0u8; 8];
    value.copy_from_slice(bytes);
    u64::from_le_bytes(value)
}

async fn fill(reader: &mut tokio::fs::File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        let read = reader.read(&mut buf[filled..]).await?;
        if read == 0 {
            break;
        }
        filled += read;
    }
    Ok(filled)
}

/// Owns one live session's durable cursor: the newest connection claims the
/// session before it opens the spool, and a superseded connection returns
/// without writing.
async fn handle_live_socket(mut socket: WebSocket, state: ServerState, session_id: String) {
    let directory = state.config.data_dir.join("sessions").join(&session_id);
    if fs::create_dir_all(&directory).await.is_err() {
        return;
    }
    let spool_path = directory.join("live.spool.partial");
    let Some(mut claim) = state.claim_live(&spool_path).await else {
        return;
    };
    let mut session = match LiveSession::open(session_id, spool_path).await {
        Ok(session) => session,
        Err(rejection) => {
            close_live(&mut socket, rejection).await;
            return;
        }
    };
    loop {
        let event = tokio::select! {
            _superseded = claim.takeover.changed() => LiveEvent::Superseded,
            incoming = socket.recv() => LiveEvent::Message(match incoming {
                Some(Ok(message)) => message,
                _ => return,
            }),
        };
        let action = match event {
            // Generations only move forward, so any change means a newer
            // connection owns this session now: yield the spool to it.
            LiveEvent::Superseded => return,
            LiveEvent::Message(message) => match session.handle(message).await {
                Ok(action) => action,
                Err(rejection) => {
                    close_live(&mut socket, rejection).await;
                    return;
                }
            },
        };
        match action {
            LiveAction::Continue => {}
            LiveAction::Close => return,
            LiveAction::Pong(payload) => {
                if socket.send(Message::Pong(payload.into())).await.is_err() {
                    return;
                }
            }
            LiveAction::Ack(ack) => {
                if socket.send(Message::Text(ack.into())).await.is_err() {
                    return;
                }
            }
        }
    }
}

async fn close_live(socket: &mut WebSocket, rejection: LiveRejection) {
    let _ = socket
        .send(Message::Close(Some(CloseFrame {
            code: rejection.code,
            reason: Utf8Bytes::from_static(rejection.reason),
        })))
        .await;
}

async fn list_sessions(State(state): State<ServerState>) -> Response {
    let directory = state.config.data_dir.join("sessions");
    let mut entries = match fs::read_dir(directory).await {
        Ok(entries) => entries,
        Err(_) => return axum::Json(Vec::<SessionBody>::new()).into_response(),
    };
    let mut sessions = Vec::new();
    while let Ok(Some(entry)) = entries.next_entry().await {
        if let Ok(file_type) = entry.file_type().await
            && file_type.is_dir()
            && entry.file_name().to_str().is_some_and(valid_session_id)
        {
            sessions.push(SessionBody {
                session_id: entry.file_name().to_string_lossy().into_owned(),
                recording: "idle",
                upload: "durable",
                recognition: "not_started",
                sync: "disabled",
            });
        }
    }
    axum::Json(sessions).into_response()
}

async fn session_status(
    State(state): State<ServerState>,
    AxumPath(session_id): AxumPath<String>,
) -> Response {
    if !valid_session_id(&session_id) {
        return bad_request("invalid session id");
    }
    let path = state
        .config
        .data_dir
        .join("sessions")
        .join(&session_id)
        .join("audio.bin");
    if fs::metadata(path).await.is_err() {
        return StatusCode::NOT_FOUND.into_response();
    }
    axum::Json(SessionBody {
        session_id,
        recording: "idle",
        upload: "durable",
        recognition: "not_started",
        sync: "disabled",
    })
    .into_response()
}

async fn start_recognition(
    State(_state): State<ServerState>,
    AxumPath(session_id): AxumPath<String>,
) -> Response {
    if !valid_session_id(&session_id) {
        return bad_request("invalid session id");
    }
    (
        StatusCode::ACCEPTED,
        axum::Json(SessionBody {
            session_id,
            recording: "idle",
            upload: "durable",
            recognition: "queued",
            sync: "disabled",
        }),
    )
        .into_response()
}

async fn upload_audio(
    State(state): State<ServerState>,
    AxumPath(session_id): AxumPath<String>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if !valid_session_id(&session_id) {
        return bad_request("invalid session id");
    }
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok());
    if declared.is_some_and(|bytes| bytes > state.config.max_upload_bytes) {
        return too_large();
    }
    let permit = match state.jobs.clone().try_acquire_owned() {
        Ok(permit) => permit,
        Err(_) => {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                axum::Json(ErrorBody {
                    error: "job capacity exceeded",
                }),
            )
                .into_response();
        }
    };
    let directory = state.config.data_dir.join("sessions").join(&session_id);
    if let Err(error) = fs::create_dir_all(&directory).await {
        return internal(error);
    }
    let path = directory.join("upload.partial");
    let mut stream = body.into_data_stream();
    let mut file = match fs::File::create(&path).await {
        Ok(file) => file,
        Err(error) => return internal(error),
    };
    let mut total = 0u64;
    while let Some(chunk) = futures_util::StreamExt::next(&mut stream).await {
        let chunk = match chunk {
            Ok(chunk) => chunk,
            Err(_) => {
                let _ = fs::remove_file(&path).await;
                return bad_request("invalid upload stream");
            }
        };
        total = total.saturating_add(chunk.len() as u64);
        if total > state.config.max_upload_bytes {
            drop(permit);
            let _ = fs::remove_file(&path).await;
            return too_large();
        }
        if let Err(error) = tokio::io::AsyncWriteExt::write_all(&mut file, &chunk).await {
            let _ = fs::remove_file(&path).await;
            return internal(error);
        }
    }
    if let Err(error) = file.sync_all().await {
        let _ = fs::remove_file(&path).await;
        return internal(error);
    }
    let final_path = directory.join("audio.bin");
    if let Err(error) = fs::rename(&path, &final_path).await {
        let _ = fs::remove_file(&path).await;
        return internal(error);
    }
    drop(permit);
    (
        StatusCode::CREATED,
        axum::Json(UploadBody {
            session_id,
            bytes: total,
            durable: true,
        }),
    )
        .into_response()
}

async fn download_audio(
    State(state): State<ServerState>,
    AxumPath(session_id): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    if !valid_session_id(&session_id) {
        return bad_request("invalid session id");
    }
    let path = state
        .config
        .data_dir
        .join("sessions")
        .join(&session_id)
        .join("audio.bin");
    let mut file = match fs::File::open(&path).await {
        Ok(file) => file,
        Err(_) => return StatusCode::NOT_FOUND.into_response(),
    };
    let size = match file.metadata().await {
        Ok(meta) => meta.len(),
        Err(error) => return internal(error),
    };
    let (start, end, partial) = match parse_range(&headers, size) {
        Ok(value) => value,
        Err(status) => return status.into_response(),
    };
    if let Err(error) = file.seek(std::io::SeekFrom::Start(start)).await {
        return internal(error);
    }
    let mut bytes = vec![0u8; (end - start + 1) as usize];
    if let Err(error) = file.read_exact(&mut bytes).await {
        return internal(error);
    }
    let mut response = Response::new(Body::from(bytes));
    *response.status_mut() = if partial {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    headers.insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&(end - start + 1).to_string()).unwrap(),
    );
    if partial {
        headers.insert(
            header::CONTENT_RANGE,
            HeaderValue::from_str(&format!("bytes {start}-{end}/{size}")).unwrap(),
        );
    }
    response
}

fn parse_range(headers: &HeaderMap, size: u64) -> Result<(u64, u64, bool), StatusCode> {
    if size == 0 {
        return Err(StatusCode::RANGE_NOT_SATISFIABLE);
    }
    let Some(value) = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
    else {
        return Ok((0, size - 1, false));
    };
    let Some(value) = value.strip_prefix("bytes=") else {
        return Err(StatusCode::RANGE_NOT_SATISFIABLE);
    };
    let (start, end) = value
        .split_once('-')
        .ok_or(StatusCode::RANGE_NOT_SATISFIABLE)?;
    let start = start
        .parse::<u64>()
        .map_err(|_| StatusCode::RANGE_NOT_SATISFIABLE)?;
    let end = if end.is_empty() {
        size - 1
    } else {
        end.parse::<u64>()
            .map_err(|_| StatusCode::RANGE_NOT_SATISFIABLE)?
            .min(size - 1)
    };
    if start >= size || start > end {
        return Err(StatusCode::RANGE_NOT_SATISFIABLE);
    }
    Ok((start, end, true))
}

fn bearer_authorized(headers: &HeaderMap, expected: &str) -> bool {
    let http = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    let websocket = headers
        .get("sec-websocket-protocol")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("bearer."));
    http.or(websocket).is_some_and(|token| token == expected)
}

fn valid_session_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}
fn bad_request(error: &'static str) -> Response {
    (StatusCode::BAD_REQUEST, axum::Json(ErrorBody { error })).into_response()
}
fn too_large() -> Response {
    (
        StatusCode::PAYLOAD_TOO_LARGE,
        axum::Json(ErrorBody {
            error: "upload too large",
        }),
    )
        .into_response()
}
fn internal<E: std::fmt::Display>(error: E) -> Response {
    tracing_free_error(error);
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        axum::Json(ErrorBody {
            error: "internal server error",
        }),
    )
        .into_response()
}
fn tracing_free_error<E: std::fmt::Display>(_error: E) {}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use std::path::Path;
    use tower::ServiceExt;

    fn config(directory: &Path) -> ServerConfig {
        ServerConfig {
            bearer_token: Arc::from("secret"),
            data_dir: directory.to_path_buf(),
            max_upload_bytes: 16,
            max_concurrent_jobs: 1,
        }
    }

    #[tokio::test]
    async fn auth_upload_range_and_traversal_are_enforced() {
        let directory = std::env::temp_dir().join(format!("gigaam-server-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory).await;
        let app = router(config(&directory));
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/sessions/x/audio")
                    .method("POST")
                    .body(Body::from("abc"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/sessions/../audio")
                    .method("POST")
                    .header("authorization", "Bearer secret")
                    .body(Body::from("abc"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(matches!(
            response.status(),
            StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND
        ));
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/sessions/s1/audio")
                    .method("POST")
                    .header("authorization", "Bearer secret")
                    .body(Body::from("12345678901234567890"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/sessions/s1/audio")
                    .method("POST")
                    .header("authorization", "Bearer secret")
                    .body(Body::from("0123456789"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/v1/sessions/s1/audio")
                    .header("authorization", "Bearer secret")
                    .header("range", "bytes=2-5")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(
            axum::body::to_bytes(response.into_body(), 16)
                .await
                .unwrap()
                .as_ref(),
            b"2345"
        );
        let _ = fs::remove_dir_all(directory).await;
    }

    fn state(directory: &Path) -> ServerState {
        ServerState {
            config: config(directory),
            jobs: Arc::new(Semaphore::new(1)),
            sessions: Arc::new(std::sync::Mutex::new(HashMap::new())),
        }
    }

    /// A fresh directory per test: the tests share one process id.
    async fn fresh_live_directory(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("gigaam-live-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&directory).await;
        fs::create_dir_all(&directory).await.unwrap();
        directory
    }

    fn block(session_id: &str, track_id: &str, seq: u64, payload: &[u8]) -> (Message, Message) {
        let envelope = serde_json::json!({
            "track_id": track_id,
            "seq": seq,
            "idempotency_key": format!("{session_id}:{track_id}:{seq}"),
            "checksum": format!("{:x}", Sha256::digest(payload)),
            "duration_samples": 480,
        })
        .to_string();
        (
            Message::Text(envelope.into()),
            Message::Binary(payload.to_vec().into()),
        )
    }

    async fn open_live(session_id: &str, path: &Path) -> LiveSession {
        LiveSession::open(session_id.to_string(), path.to_path_buf())
            .await
            .expect("live spool opens")
    }

    async fn send(session: &mut LiveSession, message: Message) {
        session.handle(message).await.unwrap();
    }

    async fn ack_for(session: &mut LiveSession, message: Message) -> String {
        match session.handle(message).await {
            Ok(LiveAction::Ack(ack)) => ack,
            other => panic!("expected an ack, got {other:?}"),
        }
    }

    /// Independent walk over the on-disk records, deliberately not the
    /// production decoder, so a format regression cannot hide behind it.
    fn records(bytes: &[u8]) -> Vec<(String, u64)> {
        let mut records = Vec::new();
        if !bytes.starts_with(SPOOL_MAGIC) {
            return records;
        }
        let mut cursor = SPOOL_MAGIC.len();
        while cursor + 4 <= bytes.len() {
            let body_len =
                u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap()) as usize;
            cursor += 4;
            if cursor + body_len > bytes.len() {
                break;
            }
            let body = &bytes[cursor..cursor + body_len];
            let track_len = body[1] as usize;
            records.push((
                String::from_utf8(body[2..2 + track_len].to_vec()).unwrap(),
                u64::from_le_bytes(body[2 + track_len..2 + track_len + 8].try_into().unwrap()),
            ));
            cursor += body_len;
        }
        records
    }

    #[tokio::test]
    async fn live_reconnect_resumes_from_the_durable_cursor() {
        let directory = fresh_live_directory("reconnect").await;
        let path = directory.join("live.spool.partial");
        {
            let mut session = open_live("s1", &path).await;
            for seq in 0..5u64 {
                let (envelope, audio) =
                    block("s1", "microphone", seq, format!("audio-{seq}").as_bytes());
                send(&mut session, envelope).await;
                let ack = ack_for(&mut session, audio).await;
                assert!(ack.contains("\"durable\":true"), "{ack}");
                assert!(!ack.contains("duplicate"), "{ack}");
            }
        }
        // Reconnect after ACKs: the cursor lives in the spool, so the client's
        // replay of sequence 5 is committed instead of rejected as a gap.
        {
            let mut session = open_live("s1", &path).await;
            let (envelope, audio) = block("s1", "microphone", 5, b"audio-5");
            send(&mut session, envelope).await;
            let ack = ack_for(&mut session, audio).await;
            assert!(ack.contains("\"seq\":5"), "{ack}");
            assert!(!ack.contains("duplicate"), "{ack}");
            // A replayed block that is already durable stays idempotent.
            let (envelope, audio) = block("s1", "microphone", 4, b"audio-4");
            send(&mut session, envelope).await;
            let ack = ack_for(&mut session, audio).await;
            assert!(ack.contains("\"duplicate\":true"), "{ack}");
        }
        let bytes = fs::read(&path).await.unwrap();
        assert!(bytes.starts_with(SPOOL_MAGIC));
        assert_eq!(records(&bytes).len(), 6, "the replay must not append twice");
        let _ = fs::remove_dir_all(directory).await;
    }

    #[tokio::test]
    async fn live_duplicate_replay_is_idempotent() {
        let directory = fresh_live_directory("duplicate").await;
        let path = directory.join("live.spool.partial");
        let mut session = open_live("s1", &path).await;
        let (envelope, audio) = block("s1", "system", 0, b"audio-0");
        send(&mut session, envelope).await;
        let first = ack_for(&mut session, audio).await;
        assert!(first.contains("\"bytes\":7"), "{first}");
        let (envelope, audio) = block("s1", "system", 0, b"audio-0");
        send(&mut session, envelope).await;
        let second = ack_for(&mut session, audio).await;
        assert!(second.contains("\"duplicate\":true"), "{second}");
        assert!(!second.contains("\"bytes\""), "{second}");
        assert_eq!(records(&fs::read(&path).await.unwrap()).len(), 1);
        // The same replay after a reconnect answers identically.
        drop(session);
        let mut reopened = open_live("s1", &path).await;
        let (envelope, audio) = block("s1", "system", 0, b"audio-0");
        send(&mut reopened, envelope).await;
        let third = ack_for(&mut reopened, audio).await;
        assert!(third.contains("\"duplicate\":true"), "{third}");
        assert_eq!(records(&fs::read(&path).await.unwrap()).len(), 1);
        let _ = fs::remove_dir_all(directory).await;
    }

    #[tokio::test]
    async fn live_sequence_gap_is_rejected_without_ack_or_append() {
        let directory = fresh_live_directory("gap").await;
        let path = directory.join("live.spool.partial");
        let mut session = open_live("s1", &path).await;
        let (envelope, audio) = block("s1", "microphone", 0, b"audio-0");
        send(&mut session, envelope).await;
        ack_for(&mut session, audio).await;
        let before = fs::read(&path).await.unwrap();
        let (envelope, audio) = block("s1", "microphone", 2, b"audio-2");
        send(&mut session, envelope).await;
        let error = session.handle(audio).await.unwrap_err();
        assert_eq!(error, LiveRejection::protocol("live sequence gap"));
        assert_eq!(
            fs::read(&path).await.unwrap(),
            before,
            "a gap must not append"
        );
        // The cursor did not move, so the missing block is still the next one.
        let (envelope, audio) = block("s1", "microphone", 1, b"audio-1");
        send(&mut session, envelope).await;
        let ack = ack_for(&mut session, audio).await;
        assert!(ack.contains("\"seq\":1"), "{ack}");
        assert_eq!(records(&fs::read(&path).await.unwrap()).len(), 2);
        let _ = fs::remove_dir_all(directory).await;
    }

    #[tokio::test]
    async fn live_checksum_mismatch_is_rejected_before_persisting() {
        let directory = fresh_live_directory("checksum").await;
        let path = directory.join("live.spool.partial");
        let mut session = open_live("s1", &path).await;
        let envelope = serde_json::json!({
            "track_id": "microphone",
            "seq": 0,
            "idempotency_key": "s1:microphone:0",
            "checksum": "0".repeat(64),
            "duration_samples": 480,
        })
        .to_string();
        send(&mut session, Message::Text(envelope.into())).await;
        let error = session
            .handle(Message::Binary(b"audio-0".to_vec().into()))
            .await
            .unwrap_err();
        assert_eq!(
            error,
            LiveRejection::protocol("live block checksum mismatch")
        );
        assert_eq!(records(&fs::read(&path).await.unwrap()).len(), 0);
        // The block still commits once its checksum is right.
        let (envelope, audio) = block("s1", "microphone", 0, b"audio-0");
        send(&mut session, envelope).await;
        let ack = ack_for(&mut session, audio).await;
        assert!(ack.contains("\"seq\":0"), "{ack}");
        let _ = fs::remove_dir_all(directory).await;
    }

    #[tokio::test]
    async fn crash_boundary_drops_a_torn_tail_and_replays_the_unacked_block() {
        let directory = fresh_live_directory("crash-torn").await;
        let path = directory.join("live.spool.partial");
        {
            let mut session = open_live("s1", &path).await;
            let (envelope, audio) = block("s1", "microphone", 0, b"audio-0");
            send(&mut session, envelope).await;
            ack_for(&mut session, audio).await;
        }
        // An interrupted commit leaves a half-written record behind. It never
        // reached an ACK, so recovery must drop it instead of trusting it.
        let committed = fs::read(&path).await.unwrap();
        let torn = encode_record("microphone", 1, b"audio-1");
        let mut file = OpenOptions::new().append(true).open(&path).await.unwrap();
        file.write_all(&torn[..torn.len() / 2]).await.unwrap();
        file.sync_data().await.unwrap();
        drop(file);
        let mut session = open_live("s1", &path).await;
        assert_eq!(
            fs::read(&path).await.unwrap(),
            committed,
            "the torn tail is discarded"
        );
        // The unacked block replays from sequence 1 without a gap.
        let (envelope, audio) = block("s1", "microphone", 1, b"audio-1");
        send(&mut session, envelope).await;
        let ack = ack_for(&mut session, audio).await;
        assert!(ack.contains("\"seq\":1"), "{ack}");
        assert_eq!(records(&fs::read(&path).await.unwrap()).len(), 2);
        let _ = fs::remove_dir_all(directory).await;
    }

    #[tokio::test]
    async fn crash_boundary_never_acks_a_block_that_could_not_be_persisted() {
        let directory = fresh_live_directory("crash-write").await;
        let path = directory.join("live.spool.partial");
        let mut session = open_live("s1", &path).await;
        session.fail_write = true;
        let (envelope, audio) = block("s1", "microphone", 0, b"audio-0");
        send(&mut session, envelope).await;
        let error = session.handle(audio).await.unwrap_err();
        assert_eq!(error, LiveRejection::storage("spool write failed"));
        assert_eq!(
            fs::read(&path).await.unwrap().len(),
            SPOOL_MAGIC.len(),
            "nothing was persisted"
        );
        // The cursor did not move either, so the replay commits normally.
        session.fail_write = false;
        let (envelope, audio) = block("s1", "microphone", 0, b"audio-0");
        send(&mut session, envelope).await;
        let ack = ack_for(&mut session, audio).await;
        assert!(ack.contains("\"seq\":0"), "{ack}");
        assert_eq!(records(&fs::read(&path).await.unwrap()).len(), 1);
        let _ = fs::remove_dir_all(directory).await;
    }

    #[tokio::test]
    async fn crash_boundary_ack_follows_a_durable_record_only() {
        let directory = fresh_live_directory("crash-sync").await;
        let path = directory.join("live.spool.partial");
        let mut session = open_live("s1", &path).await;
        session.fail_sync = true;
        let (envelope, audio) = block("s1", "microphone", 0, b"audio-0");
        send(&mut session, envelope).await;
        let error = session.handle(audio).await.unwrap_err();
        assert_eq!(error, LiveRejection::storage("spool sync failed"));
        drop(session);
        // Restart: the record is on disk, so the replay is answered as a
        // duplicate without appending the block a second time.
        let mut restarted = open_live("s1", &path).await;
        let (envelope, audio) = block("s1", "microphone", 0, b"audio-0");
        send(&mut restarted, envelope).await;
        let ack = ack_for(&mut restarted, audio).await;
        assert!(ack.contains("\"duplicate\":true"), "{ack}");
        assert_eq!(records(&fs::read(&path).await.unwrap()).len(), 1);
        let _ = fs::remove_dir_all(directory).await;
    }

    #[tokio::test]
    async fn legacy_spool_without_receipts_is_rejected_untouched() {
        let directory = fresh_live_directory("legacy").await;
        let path = directory.join("live.spool.partial");
        let mut legacy = 7u32.to_le_bytes().to_vec();
        legacy.extend_from_slice(b"audio-0");
        fs::write(&path, &legacy).await.unwrap();
        let error = match LiveSession::open("s1".into(), path.clone()).await {
            Err(error) => error,
            Ok(_) => panic!("a headerless spool has no replay receipt"),
        };
        assert_eq!(
            error,
            LiveRejection::protocol("legacy spool has no replay receipts")
        );
        assert_eq!(
            fs::read(&path).await.unwrap(),
            legacy,
            "legacy bytes stay untouched"
        );
        // An empty spool is still adopted and formatted.
        fs::write(&path, b"").await.unwrap();
        drop(open_live("s1", &path).await);
        let bytes = fs::read(&path).await.unwrap();
        assert!(bytes.starts_with(SPOOL_MAGIC));
        assert_eq!(records(&bytes).len(), 0);
        let _ = fs::remove_dir_all(directory).await;
    }

    #[tokio::test]
    async fn corrupt_receipt_is_rejected_without_touching_the_spool() {
        let directory = fresh_live_directory("corrupt").await;
        let path = directory.join("live.spool.partial");
        {
            let mut session = open_live("s1", &path).await;
            let (envelope, audio) = block("s1", "microphone", 0, b"audio-0");
            send(&mut session, envelope).await;
            ack_for(&mut session, audio).await;
        }
        let mut bytes = fs::read(&path).await.unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xff;
        fs::write(&path, &bytes).await.unwrap();
        let error = match LiveSession::open("s1".into(), path.clone()).await {
            Err(error) => error,
            Ok(_) => panic!("a damaged receipt must reject the session"),
        };
        assert_eq!(error, LiveRejection::protocol("spool receipt corrupt"));
        assert_eq!(
            fs::read(&path).await.unwrap(),
            bytes,
            "corruption is never repaired silently"
        );
        let _ = fs::remove_dir_all(directory).await;
    }

    #[tokio::test]
    async fn same_session_writers_are_serialized_and_superseded() {
        let directory = fresh_live_directory("writers").await;
        let state = state(&directory);
        let path = directory.join("live.spool.partial");
        let mut first = state.claim_live(&path).await.expect("first claim");
        let newer_state = state.clone();
        let newer_path = path.clone();
        let mut newer = tokio::spawn(async move { newer_state.claim_live(&newer_path).await });
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while !first.takeover.has_changed().unwrap_or(true) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the newer claim supersedes the writer holding the spool");
        assert!(
            !newer.is_finished(),
            "the newer writer waits for the exclusive spool lock"
        );
        drop(first);
        let second = newer.await.unwrap().expect("newer claim");
        assert_eq!(
            *second.takeover.borrow(),
            2,
            "the newest generation owns the session"
        );
        let _ = fs::remove_dir_all(directory).await;
    }
}
