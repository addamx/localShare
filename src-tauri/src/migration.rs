//! Legacy localShareGO data discovery and backup.
//!
//! Migration keeps the legacy directory read-only, records a deterministic backup,
//! and imports a validated snapshot into the new store without touching old files.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    env,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tempfile::NamedTempFile;

use crate::store::{ClipboardItemRecord, DeviceRecord, SessionRecord};

const MARKER_FILE_NAME: &str = "migration-v1.json";
const BACKUP_DIR_NAME: &str = "migration-backup";
const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationReport {
    pub schema_version: u32,
    pub status: String,
    pub source_path: Option<String>,
    pub backup_path: Option<String>,
    pub marker_path: String,
    pub record_count: usize,
    pub device_count: usize,
    pub session_count: usize,
    pub clipboard_item_count: usize,
    pub file_count: usize,
    pub skipped_count: usize,
    pub failure_reason: Option<String>,
    pub completed_at: i64,
}

#[derive(Debug)]
pub enum MigrationError {
    Io(io::Error),
    Json(serde_json::Error),
}

impl std::fmt::Display for MigrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "migration I/O failed: {error}"),
            Self::Json(error) => write!(f, "legacy state JSON is invalid: {error}"),
        }
    }
}

impl std::error::Error for MigrationError {}

impl From<io::Error> for MigrationError {
    fn from(error: io::Error) -> Self { Self::Io(error) }
}

impl From<serde_json::Error> for MigrationError {
    fn from(error: serde_json::Error) -> Self { Self::Json(error) }
}

/// Run the migration probe and persist its result without preventing app startup.
///
/// A completed marker makes subsequent calls a no-op. A `notFound` marker is
/// rechecked so an explicitly configured legacy directory can be populated after
/// the first launch. The source file is never renamed, deleted, or overwritten.
pub fn run(data_dir: impl AsRef<Path>) -> MigrationReport {
    let data_dir = data_dir.as_ref();
    match migrate(data_dir) {
        Ok(report) => report,
        Err(error) => {
            let marker_path = data_dir.join(MARKER_FILE_NAME);
            let report = failure_report(&marker_path, error.to_string(), now_ms());
            // Startup should remain usable even when the marker directory cannot be
            // created; the original legacy file has still remained untouched.
            let _ = write_marker(&marker_path, &report);
            report
        }
    }
}

/// Execute one idempotent discovery/backup pass and return a structured report.
pub fn migrate(data_dir: impl AsRef<Path>) -> Result<MigrationReport, MigrationError> {
    let data_dir = data_dir.as_ref();
    let marker_path = data_dir.join(MARKER_FILE_NAME);
    let state_path = data_dir.join("state.json");

    let previous = read_marker(&marker_path)?;
    if let Some(previous) = &previous {
        // A completed marker is authoritative only while the imported state is
        // still present. If a failed/partial write left no state file, rerun the
        // import from the immutable backup/source on the next launch.
        if previous.status == "completed" && has_non_empty_file(&state_path) {
            return Ok(previous.clone());
        }
    }

    let source = discover_legacy_state(data_dir);
    let Some(source) = source else {
        if let Some(previous) = previous {
            return Ok(previous);
        }
        let report = MigrationReport {
            schema_version: SCHEMA_VERSION,
            status: "notFound".into(),
            source_path: None,
            backup_path: None,
            marker_path: marker_path.display().to_string(),
            record_count: 0,
            device_count: 0,
            session_count: 0,
            clipboard_item_count: 0,
            file_count: 0,
            skipped_count: 0,
            failure_reason: None,
            completed_at: now_ms(),
        };
        write_marker(&marker_path, &report)?;
        return Ok(report);
    };

    // Back up bytes before parsing. A malformed source is still valuable to a
    // future importer, and the copy is written only inside the new data directory.
    let bytes = fs::read(&source)?;
    let backup_path = backup_legacy_file(data_dir, &source, &bytes)?;
    let value: Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(error) => {
            let report = MigrationReport {
                schema_version: SCHEMA_VERSION,
                status: "failed".into(),
                source_path: Some(source.display().to_string()),
                backup_path: Some(backup_path.display().to_string()),
                marker_path: marker_path.display().to_string(),
                record_count: 0,
                device_count: 0,
                session_count: 0,
                clipboard_item_count: 0,
                file_count: 0,
                skipped_count: 0,
                failure_reason: Some(error.to_string()),
                completed_at: now_ms(),
            };
            write_marker(&marker_path, &report)?;
            return Ok(report);
        }
    };
    let allowed_file_roots = legacy_file_roots(data_dir, &source);
    let (imported, counts) = match decode_legacy_state(&value, &allowed_file_roots, &data_dir.join("file-staging")) {
        Ok(result) => result,
        Err(error) => {
            let report = MigrationReport {
                schema_version: SCHEMA_VERSION,
                status: "failed".into(),
                source_path: Some(source.display().to_string()),
                backup_path: Some(backup_path.display().to_string()),
                marker_path: marker_path.display().to_string(),
                record_count: 0,
                device_count: 0,
                session_count: 0,
                clipboard_item_count: 0,
                file_count: 0,
                skipped_count: 0,
                failure_reason: Some(error.to_string()),
                completed_at: now_ms(),
            };
            write_marker(&marker_path, &report)?;
            return Ok(report);
        }
    };
    // Import only when the new store has not already been initialized. Existing
    // state is preserved byte-for-byte so a retry cannot duplicate records or
    // overwrite user data. An empty placeholder is replaced atomically.
    if !has_non_empty_file(&state_path) {
        write_imported_state(&state_path, &imported)?;
    }
    let report = MigrationReport {
        schema_version: SCHEMA_VERSION,
        status: "completed".into(),
        source_path: Some(source.display().to_string()),
        backup_path: Some(backup_path.display().to_string()),
        marker_path: marker_path.display().to_string(),
        record_count: counts.device_count + counts.session_count + counts.clipboard_item_count,
        device_count: counts.device_count,
        session_count: counts.session_count,
        clipboard_item_count: counts.clipboard_item_count,
        file_count: counts.file_count,
        skipped_count: counts.skipped_count,
        failure_reason: None,
        completed_at: now_ms(),
    };
    write_marker(&marker_path, &report)?;
    Ok(report)
}

#[derive(Debug, Default)]
struct RecordCounts {
    device_count: usize,
    session_count: usize,
    clipboard_item_count: usize,
    file_count: usize,
    skipped_count: usize,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct LegacyState {
    #[serde(default)]
    devices: Vec<Value>,
    #[serde(default)]
    sessions: Vec<Value>,
    #[serde(default)]
    clipboard_items: Vec<Value>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportedState {
    devices: Vec<DeviceRecord>,
    sessions: Vec<SessionRecord>,
    clipboard_items: Vec<ClipboardItemRecord>,
}

fn decode_legacy_state(value: &Value, allowed_file_roots: &[PathBuf], staging_dir: &Path) -> Result<(ImportedState, RecordCounts), MigrationError> {
    let legacy: LegacyState = serde_json::from_value(value.clone())?;
    let mut skipped_count = 0;

    let mut devices = Vec::with_capacity(legacy.devices.len());
    for raw in legacy.devices {
        match serde_json::from_value::<DeviceRecord>(raw) {
            Ok(mut device) if !device.id.trim().is_empty() => {
                if device.kind.trim().is_empty() {
                    device.kind = "desktop".into();
                }
                devices.push(device);
            }
            _ => skipped_count += 1,
        }
    }

    let mut sessions = Vec::with_capacity(legacy.sessions.len());
    for raw in legacy.sessions {
        match serde_json::from_value::<SessionRecord>(raw) {
            Ok(mut session) if !session.id.trim().is_empty() => {
                if session.kind.trim().is_empty() {
                    session.kind = if session.status == "pending" { "entry" } else { "device" }.into();
                }
                if session.status.trim().is_empty() {
                    session.status = if session.kind == "entry" { "pending" } else { "active" }.into();
                }
                if session.kind == "entry" {
                    session.device_id = None;
                    session.device_name = None;
                    session.last_known_ip = None;
                }
                sessions.push(session);
            }
            _ => skipped_count += 1,
        }
    }

    let mut clipboard_items = Vec::with_capacity(legacy.clipboard_items.len());
    for raw in legacy.clipboard_items {
        match serde_json::from_value::<ClipboardItemRecord>(raw) {
            Ok(mut item) if !item.id.trim().is_empty() => {
                if item.item_kind.trim() == "file" || item.file_meta.is_some() {
                    item.item_kind = "file".into();
                    item.content.clear();
                    item.char_count = 0;
                    if let Some(meta) = item.file_meta.as_mut() {
                        migrate_file_meta(meta, allowed_file_roots, staging_dir);
                    }
                    if item.content_type.trim().is_empty() {
                        item.content_type = item.file_meta.as_ref().map_or_else(
                            || "application/octet-stream".into(),
                            |meta| {
                                if meta.mime_type.trim().is_empty() {
                                    "application/octet-stream".into()
                                } else {
                                    meta.mime_type.clone()
                                }
                            },
                        );
                    }
                } else {
                    item.item_kind = "text".into();
                    item.file_meta = None;
                    if item.content_type.trim().is_empty() {
                        item.content_type = "text/plain".into();
                    }
                    if item.char_count <= 0 {
                        item.char_count = item.content.chars().count() as i32;
                    }
                    if item.preview.trim().is_empty() {
                        item.preview = item.content.chars().take(120).collect();
                    }
                }
                clipboard_items.push(item);
            }
            _ => skipped_count += 1,
        }
    }

    let file_count = clipboard_items
        .iter()
        .filter(|item| item.item_kind == "file" || item.file_meta.is_some())
        .count();
    let counts = RecordCounts {
        device_count: devices.len(),
        session_count: sessions.len(),
        clipboard_item_count: clipboard_items.len(),
        file_count,
        skipped_count,
    };
    Ok((ImportedState { devices, sessions, clipboard_items }, counts))
}

fn legacy_file_roots(data_dir: &Path, source: &Path) -> Vec<PathBuf> {
    let mut roots = vec![data_dir.join("file-staging")];
    if let Some(parent) = source.parent() {
        roots.push(parent.join("file-staging"));
        roots.push(parent.join("data").join("file-staging"));
    }
    roots
}

fn migrate_file_meta(meta: &mut crate::store::ClipboardFileMeta, allowed_roots: &[PathBuf], staging_dir: &Path) {
    if meta.transfer_state.trim().is_empty() {
        meta.transfer_state = "metadata_only".into();
    }
    let Some(path) = meta.local_path.as_ref().map(|value| value.trim()).filter(|value| !value.is_empty()) else {
        return;
    };
    let candidate = PathBuf::from(path);
    let canonical = fs::canonicalize(&candidate).ok();
    let is_allowed = canonical.as_ref().is_some_and(|resolved| {
        resolved.is_file()
            && allowed_roots.iter().any(|root| {
                fs::canonicalize(root).map(|root| resolved.starts_with(root)).unwrap_or(false)
            })
    });
    let Some(canonical) = canonical.filter(|_| is_allowed) else {
        // Keep file metadata available in history, but prevent the new runtime
        // from attempting to read an absent or out-of-scope legacy path.
        meta.local_path = None;
        meta.transfer_state = "failed".into();
        return;
    };

    if fs::canonicalize(staging_dir).map(|root| canonical.starts_with(root)).unwrap_or(false) {
        meta.local_path = Some(canonical.display().to_string());
        return;
    }

    if fs::create_dir_all(staging_dir).is_err() {
        meta.local_path = None;
        meta.transfer_state = "failed".into();
        return;
    }
    let mut digest = Sha256::new();
    digest.update(canonical.to_string_lossy().as_bytes());
    let key = digest.finalize();
    let file_name = sanitize_file_name(&meta.file_name);
    let target = staging_dir.join(format!("migrated-{}-{}", hex_prefix(key.as_slice()), file_name));
    if !target.exists() && fs::copy(&canonical, &target).is_err() {
        meta.local_path = None;
        meta.transfer_state = "failed".into();
        return;
    }
    meta.local_path = Some(target.display().to_string());
}

fn hex_prefix(bytes: &[u8]) -> String {
    bytes.iter().take(8).map(|byte| format!("{byte:02x}")).collect()
}

fn sanitize_file_name(name: &str) -> String {
    let value: String = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("file")
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_'))
        .collect();
    let value = value.trim_matches('.');
    if value.is_empty() { "file".into() } else { value.into() }
}

fn has_non_empty_file(path: &Path) -> bool {
    fs::metadata(path).map(|metadata| metadata.is_file() && metadata.len() > 0).unwrap_or(false)
}

fn write_imported_state(path: &Path, state: &ImportedState) -> Result<(), MigrationError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    if path.exists() {
        // Only an empty placeholder is replaceable. A populated state belongs
        // to the new app and must never be overwritten by a migration retry.
        if has_non_empty_file(path) {
            return Ok(());
        }
        fs::remove_file(path)?;
    }
    let payload = serde_json::to_vec_pretty(state)?;
    let mut temp = NamedTempFile::new_in(parent)?;
    temp.write_all(&payload)?;
    temp.flush()?;
    temp.as_file().sync_all()?;
    temp.persist(path).map(|_| ()).map_err(|error| MigrationError::Io(error.error))
}

fn discover_legacy_state(data_dir: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(legacy_dir) = env::var_os("LOCALSHARE_LEGACY_DIR") {
        push_candidates(&mut candidates, PathBuf::from(legacy_dir));
    }
    for base in default_legacy_dirs() {
        push_candidates(&mut candidates, base);
    }

    candidates.into_iter().find(|candidate| {
        candidate.is_file() && !same_path(candidate, &data_dir.join("state.json"))
            && !same_path(candidate, &data_dir.join("localshare.json"))
    })
}

fn push_candidates(candidates: &mut Vec<PathBuf>, base: PathBuf) {
    // Accept either a directory or a direct JSON path in LOCALSHARE_LEGACY_DIR.
    if base.is_file() || base.extension().is_some_and(|extension| extension == "json") {
        candidates.push(base);
        return;
    }
    for relative in [
        PathBuf::from("state.json"),
        PathBuf::from("localshare.json"),
        PathBuf::from("data/state.json"),
        PathBuf::from("data/localshare.json"),
    ] {
        candidates.push(base.join(relative));
    }
}

fn default_legacy_dirs() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for variable in ["LOCALAPPDATA", "APPDATA", "XDG_CONFIG_HOME"] {
        if let Some(root) = env::var_os(variable) {
            roots.push(PathBuf::from(root).join("LocalShareGo"));
        }
    }
    if let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")) {
        let home = PathBuf::from(home);
        roots.push(home.join(".config").join("LocalShareGo"));
        roots.push(home.join("Library/Application Support/LocalShareGo"));
    }
    roots
}

fn same_path(left: &Path, right: &Path) -> bool {
    match (fs::canonicalize(left), fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => left == right,
    }
}

fn backup_legacy_file(data_dir: &Path, source: &Path, bytes: &[u8]) -> Result<PathBuf, MigrationError> {
    let backup_dir = data_dir.join(BACKUP_DIR_NAME);
    fs::create_dir_all(&backup_dir)?;
    let file_name = source.file_name().and_then(|name| name.to_str()).unwrap_or("legacy-state.json");
    let target = backup_dir.join(format!("legacy-{file_name}.bak"));
    if target.exists() {
        return Ok(target);
    }

    let mut temp = NamedTempFile::new_in(&backup_dir)?;
    temp.write_all(&bytes)?;
    temp.flush()?;
    temp.as_file().sync_all()?;
    match temp.persist_noclobber(&target) {
        Ok(_) => Ok(target),
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => Ok(target),
        Err(error) => Err(MigrationError::Io(error.error)),
    }
}

fn read_marker(path: &Path) -> Result<Option<MigrationReport>, MigrationError> {
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = fs::read(path)?;
    Ok(Some(serde_json::from_slice(&bytes)?))
}

fn write_marker(path: &Path, report: &MigrationReport) -> Result<(), MigrationError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let payload = serde_json::to_vec_pretty(report).map_err(|error| MigrationError::Json(error))?;
    let mut temp = NamedTempFile::new_in(parent)?;
    temp.write_all(&payload)?;
    temp.flush()?;
    temp.as_file().sync_all()?;
    match temp.persist(path) {
        Ok(_) => Ok(()),
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
            // `notFound` markers are intentionally rechecked on later launches;
            // replace only this marker so a newly discovered legacy file can be
            // recorded without touching the source data.
            fs::remove_file(path)?;
            error.file.persist(path).map(|_| ()).map_err(|error| MigrationError::Io(error.error))
        }
        Err(error) => Err(MigrationError::Io(error.error)),
    }
}

fn failure_report(path: &Path, reason: String, completed_at: i64) -> MigrationReport {
    MigrationReport {
        schema_version: SCHEMA_VERSION,
        status: "failed".into(),
        source_path: None,
        backup_path: None,
        marker_path: path.display().to_string(),
        record_count: 0,
        device_count: 0,
        session_count: 0,
        clipboard_item_count: 0,
        file_count: 0,
        skipped_count: 0,
        failure_reason: Some(reason),
        completed_at,
    }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("clock before epoch").as_millis() as i64
}
