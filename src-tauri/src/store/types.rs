use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardListQuery { pub search: Option<String>, pub pinned_only: bool, pub include_deleted: bool, pub limit: Option<usize>, pub offset: usize }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardFileMeta { pub file_name: String, pub extension: String, pub mime_type: String, pub size_bytes: i64, pub thumbnail_data_url: Option<String>, pub transfer_state: String, pub progress_percent: i32, pub local_path: Option<String>, pub downloaded_at: Option<i64> }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardItemRecord { pub item_kind: String, pub id: String, pub content: String, pub content_type: String, pub hash: String, pub preview: String, pub char_count: i32, pub file_meta: Option<ClipboardFileMeta>, pub source_kind: String, pub source_device_id: Option<String>, pub pinned: bool, pub is_current: bool, pub deleted_at: Option<i64>, pub created_at: i64, pub updated_at: i64, #[serde(default)] pub last_used_at: Option<i64> }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveClipboardInput { pub item_kind: String, pub content: String, pub content_type: String, pub hash: String, pub preview: String, pub char_count: i32, pub file_meta: Option<ClipboardFileMeta>, pub source_kind: String, pub source_device_id: Option<String>, pub pinned: bool, pub mark_current: bool }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRecord { pub id: String, pub kind: String, pub name: String, pub last_known_ip: Option<String>, pub last_seen_at: Option<i64>, pub linked_at: Option<i64>, pub revoked_at: Option<i64>, pub created_at: i64, pub updated_at: i64 }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SessionRecord { pub id: String, pub kind: String, pub token_hash: String, pub device_id: Option<String>, pub device_name: Option<String>, pub last_known_ip: Option<String>, pub expires_at: i64, pub status: String, pub created_at: i64, pub activated_at: Option<i64>, pub rotated_at: Option<i64>, pub revoked_at: Option<i64> }
