use tauri::{AppHandle, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
use tauri_plugin_autostart::ManagerExt;
use crate::{apierr::ApiError, auth::PairRequest, clipboard, network, state::{AppState, BootstrapContext, LinkedDevice}, store::{ClipboardItemRecord, ClipboardListQuery}};
use crate::settings::DesktopSettings;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectivityReport { pub listening: bool, pub address: String, pub port: u16, pub health: String, pub summary: String }
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryCredential { pub session_id: String, pub token: String, pub expires_at: i64 }

#[tauri::command]
pub fn get_bootstrap_context(state: State<'_, AppState>) -> Result<BootstrapContext, ApiError> { Ok(state.bootstrap_context()) }
#[tauri::command]
pub fn list_clipboard_items(app: AppHandle, state: State<'_, AppState>, search: Option<String>, offset: usize, limit: usize) -> Result<Vec<ClipboardItemRecord>, ApiError> {
    let mut items = state.store.list_clipboard(ClipboardListQuery { search, offset, limit: Some(limit), ..Default::default() });
    // 旧版 Web 上传统一标为二进制文件，按原始文件名补全图片类型。
    for meta in items.iter_mut().filter_map(|item| item.file_meta.as_mut()) {
        if meta.mime_type == "application/octet-stream" {
            if let Some(ext) = std::path::Path::new(&meta.file_name).extension().and_then(|ext| ext.to_str()) {
                meta.mime_type = clipboard::mime_type_for_extension(ext);
            }
        }
    }
    // 仅开放列表内图片的本地路径，供 WebView 显示缩略预览。
    let scope = app.asset_protocol_scope();
    for meta in items.iter().filter_map(|item| item.file_meta.as_ref()).filter(|meta| meta.mime_type.starts_with("image/")) {
        if let Some(path) = &meta.local_path {
            scope.allow_file(path).map_err(|error| ApiError::new("IMAGE_PREVIEW_FAILED", error.to_string()))?;
        }
    }
    Ok(items)
}
#[tauri::command]
pub fn activate_clipboard_item(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), ApiError> {
    let item = state.clipboard_item(&id)?;
    if !state.settings().pinned {
        if let Some(window) = app.get_webview_window("main") {
            window.hide().map_err(|error| ApiError::new("WINDOW_HIDE_FAILED", error.to_string()))?;
        }
    }
    match item.item_kind.as_str() {
        "text" => clipboard::copy_text(&item.content)?,
        "file" => {
            let meta = item.file_meta.ok_or_else(|| ApiError::new("FILE_UNAVAILABLE", "文件尚未下载到本机"))?;
            let path = meta.local_path.ok_or_else(|| ApiError::new("FILE_UNAVAILABLE", "文件尚未下载到本机"))?;
            if !std::path::Path::new(&path).is_file() {
                return Err(ApiError::new("FILE_UNAVAILABLE", "文件尚未下载到本机"));
            }
            if meta.mime_type.starts_with("image/") {
                clipboard::copy_image(&path)?;
            } else {
                clipboard::copy_file(&path)?;
            }
        }
        _ => return Err(ApiError::new("UNSUPPORTED_ITEM", "当前记录类型不支持激活")),
    }
    // 普通模式先隐藏再更新列表；置顶模式保留窗口，复制后直接更新最近使用时间。
    state.store.mark_current(&id)
}
#[tauri::command]
pub async fn share_clipboard_item(state: State<'_, AppState>, id: String, device_id: String) -> Result<(), ApiError> {
    let linked = state.linked_devices.read().expect("device state lock poisoned").iter().any(|device| device.id == device_id);
    if !linked || !state.broker.is_connected(&device_id) {
        return Err(ApiError::new("DEVICE_OFFLINE", "设备未连接，请在该设备打开 localShare 页面"));
    }
    let mut item = state.clipboard_item(&id)?;
    if let Some(meta) = item.file_meta.as_mut() {
        let path = meta.local_path.as_deref().ok_or_else(|| ApiError::new("FILE_UNAVAILABLE", "文件尚未下载到本机"))?;
        // 共享下载副本，不改变原条目的路径，也不向远端暴露本机文件路径。
        state.transfers.stage_shared(&id, path).await.map_err(|error| ApiError::new("FILE_IO", error.to_string()))?;
        meta.local_path = None;
        meta.transfer_state = "received".into();
        meta.progress_percent = 100;
        item.content.clear();
    }
    let now = now_ms();
    item.updated_at = now;
    item.pinned = false;
    item.is_current = false;
    state.broker.publish(crate::http_server::ServerEvent {
        kind: "clipboard/received".into(), item: Some(item), item_id: Some(id),
        target_device_ids: Some(vec![device_id]), progress_percent: None,
        status: Some("accepted".into()), revoked: None, ts: now,
    });
    Ok(())
}
#[tauri::command]
pub fn update_clipboard_item_pin(state: State<'_, AppState>, id: String, pinned: bool) -> Result<ClipboardItemRecord, ApiError> { state.store.set_pinned(&id, pinned) }
#[tauri::command]
pub fn delete_clipboard_item(state: State<'_, AppState>, id: String) -> Result<(), ApiError> { state.store.delete_clipboard(&id) }
#[tauri::command]
pub fn clear_clipboard_history(state: State<'_, AppState>) -> Result<(), ApiError> {
    loop {
        let items = state.store.list_clipboard(ClipboardListQuery { include_deleted: false, limit: Some(200), ..Default::default() });
        if items.is_empty() { break; }
        for item in items { state.store.delete_clipboard(&item.id)?; }
    }
    Ok(())
}
#[tauri::command]
pub fn copy_text(text: String) -> Result<(), ApiError> { clipboard::copy_text(&text) }
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    #[serde(flatten)]
    settings: DesktopSettings,
    capture_shortcut_registered: bool,
}

#[tauri::command]
pub fn get_desktop_settings(app: AppHandle, state: State<'_, AppState>) -> Result<SettingsView, ApiError> {
    let mut settings = state.settings();
    // 以系统启动项为准，反映用户在应用外修改的自启动状态。
    settings.auto_start = app.autolaunch().is_enabled().map_err(|error| ApiError::new("AUTOSTART_READ_FAILED", error.to_string()))?;
    let capture_shortcut_registered = app.global_shortcut().is_registered(settings.capture_shortcut.as_str())
        && settings.shortcut.parse::<Shortcut>().ok() != settings.capture_shortcut.parse().ok();
    Ok(SettingsView { settings, capture_shortcut_registered })
}
#[tauri::command]
pub fn update_desktop_settings(app: AppHandle, state: State<'_, AppState>, settings: DesktopSettings) -> Result<(), ApiError> {
    validate_shortcut(&settings.shortcut)?;
    validate_shortcut(&settings.capture_shortcut)?;
    let previous = state.settings();
    let shortcuts = app.global_shortcut();
    let keys = |s: &DesktopSettings| [s.shortcut.parse::<Shortcut>().ok(), s.capture_shortcut.parse::<Shortcut>().ok()];
    let next = keys(&settings);
    if next[1].is_none() || (!settings.shortcut.is_empty() && next[0].is_none()) {
        return Err(ApiError::new("INVALID_SHORTCUT", "不支持此快捷键组合"));
    }
    if next[0] == next[1] {
        return Err(ApiError::new("INVALID_SHORTCUT", "截图和显示窗口不能使用相同的快捷键"));
    }
    if let Some(window) = app.get_webview_window("main") {
        window.set_always_on_top(settings.pinned).map_err(|error| ApiError::new("WINDOW_UPDATE_FAILED", error.to_string()))?;
    }
    let autostart = app.autolaunch();
    let auto_start_enabled = autostart.is_enabled().map_err(|error| ApiError::new("AUTOSTART_READ_FAILED", error.to_string()))?;
    // 仅在开关变化时修改启动项；Windows 删除不存在的启动项会报错。
    if settings.auto_start != auto_start_enabled {
        if settings.auto_start {
            autostart.enable()
        } else {
            autostart.disable()
        }.map_err(|error| ApiError::new("AUTOSTART_UPDATE_FAILED", error.to_string()))?;
    }
    // 先注册新组合，失败时保留原来的快捷键。比较解析后的按键以兼容 Ctrl 和 CommandOrControl。
    let old = keys(&previous);
    let changed = [previous.shortcut != settings.shortcut, previous.capture_shortcut != settings.capture_shortcut];
    let mut registered = Vec::new();
    let update = || -> Result<(), ApiError> {
        for (index, key) in next.iter().enumerate() {
            if let Some(key) = key {
                if changed[index] && !shortcuts.is_registered(*key) {
                    shortcuts.register(*key).map_err(|_| ApiError::new("SHORTCUT_UPDATE_FAILED", "快捷键已被占用或无法注册，请更换组合"))?;
                    registered.push(*key);
                }
            }
        }
        state.settings.set(settings)
    };
    if let Err(error) = update() {
        for key in registered { let _ = shortcuts.unregister(key); }
        return Err(error);
    }
    for key in old.into_iter().flatten() {
        if !next.contains(&Some(key)) && shortcuts.is_registered(key) {
            shortcuts.unregister(key).map_err(|e| ApiError::new("SHORTCUT_UPDATE_FAILED", e.to_string()))?;
        }
    }
    Ok(())
}

fn validate_shortcut(shortcut: &str) -> Result<(), ApiError> {
    if shortcut.is_empty() { return Ok(()); }
    // Tauri shortcuts are modifier/key tokens separated by '+'. Require one
    // modifier and a distinct final key so a bare modifier cannot be registered.
    let parts: Vec<_> = shortcut.split('+').filter(|part| !part.is_empty()).collect();
    let has_modifier = parts.iter().any(|part| matches!(*part, "CommandOrControl" | "Control" | "Ctrl" | "Alt" | "Shift" | "Super" | "Command" | "Meta"));
    if parts.len() < 2 || !has_modifier {
        return Err(ApiError::new("INVALID_SHORTCUT", "快捷键需要至少一个修饰键和一个主键"));
    }
    Ok(())
}
#[tauri::command]
pub fn get_connectivity_report(state: State<'_, AppState>) -> Result<ConnectivityReport, ApiError> {
    let context = state.bootstrap_context();
    let port = context.http_base_url.as_deref().and_then(|url| url.rsplit(':').next()).and_then(|v| v.parse().ok()).unwrap_or(0);
    let listening = context.http_base_url.is_some();
    Ok(ConnectivityReport { listening, address: network::access_host(), port, health: if listening { "healthy" } else { "offline" }.into(), summary: if listening { "局域网服务运行中" } else { "局域网服务未启动" }.into() })
}
#[tauri::command]
pub fn rotate_session_token(state: State<'_, AppState>) -> Result<EntryCredential, ApiError> {
    let (session, token) = state.auth.rotate_entry(now_ms())?;
    Ok(EntryCredential { session_id: session.id, token, expires_at: session.expires_at })
}
#[tauri::command]
pub fn list_linked_web_devices(state: State<'_, AppState>) -> Result<Vec<LinkedDevice>, ApiError> {
    let mut devices = state.linked_devices.read().expect("device state lock poisoned").clone();
    for device in &mut devices { device.online = state.broker.is_connected(&device.id); }
    Ok(devices)
}
#[tauri::command]
pub fn remove_linked_web_device(state: State<'_, AppState>, id: String) -> Result<(), ApiError> {
    let now = now_ms();
    state.auth.revoke_device_sessions(&id, now)?;
    state.broker.publish_revoked(id.clone(), now);
    state.linked_devices.write().expect("device state lock poisoned").retain(|device| device.id != id);
    Ok(())
}
#[tauri::command]
pub fn list_pair_requests(state: State<'_, AppState>) -> Result<Vec<PairRequest>, ApiError> { Ok(state.pair_requests.read().expect("pair state lock poisoned").iter().filter(|r| r.status == "pending").cloned().collect()) }
#[tauri::command]
pub fn request_pairing(state: State<'_, AppState>, device_id: String, device_name: String) -> Result<PairRequest, ApiError> {
    let (request, _poll_token) = state.auth.create_pair_request(device_id, device_name, now_ms());
    state.pair_requests.write().expect("pair state lock poisoned").push(request.clone());
    Ok(request)
}
#[tauri::command]
pub fn approve_pair_request(state: State<'_, AppState>, id: String) -> Result<(), ApiError> {
    let (request, _session, _credential) = state.auth.approve_pair_request(&id, now_ms())?;
    state.linked_devices.write().expect("device state lock poisoned").push(LinkedDevice {
        id: request.device_id.clone(), name: request.device_name.clone(), kind: "web".into(), online: true,
        last_ip: None, last_active_at: Some(now_ms()),
    });
    state.pair_requests.write().expect("pair state lock poisoned").retain(|item| item.id != request.id);
    Ok(())
}
#[tauri::command]
pub fn reject_pair_request(state: State<'_, AppState>, id: String) -> Result<(), ApiError> {
    state.auth.reject_pair_request(&id)?;
    state.pair_requests.write().expect("pair state lock poisoned").retain(|item| item.id != id);
    Ok(())
}
fn now_ms() -> i64 { use std::time::{SystemTime, UNIX_EPOCH}; SystemTime::now().duration_since(UNIX_EPOCH).expect("clock before epoch").as_millis() as i64 }
