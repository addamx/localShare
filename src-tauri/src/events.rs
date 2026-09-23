use serde::Serialize;

pub const EVENT_PREFIX: &str = "localshare://";
pub const CLIPBOARD_REFRESH: &str = "localshare://clipboard/refresh";
pub const WINDOW_SHOWN: &str = "localshare://window/shown";
pub const SESSION_REFRESH: &str = "localshare://session/refresh";
pub const FILE_TRANSFER_PROGRESS: &str = "localshare://file-transfer/progress";
pub const PAIR_REQUEST_PENDING: &str = "localshare://pair-request/pending";
pub const DEVICE_REVOKED: &str = "localshare://device/revoked";
pub const RUNTIME_STATUS: &str = "localshare://runtime/status";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevokedPayload {
    pub device_id: String,
    pub session_id: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardRefreshPayload {
    pub item_id: String,
    pub source_kind: String,
    pub observed_at_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStatusPayload {
    pub status: String,
    pub http_port: Option<u16>,
    pub http_host: Option<String>,
}
