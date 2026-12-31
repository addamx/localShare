use serde::{Deserialize, Serialize};
use std::sync::{Arc, RwLock};
use std::path::PathBuf;
use crate::apierr::ApiError;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopSettings {
    pub shortcut: String,
    #[serde(default = "default_capture_shortcut")]
    pub capture_shortcut: String,
    pub pinned: bool,
    pub start_hidden: bool,
    // 兼容升级前不包含自启动设置的配置文件。
    #[serde(default)]
    pub auto_start: bool,
}

fn default_capture_shortcut() -> String { "Ctrl+Shift+A".into() }

impl Default for DesktopSettings {
    fn default() -> Self {
        Self { shortcut: "CommandOrControl+Shift+V".into(), capture_shortcut: default_capture_shortcut(), pinned: false, start_hidden: false, auto_start: false }
    }
}

#[derive(Clone, Debug)]
pub struct SettingsService { value: Arc<RwLock<DesktopSettings>>, path: Option<PathBuf> }

impl SettingsService {
    pub fn new() -> Self { Self { value: Arc::new(RwLock::new(DesktopSettings::default())), path: None } }
    pub fn open(path: PathBuf) -> Result<Self, ApiError> {
        let value = if path.exists() { serde_json::from_slice(&std::fs::read(&path).map_err(|e| ApiError::new("SETTINGS_IO", e.to_string()))?).map_err(|e| ApiError::new("SETTINGS_JSON", e.to_string()))? } else { DesktopSettings::default() };
        Ok(Self { value: Arc::new(RwLock::new(value)), path: Some(path) })
    }
    pub fn get(&self) -> DesktopSettings { self.value.read().expect("settings lock poisoned").clone() }
    pub fn set(&self, settings: DesktopSettings) -> Result<(), ApiError> {
        if let Some(path) = &self.path {
            if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).map_err(|e| ApiError::new("SETTINGS_IO", e.to_string()))?; }
            let data = serde_json::to_vec_pretty(&settings).map_err(|e| ApiError::new("SETTINGS_JSON", e.to_string()))?;
            std::fs::write(path, data).map_err(|e| ApiError::new("SETTINGS_IO", e.to_string()))?;
        }
        *self.value.write().expect("settings lock poisoned") = settings;
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn old_settings_get_default_capture_shortcut_and_keep_customization() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    std::fs::write(&path, r#"{"shortcut":"Alt+V","pinned":true,"startHidden":false}"#).unwrap();
    let settings = SettingsService::open(path.clone()).unwrap();
    let mut value = settings.get();
    assert_eq!(value.capture_shortcut, "Ctrl+Shift+A");
    assert_eq!(value.shortcut, "Alt+V");
    value.capture_shortcut = "Alt+S".into();
    settings.set(value).unwrap();
    assert_eq!(SettingsService::open(path).unwrap().get().capture_shortcut, "Alt+S");
}
