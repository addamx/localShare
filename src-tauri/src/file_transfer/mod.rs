use serde::Serialize;
use std::{path::PathBuf, sync::{Arc, Mutex}};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferRecord { pub id: String, pub file_name: String, pub size_bytes: u64, pub status: String, pub progress_percent: i32, pub path: PathBuf }

#[derive(Clone)]
pub struct FileTransfer { root: PathBuf, records: Arc<Mutex<Vec<TransferRecord>>> }

impl FileTransfer {
    pub fn new(root: impl Into<PathBuf>) -> Self { Self { root: root.into(), records: Arc::new(Mutex::new(Vec::new())) } }
    pub async fn stage(&self, file_name: &str, bytes: &[u8]) -> std::io::Result<TransferRecord> {
        tokio::fs::create_dir_all(&self.root).await?;
        let id = Uuid::new_v4().to_string();
        let path = self.root.join(format!("{id}-{}", sanitize_name(file_name)));
        tokio::fs::write(&path, bytes).await?;
        let record = TransferRecord { id, file_name: file_name.to_string(), size_bytes: bytes.len() as u64, status: "received".into(), progress_percent: 100, path };
        self.records.lock().expect("transfer lock poisoned").push(record.clone());
        Ok(record)
    }
    pub fn get(&self, id: &str) -> Option<TransferRecord> { self.records.lock().expect("transfer lock poisoned").iter().find(|item| item.id == id).cloned() }

    pub fn shared_path(&self, item_id: &str) -> PathBuf {
        self.root.join("shared").join(item_id)
    }

    pub async fn stage_shared(&self, item_id: &str, source: &str) -> std::io::Result<()> {
        tokio::fs::create_dir_all(self.root.join("shared")).await?;
        tokio::fs::copy(source, self.shared_path(item_id)).await?;
        Ok(())
    }

    pub async fn read_staged(&self, path: &str) -> std::io::Result<Vec<u8>> {
        let root = tokio::fs::canonicalize(&self.root).await?;
        let candidate = tokio::fs::canonicalize(path).await?;
        if !candidate.starts_with(root) {
            return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "file path outside staging directory"));
        }
        tokio::fs::read(candidate).await
    }
}

fn sanitize_name(name: &str) -> String { name.rsplit(['/', '\\']).next().unwrap_or("file").chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')).collect::<String>().trim_matches('.').to_string() }
