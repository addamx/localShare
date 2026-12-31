mod types;

use crate::apierr::ApiError;
use std::{fs, io::Write, path::{Path, PathBuf}, sync::{Arc, RwLock}, time::{SystemTime, UNIX_EPOCH}};
use tempfile::NamedTempFile;
use uuid::Uuid;

pub use types::*;

#[derive(Clone, Debug)]
pub struct Store {
    path: PathBuf,
    data: Arc<RwLock<PersistentState>>,
}

impl Store {
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, ApiError> {
        let path = path.into();
        let data = if path.exists() {
            let bytes = fs::read(&path).map_err(io_error)?;
            if bytes.is_empty() { PersistentState::default() } else { serde_json::from_slice(&bytes).map_err(json_error)? }
        } else { load_legacy_backup(&path).unwrap_or_default() };
        let store = Self { path, data: Arc::new(RwLock::new(data)) };
        if !store.path.exists() {
            let snapshot = store.data.read().expect("store lock poisoned").clone();
            if !snapshot.devices.is_empty() || !snapshot.sessions.is_empty() || !snapshot.clipboard_items.is_empty() {
                store.save_locked(&snapshot)?;
            }
        }
        Ok(store)
    }

    pub fn path(&self) -> &Path { &self.path }

    pub fn list_clipboard(&self, query: ClipboardListQuery) -> Vec<ClipboardItemRecord> {
        let state = self.data.read().expect("store lock poisoned");
        let search = query.search.filter(|q| !q.is_empty()).map(|q| q.to_lowercase());
        // 只复制当前页的记录，避免翻页时克隆整份历史里的文本和缩略图。
        let mut items: Vec<_> = state.clipboard_items.iter().filter(|i| {
            (query.include_deleted || i.deleted_at.is_none()) && (!query.pinned_only || i.pinned) && search.as_ref().map_or(true, |q| {
                i.content.to_lowercase().contains(q) || i.preview.to_lowercase().contains(q)
            })
        }).collect();
        // 收藏只保留标记；最近使用的条目必须排在最顶，历史数据沿用创建时间。
        items.sort_by(|a,b| b.last_used_at.unwrap_or(b.created_at).cmp(&a.last_used_at.unwrap_or(a.created_at)).then(b.is_current.cmp(&a.is_current)).then(b.id.cmp(&a.id)));
        items.into_iter().skip(query.offset).take(query.limit.unwrap_or(50)).cloned().collect()
    }

    pub fn insert_clipboard(&self, input: SaveClipboardInput) -> Result<ClipboardItemRecord, ApiError> {
        let now = now_ms();
        let mut state = self.data.write().expect("store lock poisoned");
        if let Some(index) = state.clipboard_items.iter().position(|i| i.hash == input.hash && i.deleted_at.is_none()) {
            if input.mark_current {
                // 重新复制旧内容仍需更新最近使用时间，否则去重后会留在默认列表之外。
                for item in &mut state.clipboard_items { item.is_current = false; }
                let existing = &mut state.clipboard_items[index];
                existing.is_current = true;
                existing.last_used_at = Some(now);
                existing.updated_at = now;
                self.save_locked(&state)?;
            }
            return Ok(state.clipboard_items[index].clone());
        }
        if input.mark_current { for item in &mut state.clipboard_items { item.is_current = false; } }
        let item = ClipboardItemRecord { id: Uuid::new_v4().to_string(), item_kind: input.item_kind, content: input.content, content_type: input.content_type, hash: input.hash, preview: input.preview, char_count: input.char_count, file_meta: input.file_meta, source_kind: input.source_kind, source_device_id: input.source_device_id, pinned: input.pinned, is_current: input.mark_current, deleted_at: None, created_at: now, updated_at: now, last_used_at: None };
        state.clipboard_items.push(item.clone()); self.save_locked(&state)?; Ok(item)
    }

    pub fn set_pinned(&self, id: &str, pinned: bool) -> Result<ClipboardItemRecord, ApiError> {
        let mut state = self.data.write().expect("store lock poisoned");
        let result = {
            let item = state.clipboard_items.iter_mut().find(|i| i.id == id && i.deleted_at.is_none()).ok_or_else(|| not_found("clipboard item"))?;
            item.pinned = pinned; item.updated_at = now_ms(); item.clone()
        };
        self.save_locked(&state)?; Ok(result)
    }

    pub fn delete_clipboard(&self, id: &str) -> Result<(), ApiError> {
        let mut state = self.data.write().expect("store lock poisoned");
        {
            let item = state.clipboard_items.iter_mut().find(|i| i.id == id && i.deleted_at.is_none()).ok_or_else(|| not_found("clipboard item"))?;
            let now = now_ms(); item.deleted_at = Some(now); item.is_current = false; item.updated_at = now;
        }
        self.save_locked(&state)
    }

    pub fn get_clipboard(&self, id: &str) -> Option<ClipboardItemRecord> { self.data.read().expect("store lock poisoned").clipboard_items.iter().find(|i| i.id == id && i.deleted_at.is_none()).cloned() }

    pub fn is_current_hash(&self, hash: &str) -> bool {
        self.data.read().expect("store lock poisoned").clipboard_items.iter().any(|item| item.is_current && item.hash == hash)
    }

    pub fn mark_current(&self, id: &str) -> Result<(), ApiError> {
        let mut state = self.data.write().expect("store lock poisoned");
        if !state.clipboard_items.iter().any(|item| item.id == id && item.deleted_at.is_none()) {
            return Err(not_found("clipboard item"));
        }
        let now = now_ms();
        for item in &mut state.clipboard_items {
            item.is_current = item.id == id && item.deleted_at.is_none();
            if item.is_current {
                item.last_used_at = Some(now);
                item.updated_at = now;
            }
        }
        self.save_locked(&state)
    }

    pub(crate) fn insert_session(&self, session: SessionRecord) -> Result<SessionRecord, ApiError> {
        let mut state = self.data.write().expect("store lock poisoned");
        state.sessions.push(session.clone()); self.save_locked(&state)?; Ok(session)
    }
    pub(crate) fn find_session_by_id(&self, id: &str) -> Option<SessionRecord> { self.data.read().expect("store lock poisoned").sessions.iter().find(|s| s.id == id).cloned() }
    pub(crate) fn find_active_session(&self, hash: &str, now: i64) -> Option<SessionRecord> {
        self.data.read().expect("store lock poisoned").sessions.iter().find(|s| s.kind == "device" && s.status == "active" && s.token_hash == hash && s.expires_at > now).cloned()
    }

    pub(crate) fn active_device_sessions(&self) -> Vec<SessionRecord> {
        self.data.read().expect("store lock poisoned").sessions.iter().filter(|session| session.kind == "device" && session.status == "active").cloned().collect()
    }
    pub(crate) fn set_session_status(&self, id: &str, status: &str, now: i64) -> Result<(), ApiError> {
        let mut state = self.data.write().expect("store lock poisoned");
        {
            let item = state.sessions.iter_mut().find(|s| s.id == id).ok_or_else(|| not_found("session"))?;
            item.status = status.to_string();
            if status == "revoked" { item.revoked_at = Some(now); }
        }
        self.save_locked(&state)
    }

    pub(crate) fn revoke_sessions_for_device(&self, device_id: &str, now: i64) -> Result<(), ApiError> {
        let mut state = self.data.write().expect("store lock poisoned");
        for session in &mut state.sessions {
            if session.kind == "device" && session.device_id.as_deref() == Some(device_id) && session.status == "active" {
                session.status = "revoked".into();
                session.revoked_at = Some(now);
            }
        }
        self.save_locked(&state)
    }

    pub(crate) fn renew_session(&self, id: &str, expires_at: i64) -> Result<SessionRecord, ApiError> {
        let mut state = self.data.write().expect("store lock poisoned");
        let session = state.sessions.iter_mut().find(|session| session.id == id && session.status == "active").ok_or_else(|| not_found("session"))?;
        session.expires_at = expires_at;
        let renewed = session.clone();
        self.save_locked(&state)?;
        Ok(renewed)
    }

    fn save_locked(&self, state: &PersistentState) -> Result<(), ApiError> {
        let parent = self.path.parent().unwrap_or_else(|| Path::new(".")); fs::create_dir_all(parent).map_err(io_error)?;
        let mut temp = NamedTempFile::new_in(parent).map_err(io_error)?;
        let payload = serde_json::to_vec_pretty(state).map_err(json_error)?;
        temp.write_all(&payload).map_err(io_error)?; temp.flush().map_err(io_error)?; temp.as_file().sync_all().map_err(io_error)?;
        temp.persist(&self.path).map_err(|e| io_error(e.error))?; Ok(())
    }
}

fn load_legacy_backup(path: &Path) -> Option<PersistentState> {
    let backup_dir = path.parent()?.join("migration-backup");
    let entries = fs::read_dir(backup_dir).ok()?;
    for entry in entries.flatten() {
        let candidate = entry.path();
        if candidate.extension().and_then(|value| value.to_str()) != Some("bak") { continue; }
        if let Ok(bytes) = fs::read(candidate) {
            if let Ok(state) = serde_json::from_slice::<PersistentState>(&bytes) {
                if !state.clipboard_items.is_empty() || !state.sessions.is_empty() || !state.devices.is_empty() { return Some(state); }
            }
        }
    }
    None
}

fn now_ms() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).expect("clock before epoch").as_millis() as i64 }
fn io_error(err: impl std::fmt::Display) -> ApiError { ApiError::new("STORE_IO", err.to_string()) }
fn json_error(err: impl std::fmt::Display) -> ApiError { ApiError::new("STORE_JSON", err.to_string()) }
fn not_found(kind: &str) -> ApiError { ApiError::new("NOT_FOUND", format!("{kind} not found")) }

// Kept private to preserve the on-disk JSON shape while allowing future schema versions.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistentState { #[serde(default)] devices: Vec<DeviceRecord>, #[serde(default)] sessions: Vec<SessionRecord>, #[serde(default)] clipboard_items: Vec<ClipboardItemRecord> }

#[cfg(test)]
mod tests {
    use super::*;

    fn text_input(content: &str, mark_current: bool) -> SaveClipboardInput {
        SaveClipboardInput {
            item_kind: "text".into(), content: content.into(), content_type: "text/plain".into(),
            hash: format!("text:{content}"), preview: content.into(), char_count: content.len() as i32,
            file_meta: None, source_kind: "desktop_local".into(), source_device_id: None,
            pinned: false, mark_current,
        }
    }

    #[test]
    fn pages_cover_filtered_history_past_two_hundred_without_overlap() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::open(directory.path().join("state.json")).unwrap();
        let template = store.insert_clipboard(text_input("match", false)).unwrap();
        // 同一毫秒的内容按 ID 稳定排序，过滤应先于分页。
        store.data.write().unwrap().clipboard_items = (0..206).map(|index| {
            let mut row = template.clone();
            row.id = format!("{index:03}");
            if index == 150 { row.deleted_at = Some(1); }
            if index == 80 { row.content.clear(); row.preview.clear(); }
            row
        }).collect();
        let page = |offset| store.list_clipboard(ClipboardListQuery {
            search: Some("MATCH".into()), offset, limit: Some(100), ..Default::default()
        });
        let ids: Vec<_> = [0, 100, 200].into_iter().flat_map(page).map(|row| row.id).collect();
        let expected: Vec<_> = (0..206).rev().filter(|i| *i != 150 && *i != 80).map(|i| format!("{i:03}")).collect();
        assert_eq!(ids, expected);
        assert!(page(204).is_empty());
    }

    #[test]
    fn copying_old_text_returns_it_to_visible_history_and_persists_recency() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.json");
        let store = Store::open(&path).unwrap();
        let old = store.insert_clipboard(text_input("old browser copy", true)).unwrap();
        // 固定旧时间，不依赖测试执行速度；新增 50 条后该记录不在默认列表中。
        store.data.write().unwrap().clipboard_items[0].created_at = 1;
        for index in 0..50 {
            store.insert_clipboard(text_input(&format!("newer {index}"), true)).unwrap();
        }
        assert!(!store.list_clipboard(ClipboardListQuery::default()).iter().any(|item| item.id == old.id));

        let copied = store.insert_clipboard(text_input("old browser copy", true)).unwrap();
        let visible = store.list_clipboard(ClipboardListQuery::default());
        assert_eq!(visible[0].id, old.id);
        assert_eq!(copied.id, old.id);
        assert!(copied.is_current);
        assert!(copied.last_used_at.is_some());
        assert_eq!(store.data.read().unwrap().clipboard_items.len(), 51);
        assert_eq!(store.data.read().unwrap().clipboard_items.iter().filter(|item| item.is_current).count(), 1);
        assert_eq!(Store::open(path).unwrap().list_clipboard(ClipboardListQuery::default())[0].id, old.id);
    }

    #[test]
    fn duplicate_non_current_item_keeps_current_clipboard_and_recency() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::open(directory.path().join("state.json")).unwrap();
        let old = store.insert_clipboard(text_input("old browser copy", true)).unwrap();
        let current = store.insert_clipboard(text_input("current copy", true)).unwrap();

        let duplicate = store.insert_clipboard(text_input("old browser copy", false)).unwrap();
        assert_eq!(duplicate.id, old.id);
        assert!(!duplicate.is_current);
        assert_eq!(duplicate.last_used_at, None);
        assert!(store.get_clipboard(&current.id).unwrap().is_current);
        assert_eq!(store.data.read().unwrap().clipboard_items.len(), 2);
    }
}
