use serde::Serialize;
use std::sync::{Arc, RwLock};
use uuid::Uuid;

use crate::{auth::AuthService, migration, network, store::Store};
use crate::settings::{DesktopSettings, SettingsService};
use crate::store::ClipboardItemRecord;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapContext {
    pub runtime_version: &'static str,
    pub device_id: String,
    pub status: String,
    pub http_base_url: Option<String>,
}

#[derive(Debug, Default)]
struct RuntimeState {
    status: String,
    http_port: Option<u16>,
}

/// Shared state is intentionally a small shell; domain services will be added
/// behind this boundary as migration and HTTP tasks land.
#[derive(Clone)]
pub struct AppState {
    pub device_id: String,
    pub store: Store,
    pub auth: AuthService,
    pub broker: crate::http_server::SseBroker,
    pub transfers: crate::file_transfer::FileTransfer,
    pub settings: SettingsService,
    pub linked_devices: Arc<RwLock<Vec<LinkedDevice>>>,
    pub pair_requests: Arc<RwLock<Vec<crate::auth::PairRequest>>>,
    runtime: Arc<RwLock<RuntimeState>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedDevice {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub online: bool,
    pub last_ip: Option<String>,
    pub last_active_at: Option<i64>,
}

impl AppState {
    pub fn new() -> Self {
        let data_dir = std::env::var_os("LOCALSHARE_DATA_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(default_data_dir);
        // Probe and back up localShareGO data before opening the new store. The
        // migration layer never writes to the legacy directory; startup remains
        // available when discovery or backup fails.
        let _migration = migration::run(&data_dir);
        let store = Store::open(data_dir.join("state.json")).expect("open localshare store");
        let auth = AuthService::new(store.clone());
        let settings = SettingsService::open(data_dir.join("settings.json")).expect("open localshare settings");
        let device_id = load_or_create_device_id(&data_dir);
        let linked_devices = store.active_device_sessions().into_iter().filter_map(|session| {
            Some(LinkedDevice { id: session.device_id?, name: session.device_name.unwrap_or_else(|| "Web 设备".into()), kind: "web".into(), online: false, last_ip: session.last_known_ip, last_active_at: session.activated_at })
        }).collect();
        Self {
            device_id,
            store,
            auth,
            broker: crate::http_server::SseBroker::new(256),
            transfers: crate::file_transfer::FileTransfer::new(data_dir.join("file-staging")),
            settings,
            linked_devices: Arc::new(RwLock::new(linked_devices)),
            pair_requests: Arc::new(RwLock::new(Vec::new())),
            runtime: Arc::new(RwLock::new(RuntimeState {
                status: "starting".to_string(),
                http_port: None,
            })),
        }
    }

    pub fn bootstrap_context(&self) -> BootstrapContext {
        let runtime = self.runtime.read().expect("runtime state lock poisoned");
        BootstrapContext {
            runtime_version: env!("CARGO_PKG_VERSION"),
            device_id: self.device_id.clone(),
            status: runtime.status.clone(),
            http_base_url: runtime.http_port.map(|port| format!("http://{}:{port}", network::access_host())),
        }
    }

    pub fn set_runtime_status(&self, status: impl Into<String>, port: Option<u16>) {
        let mut runtime = self.runtime.write().expect("runtime state lock poisoned");
        runtime.status = status.into();
        runtime.http_port = port;
    }

    pub fn settings(&self) -> DesktopSettings { self.settings.get() }

    pub fn clipboard_item(&self, id: &str) -> Result<ClipboardItemRecord, crate::apierr::ApiError> {
        self.store.get_clipboard(id).ok_or_else(|| crate::apierr::ApiError::new("NOT_FOUND", "clipboard item not found"))
    }
}

fn default_data_dir() -> std::path::PathBuf {
    if let Some(root) = std::env::var_os("LOCALAPPDATA") {
        return std::path::PathBuf::from(root).join("localShare");
    }
    if let Some(root) = std::env::var_os("XDG_DATA_HOME") {
        return std::path::PathBuf::from(root).join("localshare");
    }
    if let Some(root) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        return std::path::PathBuf::from(root).join(".local").join("share").join("localshare");
    }
    std::env::temp_dir().join("localshare")
}

fn load_or_create_device_id(data_dir: &std::path::Path) -> String {
    let path = data_dir.join("device-id");
    if let Ok(value) = std::fs::read_to_string(&path) {
        let value = value.trim();
        if !value.is_empty() { return value.into(); }
    }
    let id = Uuid::new_v4().to_string();
    let _ = std::fs::create_dir_all(data_dir);
    let _ = std::fs::write(path, &id);
    id
}
