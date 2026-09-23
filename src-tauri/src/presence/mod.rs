use serde::Serialize;
use std::{collections::HashMap, sync::{Arc, Mutex}};
use crate::http_server::now_ms;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineDevice {
    pub id: String,
    pub name: String,
    pub device_type: String,
    pub online: bool,
    pub last_ip: Option<String>,
    pub last_active_at: i64,
}

#[derive(Clone, Default)]
pub struct Presence { devices: Arc<Mutex<HashMap<String, OnlineDevice>>> }

impl Presence {
    pub fn new() -> Self { Self::default() }
    pub fn heartbeat(&self, id: impl Into<String>, name: impl Into<String>, device_type: impl Into<String>, ip: Option<String>) {
        let id = id.into();
        self.devices.lock().expect("presence lock poisoned").insert(id.clone(), OnlineDevice { id, name: name.into(), device_type: device_type.into(), online: true, last_ip: ip, last_active_at: now_ms() });
    }
    pub fn online(&self) -> Vec<OnlineDevice> {
        let cutoff = now_ms() - 90_000;
        self.devices.lock().expect("presence lock poisoned").values().filter(|device| device.online && device.last_active_at >= cutoff).cloned().collect()
    }
    pub fn mark_offline(&self, id: &str) { if let Some(device) = self.devices.lock().expect("presence lock poisoned").get_mut(id) { device.online = false; } }
}
