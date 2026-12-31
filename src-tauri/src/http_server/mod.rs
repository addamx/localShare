use crate::{apierr::ApiError, auth::{AuthService, PairRequest}, events, file_transfer::FileTransfer, presence::Presence, store::{ClipboardFileMeta, ClipboardItemRecord, SaveClipboardInput, Store}};
use axum::{body::{Body, Bytes}, extract::{Path, Query, State}, http::{header::CACHE_CONTROL, HeaderMap, HeaderValue, StatusCode}, response::{sse::{Event, KeepAlive, Sse}, IntoResponse, Redirect, Response}, routing::{get, post}, Json, Router};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::{Arc, Mutex, RwLock}, time::{SystemTime, UNIX_EPOCH}};
use futures_util::StreamExt;
use tokio::sync::broadcast;
use tokio::sync::watch;
use tokio_stream::wrappers::BroadcastStream;
#[cfg(not(feature = "custom-protocol"))]
use tower_http::services::{ServeDir, ServeFile};
use tauri::{Emitter, Manager};

#[derive(Debug, Clone, Serialize)] #[serde(rename_all = "camelCase")] pub struct ApiEnvelope<T> { pub ok: bool, pub data: Option<T>, pub error: Option<ApiErrorBody>, pub ts: i64 }
#[derive(Debug, Clone, Serialize)] pub struct ApiErrorBody { pub code: String, pub message: String }
#[derive(Debug, Clone, Serialize)] #[serde(rename_all = "camelCase")] pub struct HealthResponse { pub service: String, pub status: String, pub web_base_path: String, pub sse_endpoint: String }
#[derive(Debug, Clone, Serialize)] #[serde(rename_all = "camelCase")] pub struct SessionResponse { pub status: String, pub device_id: Option<String>, pub device_name: Option<String>, pub expires_at: i64, pub token: Option<String>, pub session_id: String }
#[derive(Debug, Clone, Serialize)] #[serde(rename_all = "camelCase")] pub struct PairRequestCreated { pub request: PairRequest, pub poll_token: String }
#[derive(Debug, Clone, Serialize)] #[serde(rename_all = "camelCase")] pub struct PairRequestPollResponse { pub request: PairRequest, pub session: Option<SessionResponse> }
#[derive(Debug, Clone, Serialize)] #[serde(rename_all = "camelCase")] pub struct SyncResponse { pub delivered_device_ids: Vec<String>, pub failed_device_ids: Vec<String>, pub item: BrowserItem }
#[derive(Debug, Clone, Serialize)] #[serde(rename_all = "camelCase")] pub struct ServerEvent { pub kind: String, pub item: Option<ClipboardItemRecord>, pub item_id: Option<String>, pub target_device_ids: Option<Vec<String>>, pub progress_percent: Option<i32>, pub status: Option<String>, #[serde(skip_serializing_if = "Option::is_none")] pub revoked: Option<events::RevokedPayload>, pub ts: i64 }
#[derive(Debug, Clone, Deserialize)] #[serde(rename_all = "camelCase")] pub struct ActivateEntryRequest { #[serde(alias = "token")] pub entry_token: String, pub device_id: Option<String>, pub device_name: String }
#[derive(Debug, Clone, Deserialize)] #[serde(rename_all = "camelCase")] pub struct PairRequestInput { pub device_id: Option<String>, pub device_name: String }
#[derive(Debug, Clone, Deserialize)] pub struct TokenQuery { pub token: Option<String> }
#[derive(Debug, Clone, Deserialize)] pub struct SyncRequest { pub item: TextItem, pub targets: Targets }
#[derive(Debug, Clone, Deserialize)] pub struct TextItem { pub id: Option<String>, pub kind: String, pub text: Option<String> }
#[derive(Debug, Clone, Deserialize, Default)] #[serde(rename_all = "camelCase")] pub struct Targets { pub sync_all: bool, #[serde(default)] pub device_ids: Vec<String> }
#[derive(Debug, Clone, Serialize)] #[serde(rename_all = "camelCase")] pub struct BrowserItem { pub id: String, pub kind: String, pub text: Option<String>, pub file: Option<BrowserFile>, pub preview: String, pub created_at: i64, pub updated_at: i64, pub source: String, pub pinned: bool, pub sync_status: String }
#[derive(Debug, Clone, Serialize)] #[serde(rename_all = "camelCase")] pub struct BrowserFile { pub name: String, pub mime_type: String, pub size: i64, pub transfer_status: String, pub download_url: Option<String>, pub thumbnail_url: Option<String> }

#[derive(Clone)] pub struct SseBroker { senders: Arc<Mutex<HashMap<String, broadcast::Sender<ServerEvent>>>>, capacity: usize }
impl SseBroker {
    pub fn new(capacity: usize) -> Self { Self { senders: Arc::new(Mutex::new(HashMap::new())), capacity } }
    pub fn publish(&self, event: ServerEvent) {
        // 在服务端按目标路由，未选中的设备不会收到条目内容。
        for (device_id, sender) in self.senders.lock().expect("SSE senders lock poisoned").iter() {
            if event.target_device_ids.as_ref().map_or(true, |targets| targets.contains(device_id)) {
                let _ = sender.send(event.clone());
            }
        }
    }
    pub fn publish_revoked(&self, device_id: String, now: i64) {
        self.publish(ServerEvent {
            kind: "revoked".into(),
            item: None,
            item_id: None,
            target_device_ids: Some(vec![device_id.clone()]),
            progress_percent: None,
            status: Some("revoked".into()),
            revoked: Some(events::RevokedPayload { device_id, session_id: None, reason: "device_removed".into() }),
            ts: now,
        });
    }
    pub fn subscribe(&self, device_id: String) -> broadcast::Receiver<ServerEvent> {
        self.senders.lock().expect("SSE senders lock poisoned").entry(device_id)
            .or_insert_with(|| broadcast::channel(self.capacity).0).subscribe()
    }
    pub fn is_connected(&self, device_id: &str) -> bool {
        self.senders.lock().expect("SSE senders lock poisoned").get(device_id)
            .is_some_and(|sender| sender.receiver_count() > 0)
    }
}
#[derive(Clone)] pub struct HttpContext { pub store: Store, pub auth: Arc<AuthService>, pub broker: SseBroker, pub presence: Presence, pub transfers: FileTransfer, pub pair_requests: Arc<RwLock<Vec<PairRequest>>>, pub linked_devices: Arc<RwLock<Vec<crate::state::LinkedDevice>>>, pub app: tauri::AppHandle, pub shutdown: watch::Receiver<bool> }

pub fn router(context: HttpContext) -> Router {
    // 安装版的 frontendDist 内嵌在可执行文件中，不能依赖构建机器上的目录。
    #[cfg(feature = "custom-protocol")]
    let web_service = {
        let app = context.app.clone();
        get(move |uri: axum::http::Uri| async move {
            // nest_service 已剥离 /web 前缀，入口令牌只属于查询参数。
            let path = uri.path().trim_start_matches('/');
            let path = if path.is_empty() { "index.html" } else { path };
            match app.asset_resolver().get(path.to_owned()) {
                Some(asset) => ([(axum::http::header::CONTENT_TYPE, asset.mime_type)], asset.bytes).into_response(),
                None => StatusCode::NOT_FOUND.into_response(),
            }
        })
    };
    #[cfg(not(feature = "custom-protocol"))]
    let web_service = {
        let web_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend/dist");
        ServeDir::new(&web_dir).fallback(ServeFile::new(web_dir.join("index.html")))
    };
    Router::new().route("/api/v1/health", get(health)).route("/api/v1/session", get(session)).route("/api/v1/session/activate-entry", post(activate_entry)).route("/api/v1/session/renew", post(renew_session)).route("/api/v1/pair-requests", post(create_pair_request)).route("/api/v1/pair-requests/:id", get(get_pair_request)).route("/api/v1/devices/online", get(online_devices)).route("/api/v1/clipboard-items", get(local_history_only)).route("/api/v1/clipboard-sync", post(clipboard_sync)).route("/api/v1/file-items", post(file_item)).route("/api/v1/file-items/:id", get(file_download)).route("/api/v1/events", get(events)).route("/web", get(|| async { Redirect::permanent("/web/") })).nest_service("/web/", web_service).with_state(context)
}

fn envelope<T: Serialize>(data: T) -> Json<ApiEnvelope<T>> { Json(ApiEnvelope { ok: true, data: Some(data), error: None, ts: now_ms() }) }
fn failure(status: StatusCode, error: ApiError) -> impl IntoResponse { (status, Json(ApiEnvelope::<()> { ok: false, data: None, error: Some(ApiErrorBody { code: error.code.to_string(), message: error.message }), ts: now_ms() })) }
fn no_store(mut response: Response) -> Response { response.headers_mut().insert(CACHE_CONTROL, HeaderValue::from_static("no-store")); response }
pub(crate) fn now_ms() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).expect("clock before epoch").as_millis() as i64 }
async fn health() -> Json<ApiEnvelope<HealthResponse>> { envelope(HealthResponse { service: "localshare".into(), status: "ok".into(), web_base_path: "/web".into(), sse_endpoint: "/api/v1/events".into() }) }
fn token(headers: &HeaderMap, query: &TokenQuery) -> String { headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(str::to_owned).or_else(|| query.token.clone()).unwrap_or_default() }
async fn session(State(ctx): State<HttpContext>, headers: HeaderMap, Query(query): Query<TokenQuery>) -> impl IntoResponse { match ctx.auth.validate(&token(&headers, &query), now_ms()) { Ok(s) => envelope(session_response(s, None)).into_response(), Err(e) => failure(StatusCode::UNAUTHORIZED, e).into_response() } }
async fn renew_session(State(ctx): State<HttpContext>, headers: HeaderMap, Query(query): Query<TokenQuery>) -> impl IntoResponse { match ctx.auth.renew(&token(&headers, &query), now_ms()) { Ok(s) => envelope(session_response(s, None)).into_response(), Err(e) => failure(StatusCode::UNAUTHORIZED, e).into_response() } }
fn session_response(s: crate::store::SessionRecord, credential: Option<String>) -> SessionResponse { SessionResponse { status: s.status, device_id: s.device_id, device_name: s.device_name, expires_at: s.expires_at, token: credential, session_id: s.id } }
async fn activate_entry(State(ctx): State<HttpContext>, Json(input): Json<ActivateEntryRequest>) -> impl IntoResponse { let device_id = input.device_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string()); match ctx.auth.activate_entry(&input.entry_token, &device_id, &input.device_name, now_ms()) { Ok((s, credential)) => { let now = now_ms(); ctx.presence.heartbeat(device_id.clone(), input.device_name.clone(), "web", None); let mut devices = ctx.linked_devices.write().expect("device state lock poisoned"); devices.retain(|device| device.id != device_id); devices.push(crate::state::LinkedDevice { id: device_id, name: input.device_name, kind: "web".into(), online: true, last_ip: None, last_active_at: Some(now) }); no_store(envelope(session_response(s, Some(credential))).into_response()) }, Err(e) => failure(StatusCode::UNAUTHORIZED, e).into_response() } }
async fn create_pair_request(State(ctx): State<HttpContext>, Json(input): Json<PairRequestInput>) -> Response {
    let id = input.device_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let (request, poll_token) = ctx.auth.create_pair_request(id, input.device_name, now_ms());
    ctx.pair_requests.write().expect("pair state lock poisoned").push(request.clone());
    let _ = ctx.app.emit(events::PAIR_REQUEST_PENDING, request.clone());
    notify_pair_request(ctx.app.clone(), request.clone());
    no_store(envelope(PairRequestCreated { request, poll_token }).into_response())
}

fn notify_pair_request(app: tauri::AppHandle, request: PairRequest) {
    std::thread::spawn(move || {
        let mut notification = notify_rust::Notification::new();
        notification
            .summary("新的关联申请")
            .body(&format!("{} 请求关联，点击进行审批", request.device_name))
            .auto_icon();
        if let Ok(handle) = notification.show() {
            let _ = handle.wait_for_response(move |response: &notify_rust::NotificationResponse| {
                if response.is_default_action() {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                    let _ = app.emit(events::PAIR_REQUEST_PENDING, request);
                }
            });
        }
    });
}
async fn get_pair_request(State(ctx): State<HttpContext>, Path(id): Path<String>, headers: HeaderMap) -> Response {
    let Some(poll_token) = headers.get("x-localshare-pair-token").and_then(|value| value.to_str().ok()) else {
        return failure(StatusCode::UNAUTHORIZED, ApiError::new("UNAUTHORIZED", "pairing poll token is required")).into_response();
    };
    match ctx.auth.poll_pair_request(&id, &poll_token, now_ms()) {
        Ok((request, session, credential)) => {
            if request.status != "pending" {
                ctx.pair_requests.write().expect("pair state lock poisoned").retain(|item| item.id != request.id);
            }
            let session = session.map(|value| {
                ctx.presence.heartbeat(request.device_id.clone(), request.device_name.clone(), "web", None);
                session_response(value, credential)
            });
            no_store(envelope(PairRequestPollResponse { request, session }).into_response())
        }
        Err(error) => {
            let status = if error.code == "NOT_FOUND" { StatusCode::NOT_FOUND } else { StatusCode::UNAUTHORIZED };
            failure(status, error).into_response()
        }
    }
}
async fn online_devices(State(ctx): State<HttpContext>, headers: HeaderMap, Query(query): Query<TokenQuery>) -> Response { let session = match ctx.auth.validate(&token(&headers, &query), now_ms()) { Ok(value) => value, Err(error) => return failure(StatusCode::UNAUTHORIZED, error).into_response() }; heartbeat_session(&ctx, &session); envelope(ctx.presence.online()).into_response() }
async fn local_history_only() -> impl IntoResponse { failure(StatusCode::NOT_FOUND, ApiError::new("LOCAL_HISTORY_ONLY", "web history is stored in this browser")) }
fn heartbeat_session(ctx: &HttpContext, session: &crate::store::SessionRecord) { if let (Some(id), Some(name)) = (session.device_id.clone(), session.device_name.clone()) { ctx.presence.heartbeat(id, name, "web", session.last_known_ip.clone()); } }
async fn clipboard_sync(State(ctx): State<HttpContext>, headers: HeaderMap, Query(query): Query<TokenQuery>, Json(input): Json<SyncRequest>) -> impl IntoResponse { if let Err(error) = ctx.auth.validate(&token(&headers, &query), now_ms()) { return failure(StatusCode::UNAUTHORIZED, error).into_response(); } let text = input.item.text.unwrap_or_default(); let saved = match ctx.store.insert_clipboard(SaveClipboardInput { item_kind: "text".into(), content: text.clone(), content_type: "text/plain".into(), hash: format!("web:{}", uuid::Uuid::new_v4()), preview: text.chars().take(160).collect(), char_count: text.chars().count() as i32, file_meta: None, source_kind: "web".into(), source_device_id: None, pinned: false, mark_current: false }) { Ok(item) => item, Err(e) => return failure(StatusCode::INTERNAL_SERVER_ERROR, e).into_response() }; let item = browser_item(&saved); let online = ctx.presence.online(); let delivered: Vec<String> = if input.targets.sync_all { online.iter().map(|d| d.id.clone()).collect() } else { input.targets.device_ids.iter().filter(|id| online.iter().any(|d| d.id.as_str() == (*id).as_str())).cloned().collect() }; let failed = if input.targets.sync_all { Vec::new() } else { input.targets.device_ids.iter().filter(|id| !delivered.iter().any(|delivered_id| delivered_id == *id)).cloned().collect() }; let status = if !failed.is_empty() { "partial" } else if delivered.is_empty() { "failed" } else { "accepted" }; ctx.broker.publish(ServerEvent { kind: "clipboard/received".into(), item: Some(saved.clone()), item_id: None, target_device_ids: Some(delivered.clone()), progress_percent: None, status: Some(status.into()), revoked: None, ts: now_ms() }); let _ = ctx.app.emit(events::CLIPBOARD_REFRESH, events::ClipboardRefreshPayload { item_id: saved.id.clone(), source_kind: saved.source_kind.clone(), observed_at_ms: now_ms() }); envelope(SyncResponse { delivered_device_ids: delivered, failed_device_ids: failed, item }).into_response() }
async fn file_item(State(ctx): State<HttpContext>, headers: HeaderMap, Query(query): Query<TokenQuery>, body: Bytes) -> impl IntoResponse { if let Err(error) = ctx.auth.validate(&token(&headers, &query), now_ms()) { return failure(StatusCode::UNAUTHORIZED, error).into_response(); } let targets = parse_targets(&headers, &body).unwrap_or_default(); let (name, bytes) = parse_multipart(&headers, &body).unwrap_or_else(|| ("upload.bin".into(), body.to_vec())); let transfer = match ctx.transfers.stage(&name, &bytes).await { Ok(value) => value, Err(error) => return failure(StatusCode::INTERNAL_SERVER_ERROR, ApiError::new("FILE_IO", error.to_string())).into_response() }; let saved = match ctx.store.insert_clipboard(SaveClipboardInput { item_kind: "file".into(), content: transfer.path.to_string_lossy().into_owned(), content_type: "application/octet-stream".into(), hash: format!("file:{}", transfer.id), preview: name.clone(), char_count: 0, file_meta: Some(ClipboardFileMeta { file_name: name, extension: String::new(), mime_type: "application/octet-stream".into(), size_bytes: transfer.size_bytes as i64, thumbnail_data_url: None, transfer_state: transfer.status.clone(), progress_percent: transfer.progress_percent, local_path: Some(transfer.path.to_string_lossy().into_owned()), downloaded_at: Some(now_ms()) }), source_kind: "web".into(), source_device_id: None, pinned: false, mark_current: false }) { Ok(item) => item, Err(e) => return failure(StatusCode::INTERNAL_SERVER_ERROR, e).into_response() }; let item = browser_item(&saved); let online = ctx.presence.online(); let delivered: Vec<String> = if targets.sync_all { online.iter().map(|d| d.id.clone()).collect() } else { targets.device_ids.iter().filter(|id| online.iter().any(|d| d.id.as_str() == (*id).as_str())).cloned().collect() }; let failed = if targets.sync_all { Vec::new() } else { targets.device_ids.iter().filter(|id| !delivered.iter().any(|delivered_id| delivered_id == *id)).cloned().collect() }; let status = if !failed.is_empty() { "partial" } else if delivered.is_empty() { "failed" } else { "received" }; ctx.broker.publish(ServerEvent { kind: "file-transfer/progress".into(), item: Some(saved.clone()), item_id: Some(transfer.id), target_device_ids: Some(delivered.clone()), progress_percent: Some(100), status: Some(status.into()), revoked: None, ts: now_ms() }); let _ = ctx.app.emit(events::CLIPBOARD_REFRESH, events::ClipboardRefreshPayload { item_id: saved.id.clone(), source_kind: saved.source_kind.clone(), observed_at_ms: now_ms() }); envelope(SyncResponse { delivered_device_ids: delivered, failed_device_ids: failed, item }).into_response() }
async fn events(State(ctx): State<HttpContext>, headers: HeaderMap, Query(query): Query<TokenQuery>) -> Response {
    let session = match ctx.auth.validate(&token(&headers, &query), now_ms()) {
        Ok(session) => session,
        Err(error) => return failure(StatusCode::UNAUTHORIZED, error).into_response(),
    };
    let device_id = session.device_id.expect("device session has a device id");
    let stop = await_shutdown(ctx.shutdown.clone());
    let stream = BroadcastStream::new(ctx.broker.subscribe(device_id))
        .take_until(stop)
        .filter_map(|message| async move {
            message.ok().map(|event| Ok::<Event, std::convert::Infallible>(Event::default().event(event.kind.clone()).json_data(event).expect("event serializes")))
        });
    Sse::new(stream).keep_alive(KeepAlive::default()).into_response()
}

async fn await_shutdown(mut shutdown: watch::Receiver<bool>) {
    if *shutdown.borrow() {
        return;
    }
    while shutdown.changed().await.is_ok() {
        if *shutdown.borrow() {
            return;
        }
    }
}
async fn file_download(State(ctx): State<HttpContext>, headers: HeaderMap, Query(query): Query<TokenQuery>, Path(id): Path<String>) -> Response {
    if let Err(error) = ctx.auth.validate(&token(&headers, &query), now_ms()) {
        return failure(StatusCode::UNAUTHORIZED, error).into_response();
    }
    let Some(item) = ctx.store.get_clipboard(&id) else {
        return failure(StatusCode::NOT_FOUND, ApiError::new("NOT_FOUND", "file item not found")).into_response();
    };
    let Some(meta) = item.file_meta else {
        return failure(StatusCode::NOT_FOUND, ApiError::new("NOT_FOUND", "file metadata not found")).into_response();
    };
    let shared_path = ctx.transfers.shared_path(&id);
    let path = if shared_path.is_file() {
        shared_path.to_string_lossy().into_owned()
    } else {
        let Some(path) = meta.local_path else {
            return failure(StatusCode::NOT_FOUND, ApiError::new("FILE_UNAVAILABLE", "file is not available")).into_response();
        };
        path
    };
    match ctx.transfers.read_staged(&path).await {
        Ok(bytes) => Response::builder().status(StatusCode::OK).header("content-type", meta.mime_type).body(Body::from(bytes)).unwrap_or_else(|_| failure(StatusCode::INTERNAL_SERVER_ERROR, ApiError::new("FILE_IO", "unable to create file response")).into_response()),
        Err(_) => failure(StatusCode::NOT_FOUND, ApiError::new("FILE_UNAVAILABLE", "file is not available")).into_response(),
    }
}
fn browser_item(item: &ClipboardItemRecord) -> BrowserItem { BrowserItem { id: item.id.clone(), kind: item.item_kind.clone(), text: (item.item_kind == "text").then(|| item.content.clone()), file: item.file_meta.as_ref().map(|meta| BrowserFile { name: meta.file_name.clone(), mime_type: meta.mime_type.clone(), size: meta.size_bytes, transfer_status: meta.transfer_state.clone(), download_url: Some(format!("/api/v1/file-items/{}", item.id)), thumbnail_url: meta.thumbnail_data_url.clone() }), preview: item.preview.clone(), created_at: item.created_at, updated_at: item.updated_at, source: "web".into(), pinned: item.pinned, sync_status: "accepted".into() } }
fn parse_multipart(headers: &HeaderMap, body: &[u8]) -> Option<(String, Vec<u8>)> {
    let content_type = headers.get("content-type")?.to_str().ok()?;
    let boundary = content_type.split("boundary=").nth(1)?.trim_matches('"');
    let marker = format!("--{boundary}").into_bytes();
    let start = body.windows(marker.len()).position(|window| window == marker)? + marker.len();
    let section = &body[start..];
    let split = section.windows(4).position(|window| window == b"\r\n\r\n")?;
    let header = String::from_utf8_lossy(&section[..split]);
    let name = header.split("filename=\"").nth(1).and_then(|v| v.split('"').next()).unwrap_or("upload.bin").to_string();
    let end_marker = format!("\r\n--{boundary}").into_bytes();
    let end = section[split + 4..].windows(end_marker.len()).position(|window| window == end_marker.as_slice()).unwrap_or(section.len() - split - 4);
    Some((name, section[split + 4..split + 4 + end].to_vec()))
}

fn parse_targets(headers: &HeaderMap, body: &[u8]) -> Option<Targets> {
    // The first pass keeps the runtime dependency light, so extract the small JSON field
    // from the multipart payload alongside the file part.
    let content_type = headers.get("content-type")?.to_str().ok()?;
    let boundary = content_type.split("boundary=").nth(1)?.trim_matches('"');
    let marker = format!("name=\"targets\"").into_bytes();
    let start = body.windows(marker.len()).position(|window| window == marker.as_slice())?;
    let section = &body[start + marker.len()..];
    let split = section.windows(4).position(|window| window == b"\r\n\r\n")?;
    let value = String::from_utf8_lossy(&section[split + 4..]);
    let value = value.split(&format!("\r\n--{boundary}")).next()?.trim();
    serde_json::from_str(value).ok()
}
