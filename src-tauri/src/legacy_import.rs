//! Non-destructive import of an upstream *GigaAM Desktop* library into VOXSTEN.
//!
//! VOXSTEN's `app_data_dir()` never collides with the upstream application.
//! The upstream library is therefore *invisible* until the user explicitly
//! asks for it here. This module only ever reads the upstream directory and
//! writes inside the active VØXSTEN data directory:
//!
//! * the upstream database is attached read-only and its rows are copied into
//!   an empty VOXTRACE library (never merged into existing history),
//! * only app-managed audio (`live/<session>/`) is copied, user source files
//!   are left where the user keeps them,
//! * cloud state (`drive-*` tables/files) and machine/device settings are
//!   deliberately *not* carried over, so an import can never resume uploads or
//!   inherit a model path from the other installation,
//! * credentials (keyring) are never touched,
//! * the upstream directory is never renamed, moved or deleted.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OpenFlags, TransactionBehavior, params};

pub const LEGACY_IDENTIFIER: &str = "ru.gigaam.desktop";
pub const DATABASE_FILE: &str = "gigaam.sqlite3";
pub const IMPORT_MARKER: &str = "legacy-import.json";

/// Tables copied from the legacy library, in foreign-key safe order.
/// `app_settings`, `drive_*` and queue-only state are intentionally absent.
const IMPORT_TABLES: &[&str] = &[
    "recording_folders",
    "transcriptions",
    "recording_positions",
    "transcript_segments",
    "summaries",
    "proofreads",
    "transcription_telemetry",
    "asr_comparisons",
];

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct LegacyImportStatus {
    pub legacy_root: String,
    pub available: bool,
    pub recordings: Option<i64>,
    pub current_recordings: i64,
    pub already_imported: bool,
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct ImportReport {
    pub imported: bool,
    pub recordings: i64,
    pub audio_files: usize,
    pub message: String,
}

pub fn inspect(legacy_root: &Path, current_root: &Path) -> LegacyImportStatus {
    let legacy_db = legacy_root.join(DATABASE_FILE);
    let available = legacy_db.is_file();
    let recordings = if available { legacy_recordings(&legacy_db).ok() } else { None };
    let current_recordings = current_recordings(current_root).unwrap_or(0);
    LegacyImportStatus {
        legacy_root: legacy_root.to_string_lossy().into_owned(),
        available,
        recordings,
        current_recordings,
        already_imported: marker_exists(current_root) || current_recordings > 0,
    }
}

/// Copies the legacy library into `current_root` exactly once.
///
/// The legacy directory is opened read-only and never written; the copy lands
/// in the VOXTRACE data directory. When the target already holds history the
/// import is skipped instead of merged, so running it twice is safe.
pub fn import(legacy_root: &Path, current_root: &Path) -> Result<ImportReport, String> {
    let legacy_db = legacy_root.join(DATABASE_FILE);
    if !legacy_db.is_file() {
        return Ok(ImportReport {
            message: "Старая библиотека GigaAM Desktop не найдена.".into(),
            ..ImportReport::default()
        });
    }
    ensure_separate(legacy_root, current_root)?;
    fs::create_dir_all(current_root).map_err(|error| format!("Не удалось создать папку данных: {error}"))?;
    let current_db = current_root.join(DATABASE_FILE);
    // The app creates this database during startup; open it here so an import
    // also works on a profile that has never been launched.
    crate::storage::Store::open(&current_db).map_err(|error| format!("Не удалось открыть библиотеку: {error}"))?;

    if marker_exists(current_root) {
        return Ok(skipped("Импорт из GigaAM Desktop уже выполнялся.", current_recordings(current_root)?));
    }
    if current_recordings(current_root)? > 0 {
        return Ok(skipped("В библиотеке VOXTRACE уже есть записи — импорт не выполняется.", current_recordings(current_root)?));
    }

    let targets = legacy_audio_targets(&legacy_db)?;
    let copied_audio = copy_legacy_audio(&targets, legacy_root, current_root)?;

    let mut connection = Connection::open_with_flags(
        &current_db,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(|error| format!("Не удалось открыть библиотеку: {error}"))?;
    connection
        .busy_timeout(Duration::from_secs(10))
        .map_err(|error| format!("Библиотека занята: {error}"))?;
    attach_read_only(&connection, &legacy_db)?;

    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("Библиотека занята: {error}"))?;
    let existing: i64 = transaction
        .query_row("SELECT COUNT(*) FROM main.transcriptions", [], |row| row.get(0))
        .map_err(|error| format!("Не удалось прочитать библиотеку: {error}"))?;
    if existing > 0 {
        return Ok(skipped("В библиотеке VOXTRACE уже есть записи — импорт не выполняется.", existing));
    }
    transaction
        .execute_batch("PRAGMA defer_foreign_keys = ON")
        .map_err(|error| format!("Не удалось подготовить импорт: {error}"))?;
    for table in IMPORT_TABLES {
        copy_table(&transaction, table)?;
    }
    for (id, old_path, new_path) in &copied_audio.rewrites {
        transaction
            .execute(
                "UPDATE main.transcriptions SET audio_path = ?1 WHERE id = ?2 AND audio_path = ?3",
                params![new_path, id, old_path],
            )
            .map_err(|error| format!("Не удалось обновить пути аудио: {error}"))?;
    }
    transaction.commit().map_err(|error| format!("Не удалось сохранить импорт: {error}"))?;
    connection
        .execute_batch("DETACH DATABASE legacy")
        .map_err(|error| format!("Не удалось закрыть старую библиотеку: {error}"))?;

    let recordings = current_recordings(current_root)?;
    let _ = write_marker(current_root, legacy_root, recordings);
    Ok(ImportReport {
        imported: true,
        recordings,
        audio_files: copied_audio.files,
        message: format!("Импортировано записей: {recordings}."),
    })
}

pub fn default_legacy_root() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("AppData").join("Roaming")));
        return base.map(|base| base.join(LEGACY_IDENTIFIER));
    }
    #[cfg(target_os = "macos")]
    {
        return std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join("Library").join("Application Support").join(LEGACY_IDENTIFIER));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share")));
        return base.map(|base| base.join(LEGACY_IDENTIFIER));
    }
    #[allow(unreachable_code)]
    None
}

fn skipped(message: &str, recordings: i64) -> ImportReport {
    ImportReport { imported: false, recordings, audio_files: 0, message: message.into() }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|delta| delta.as_millis() as i64).unwrap_or_default()
}

fn marker_exists(current_root: &Path) -> bool {
    current_root.join(IMPORT_MARKER).is_file()
}

fn write_marker(current_root: &Path, legacy_root: &Path, recordings: i64) -> std::io::Result<()> {
    let marker = serde_json::json!({
        "format": 1,
        "source_identifier": LEGACY_IDENTIFIER,
        "source_root": legacy_root.to_string_lossy(),
        "imported_ms": now_ms(),
        "recordings": recordings,
    });
    fs::write(current_root.join(IMPORT_MARKER), marker.to_string())
}

fn open_read_only(db: &Path) -> Result<Connection, String> {
    Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| format!("Не удалось открыть старую библиотеку: {error}"))
}

fn legacy_recordings(db: &Path) -> Result<i64, String> {
    let connection = open_read_only(db)?;
    connection
        .query_row("SELECT COUNT(*) FROM transcriptions", [], |row| row.get(0))
        .map_err(|error| format!("Не удалось прочитать старую библиотеку: {error}"))
}

fn current_recordings(current_root: &Path) -> Result<i64, String> {
    let db = current_root.join(DATABASE_FILE);
    if !db.is_file() {
        return Ok(0);
    }
    let connection = open_read_only(&db)?;
    connection
        .query_row("SELECT COUNT(*) FROM transcriptions", [], |row| row.get(0))
        .map_err(|error| format!("Не удалось прочитать библиотеку: {error}"))
}

fn attach_read_only(connection: &Connection, legacy_db: &Path) -> Result<(), String> {
    let escaped = legacy_db.to_string_lossy().replace('%', "%25").replace('?', "%3F").replace('#', "%23");
    let uri = format!("file:{escaped}?mode=ro");
    connection.execute("ATTACH DATABASE ?1 AS legacy", [uri]).map_err(|error| {
        format!(
            "Не удалось открыть старую библиотеку. Закройте GigaAM Desktop и повторите импорт: {error}"
        )
    })?;
    Ok(())
}

fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn table_columns(connection: &Connection, schema: &str, table: &str) -> Result<Vec<String>, String> {
    let mut statement = connection
        .prepare("SELECT name FROM pragma_table_info(?1, ?2)")
        .map_err(|error| format!("Не удалось прочитать схему: {error}"))?;
    let rows = statement
        .query_map(params![table, schema], |row| row.get::<_, String>(0))
        .map_err(|error| format!("Не удалось прочитать схему: {error}"))?;
    let mut columns = Vec::new();
    for row in rows {
        columns.push(row.map_err(|error| format!("Не удалось прочитать схему: {error}"))?);
    }
    Ok(columns)
}

/// Copies every column the two schemas share, ignoring rows that already exist.
///
/// `INSERT OR IGNORE` drops rows that violate a constraint (CHECK, NOT NULL or
/// a unique index) without an error. A legacy library can legitimately hold
/// such rows, so the insert count is compared with the source count and the
/// whole import is aborted on a mismatch instead of reporting a partial copy.
fn copy_table(connection: &Connection, table: &str) -> Result<usize, String> {
    let current = table_columns(connection, "main", table)?;
    let legacy = table_columns(connection, "legacy", table)?;
    let columns: Vec<String> = current.into_iter().filter(|column| legacy.contains(column)).collect();
    if columns.is_empty() {
        return Ok(0);
    }
    let quoted = quote_ident(table);
    let expected: i64 = connection
        .query_row(&format!("SELECT COUNT(*) FROM legacy.{quoted}"), [], |row| row.get(0))
        .map_err(|error| format!("Не удалось прочитать {table}: {error}"))?;
    let list = columns.iter().map(|column| quote_ident(column)).collect::<Vec<_>>().join(", ");
    let sql = format!(
        "INSERT OR IGNORE INTO main.{quoted} ({list}) SELECT {list} FROM legacy.{quoted}"
    );
    let inserted = connection
        .execute(&sql, [])
        .map_err(|error| format!("Не удалось скопировать {table}: {error}"))?;
    if inserted as i64 != expected {
        return Err(format!(
            "Не удалось перенести все записи таблицы {table}: {inserted} из {expected}. Импорт отменён, старая библиотека не изменена."
        ));
    }
    Ok(inserted)
}

struct AudioTarget {
    id: String,
    kind: String,
    audio_path: Option<String>,
}

struct CopiedAudio {
    files: usize,
    rewrites: Vec<(String, String, String)>,
}

fn legacy_audio_targets(db: &Path) -> Result<Vec<AudioTarget>, String> {
    let connection = open_read_only(db)?;
    let mut statement = connection
        .prepare("SELECT id, kind, audio_path FROM transcriptions")
        .map_err(|error| format!("Не удалось прочитать старую библиотеку: {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok(AudioTarget { id: row.get(0)?, kind: row.get(1)?, audio_path: row.get(2)? })
        })
        .map_err(|error| format!("Не удалось прочитать старую библиотеку: {error}"))?;
    let mut targets = Vec::new();
    for row in rows {
        targets.push(row.map_err(|error| format!("Не удалось прочитать старую библиотеку: {error}"))?);
    }
    Ok(targets)
}

/// Copies app-managed audio referenced by legacy rows into the new data
/// directory. Source files that live outside the legacy directory belong to the
/// user and stay where they are; nothing is ever moved or deleted.
fn copy_legacy_audio(
    targets: &[AudioTarget],
    legacy_root: &Path,
    current_root: &Path,
) -> Result<CopiedAudio, String> {
    let mut copied = CopiedAudio { files: 0, rewrites: Vec::new() };
    for target in targets {
        if target.kind == "live" {
            let session = legacy_root.join("live").join(&target.id);
            if session.is_dir() {
                let destination = current_root.join("live").join(&target.id);
                copy_tree(&session, &destination, &mut copied.files)?;
            }
        }
        let Some(audio_path) = target.audio_path.as_deref() else { continue };
        let source = Path::new(audio_path);
        let Some(relative) = relative_under(source, legacy_root) else { continue };
        if !source.is_file() {
            continue;
        }
        let destination = current_root.join(&relative);
        if !destination.is_file() {
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent).map_err(|error| format!("Не удалось скопировать аудио: {error}"))?;
            }
            fs::copy(source, &destination).map_err(|error| format!("Не удалось скопировать аудио: {error}"))?;
            copied.files += 1;
        }
        copied.rewrites.push((
            target.id.clone(),
            audio_path.to_owned(),
            destination.to_string_lossy().into_owned(),
        ));
    }
    Ok(copied)
}

fn copy_tree(source: &Path, destination: &Path, files: &mut usize) -> Result<(), String> {
    if !destination.is_dir() {
        fs::create_dir_all(destination).map_err(|error| format!("Не удалось скопировать аудио: {error}"))?;
    }
    let entries = fs::read_dir(source).map_err(|error| format!("Не удалось скопировать аудио: {error}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let target = destination.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &target, files)?;
        } else if path.is_file() && !target.exists() {
            fs::copy(&path, &target).map_err(|error| format!("Не удалось скопировать аудио: {error}"))?;
            *files += 1;
        }
    }
    Ok(())
}

fn path_parts(path: &Path) -> Vec<String> {
    path.components()
        .map(|component| match component {
            Component::Prefix(prefix) => prefix.as_os_str().to_string_lossy().to_lowercase(),
            Component::RootDir => "/".to_string(),
            Component::Normal(part) => part.to_string_lossy().into_owned(),
            Component::CurDir => ".".to_string(),
            Component::ParentDir => "..".to_string(),
        })
        .collect()
}

fn same_segment(left: &str, right: &str) -> bool {
    if cfg!(windows) { left.eq_ignore_ascii_case(right) } else { left == right }
}

/// Path of `path` relative to `root`, or `None` when it lies outside it.
fn relative_under(path: &Path, root: &Path) -> Option<PathBuf> {
    let parts = path_parts(path);
    let base = path_parts(root);
    if parts.len() <= base.len() {
        return None;
    }
    if !base.iter().zip(parts.iter()).all(|(a, b)| same_segment(a, b)) {
        return None;
    }
    let rest = &parts[base.len()..];
    if rest.iter().any(|part| part == "..") {
        return None;
    }
    Some(rest.iter().collect())
}

fn is_within(path: &Path, root: &Path) -> bool {
    let parts = path_parts(path);
    let base = path_parts(root);
    parts.len() >= base.len() && base.iter().zip(parts.iter()).all(|(a, b)| same_segment(a, b))
}

fn ensure_separate(legacy_root: &Path, current_root: &Path) -> Result<(), String> {
    if is_within(current_root, legacy_root) || is_within(legacy_root, current_root) {
        return Err("Папка старой библиотеки и папка VOXTRACE не должны совпадать или вкладываться друг в друга.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        SegmentState, SourceTrack, TranscriptSegment, Transcription, TranscriptionKind,
        TranscriptionStatus,
    };
    use crate::storage::Store;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Fixture {
        legacy: PathBuf,
        current: PathBuf,
    }

    fn unique_root(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "voxtrace-import-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn fixture(tag: &str) -> Fixture {
        let base = unique_root(tag);
        let legacy = base.join("legacy");
        let current = base.join("current");
        std::fs::create_dir_all(&legacy).unwrap();
        Fixture { legacy, current }
    }

    fn recording(id: &str, kind: TranscriptionKind, audio: Option<String>) -> Transcription {
        Transcription {
            id: id.into(),
            kind,
            source_filename: format!("{id}.ogg"),
            source_path: "/external/source.ogg".into(),
            source_size_bytes: 11,
            source_modified_ms: 1,
            created_ms: 1_700_000_000_000,
            started_ms: Some(1),
            completed_ms: Some(2),
            status: TranscriptionStatus::Completed,
            duration_seconds: Some(3.0),
            model_version: "gigaam-v3".into(),
            error: None,
            audio_path: audio,
            completed_chunks: 2,
            total_chunks: Some(2),
            queue_visible: true,
        }
    }

    fn seed_segment(store: &mut Store, recording_id: &str, index: usize, text: &str) {
        store
            .append_segment(&TranscriptSegment {
                id: format!("{recording_id}-seg-{index}"),
                transcription_id: recording_id.into(),
                index,
                start_seconds: index as f64,
                end_seconds: index as f64 + 0.5,
                text: text.into(),
                source_track: SourceTrack::File,
                speaker_id: None,
                state: SegmentState::Final,
            })
            .unwrap();
    }

    /// Legacy library with one live recording whose archived audio lives in the
    /// app-managed `live/<id>/` folder, plus the upstream cloud/device state
    /// that must never be copied.
    fn seed_legacy(fx: &Fixture) -> PathBuf {
        let session_dir = fx.legacy.join("live").join("legacy-live");
        std::fs::create_dir_all(&session_dir).unwrap();
        let audio = session_dir.join("mixed.ogg");
        std::fs::write(&audio, b"legacy audio bytes").unwrap();
        {
            let mut store = Store::open(fx.legacy.join(DATABASE_FILE)).unwrap();
            store
                .insert_live_session(&recording(
                    "legacy-live",
                    TranscriptionKind::Live,
                    Some(audio.to_string_lossy().into_owned()),
                ))
                .unwrap();
            seed_segment(&mut store, "legacy-live", 0, "первый фрагмент");
            seed_segment(&mut store, "legacy-live", 1, "второй фрагмент");
            store.set_setting("asr_device_config_v1", "{\"device\":\"dml\"}").unwrap();
            store.save_drive_selection("{\"folder\":\"remote\"}").unwrap();
        }
        std::fs::write(fx.legacy.join("drive-outbox.sqlite"), b"cloud queue").unwrap();
        audio
    }

    fn fingerprint(path: &Path) -> (u64, i64) {
        let meta = std::fs::metadata(path).unwrap();
        (meta.len(), meta.modified().unwrap().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64)
    }

    fn count_recordings(root: &Path) -> i64 {
        let store = Store::open(root.join(DATABASE_FILE)).unwrap();
        store.list_history().unwrap().len() as i64
    }

    #[test]
    fn inspect_reports_legacy_library_without_modifying_it() {
        let fx = fixture("inspect");
        seed_legacy(&fx);
        let before = fingerprint(&fx.legacy.join(DATABASE_FILE));

        let status = inspect(&fx.legacy, &fx.current);

        assert!(status.available);
        assert_eq!(status.recordings, Some(1));
        assert_eq!(status.current_recordings, 0);
        assert!(!status.already_imported);
        assert_eq!(fingerprint(&fx.legacy.join(DATABASE_FILE)), before);
        assert!(!fx.current.join(DATABASE_FILE).exists(), "inspect must not create the target library");
    }

    #[test]
    fn import_copies_history_audio_and_rewrites_paths() {
        // SQLite ATTACH parses a URI; this path must not resolve to a sibling
        // directory whose unescaped form contains a space or a fragment.
        let fx = fixture("copy%20#library");
        seed_legacy(&fx);

        let report = import(&fx.legacy, &fx.current).unwrap();

        assert!(report.imported);
        assert_eq!(report.recordings, 1);
        assert_eq!(report.audio_files, 1);

        let store = Store::open(fx.current.join(DATABASE_FILE)).unwrap();
        let history = store.list_history().unwrap();
        assert_eq!(history.len(), 1);
        let item = &history[0];
        assert_eq!(item.id, "legacy-live");
        let segments = store.segments("legacy-live").unwrap();
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[1].text, "второй фрагмент");

        let copied = fx.current.join("live").join("legacy-live").join("mixed.ogg");
        assert_eq!(std::fs::read(&copied).unwrap(), b"legacy audio bytes");
        let audio_path = item.audio_path.as_ref().expect("audio path kept");
        assert!(audio_path.starts_with(&*fx.current.to_string_lossy()));
        assert!(!audio_path.starts_with(&*fx.legacy.to_string_lossy()));
        assert!(Path::new(audio_path).is_file());
    }

    #[test]
    fn import_leaves_legacy_files_untouched() {
        let fx = fixture("untouched");
        let legacy_audio = seed_legacy(&fx);
        let db_before = fingerprint(&fx.legacy.join(DATABASE_FILE));
        let audio_before = fingerprint(&legacy_audio);
        let bytes_before = std::fs::read(fx.legacy.join(DATABASE_FILE)).unwrap();

        import(&fx.legacy, &fx.current).unwrap();

        assert_eq!(fingerprint(&fx.legacy.join(DATABASE_FILE)), db_before);
        assert_eq!(fingerprint(&legacy_audio), audio_before);
        assert_eq!(std::fs::read(fx.legacy.join(DATABASE_FILE)).unwrap(), bytes_before);
        assert!(!fx.current.join("drive-outbox.sqlite").exists());
    }

    #[test]
    fn import_is_idempotent_and_never_merges_into_existing_history() {
        let fx = fixture("idempotent");
        seed_legacy(&fx);
        import(&fx.legacy, &fx.current).unwrap();

        let second = import(&fx.legacy, &fx.current).unwrap();
        assert!(!second.imported);
        assert_eq!(count_recordings(&fx.current), 1);
        let status = inspect(&fx.legacy, &fx.current);
        assert!(status.already_imported);
        assert_eq!(status.current_recordings, 1);
    }

    #[test]
    fn import_skips_when_target_already_has_history() {
        let fx = fixture("existing");
        seed_legacy(&fx);
        std::fs::create_dir_all(&fx.current).unwrap();
        {
            let mut store = Store::open(fx.current.join(DATABASE_FILE)).unwrap();
            store
                .enqueue(&recording("mine", TranscriptionKind::File, None))
                .unwrap();
        }

        let report = import(&fx.legacy, &fx.current).unwrap();

        assert!(!report.imported);
        let store = Store::open(fx.current.join(DATABASE_FILE)).unwrap();
        let history = store.list_history().unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].id, "mine");
        assert!(!fx.current.join("live").exists());
    }

    #[test]
    fn import_rejects_identical_source_and_destination() {
        let fx = fixture("identical");
        seed_legacy(&fx);
        assert!(import(&fx.legacy, &fx.legacy).is_err());
        let nested = fx.legacy.join("nested");
        std::fs::create_dir_all(&nested).unwrap();
        assert!(import(&fx.legacy, &nested).is_err());
        assert!(count_recordings(&fx.legacy) == 1);
    }

    #[test]
    fn import_does_not_carry_over_cloud_or_device_settings() {
        let fx = fixture("settings");
        seed_legacy(&fx);
        import(&fx.legacy, &fx.current).unwrap();

        let store = Store::open(fx.current.join(DATABASE_FILE)).unwrap();
        assert_eq!(store.get_setting("asr_device_config_v1").unwrap(), None);
        assert_eq!(store.drive_selection().unwrap(), "{}");
        assert!(!fx.current.join("drive-outbox.sqlite").exists());
    }

    #[test]
    fn default_legacy_root_is_absolute_and_uses_upstream_identifier() {
        if let Some(root) = default_legacy_root() {
            assert!(root.is_absolute());
            assert!(root.ends_with(LEGACY_IDENTIFIER));
        }
    }

    /// The missing-`kind` hypothesis cannot reach `INSERT OR IGNORE`:
    /// `legacy_audio_targets` selects `kind` first and fails the whole import.
    /// A row that *is* readable but violates a current constraint is the real
    /// reachable silent-loss path, so a partial copy must abort without a
    /// success marker or a committed row.
    #[test]
    fn import_aborts_when_a_readable_legacy_row_violates_the_target_schema() {
        let fx = fixture("rejected-row");
        let legacy_db = fx.legacy.join(DATABASE_FILE);
        {
            let connection = Connection::open(&legacy_db).unwrap();
            connection
                .execute_batch(
                    "CREATE TABLE transcriptions (
                        id TEXT PRIMARY KEY,
                        kind TEXT NOT NULL,
                        source_filename TEXT NOT NULL,
                        source_path TEXT NOT NULL,
                        source_size_bytes INTEGER NOT NULL,
                        source_modified_ms INTEGER NOT NULL,
                        created_ms INTEGER NOT NULL,
                        started_ms INTEGER,
                        completed_ms INTEGER,
                        status TEXT NOT NULL,
                        duration_seconds REAL,
                        model_version TEXT NOT NULL,
                        error TEXT,
                        audio_path TEXT,
                        completed_chunks INTEGER NOT NULL DEFAULT 0,
                        total_chunks INTEGER,
                        queue_visible INTEGER NOT NULL DEFAULT 1
                    );",
                )
                .unwrap();
            let insert = "INSERT INTO transcriptions (
                    id, kind, source_filename, source_path, source_size_bytes,
                    source_modified_ms, created_ms, status, model_version,
                    completed_chunks, queue_visible
                ) VALUES (?1, 'file', ?2, ?3, 10, 1, 1000, ?4, 'gigaam-v3', 0, 1)";
            connection
                .execute(insert, params!["legacy-ok", "ok.ogg", "/legacy/ok.ogg", "completed"])
                .unwrap();
            // A status value the current CHECK constraint rejects. The upstream
            // schema has no CHECK, so this row is readable and selectable.
            connection
                .execute(insert, params!["legacy-done", "done.ogg", "/legacy/done.ogg", "done"])
                .unwrap();
        }
        let before = std::fs::read(&legacy_db).unwrap();

        let error = import(&fx.legacy, &fx.current)
            .expect_err("a partial import must not be reported as success");

        assert!(error.contains("Импорт отменён"), "{error}");
        assert!(
            !fx.current.join(IMPORT_MARKER).exists(),
            "no success marker may be written for a partial import"
        );
        assert_eq!(
            count_recordings(&fx.current),
            0,
            "the aborted transaction must roll back every copied row"
        );
        assert_eq!(
            std::fs::read(&legacy_db).unwrap(),
            before,
            "the legacy library must stay byte-identical"
        );
    }
}
