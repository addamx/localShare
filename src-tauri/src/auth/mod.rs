use crate::{apierr::ApiError, store::{DeviceRecord, SessionRecord, Store}};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, sync::{Arc, Mutex}};
use uuid::Uuid;

pub const TOKEN_TTL_MS: i64 = 60 * 60 * 1000;

#[derive(Clone, Debug)]
pub struct AuthService { store: Store, state: Arc<Mutex<AuthState>> }

#[derive(Debug, Default)]
struct AuthState { entry: Option<(String, String, i64)>, pair_requests: HashMap<String, PairRequestRecord> }

#[derive(Debug, Clone)]
struct PairRequestRecord {
    request: PairRequest,
    poll_token_hash: Option<String>,
    credential: Option<String>,
    session: Option<SessionRecord>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairRequest { pub id: String, pub device_id: String, pub device_name: String, pub status: String, pub created_at: i64, pub expires_at: i64 }

impl AuthService {
    pub fn new(store: Store) -> Self { Self { store, state: Arc::new(Mutex::new(AuthState::default())) } }

    pub fn ensure_entry(&self, now: i64) -> Result<(SessionRecord, String), ApiError> {
        let mut state = self.state.lock().expect("auth lock poisoned");
        if let Some((id, token, expires)) = &state.entry { if *expires > now { if let Some(session) = self.store.session_by_id(id) { return Ok((session, token.clone())); } } }
        let token = Uuid::new_v4().to_string(); let id = Uuid::new_v4().to_string();
        let session = self.store.create_session(SessionRecord { id: id.clone(), kind: "entry".into(), token_hash: hash_token(&token), device_id: None, device_name: None, last_known_ip: None, expires_at: now + TOKEN_TTL_MS, status: "pending".into(), created_at: now, activated_at: None, rotated_at: None, revoked_at: None })?;
        state.entry = Some((id, token.clone(), now + TOKEN_TTL_MS)); Ok((session, token))
    }

    pub fn rotate_entry(&self, now: i64) -> Result<(SessionRecord, String), ApiError> {
        let previous_id = {
            let mut state = self.state.lock().expect("auth lock poisoned");
            let previous_id = state.entry.as_ref().map(|entry| entry.0.clone());
            state.entry = None;
            previous_id
        };
        if let Some(id) = previous_id {
            self.store.update_session_status(&id, "revoked", now)?;
        }
        self.ensure_entry(now)
    }

    pub fn activate_entry(&self, token: &str, device_id: &str, device_name: &str, now: i64) -> Result<(SessionRecord, String), ApiError> {
        let mut state = self.state.lock().expect("auth lock poisoned");
        let entry_id = state.entry.as_ref().filter(|(_, current, expires)| current == token && *expires > now).map(|x| x.0.clone()).ok_or_else(|| ApiError::new("UNAUTHORIZED", "invalid or expired entry token"))?;
        let credential = Uuid::new_v4().to_string();
        let session = self.store.create_session(SessionRecord { id: Uuid::new_v4().to_string(), kind: "device".into(), token_hash: hash_token(&credential), device_id: Some(device_id.trim().into()), device_name: Some(device_name.trim().into()), last_known_ip: None, expires_at: now + TOKEN_TTL_MS, status: "active".into(), created_at: now, activated_at: Some(now), rotated_at: None, revoked_at: None })?;
        self.store.update_session_status(&entry_id, "consumed", now)?; state.entry = None; Ok((session, credential))
    }

    pub fn validate(&self, token: &str, now: i64) -> Result<SessionRecord, ApiError> {
        self.store.session_by_hash(&hash_token(token), now).ok_or_else(|| ApiError::new("UNAUTHORIZED", "invalid or expired device credential"))
    }

    pub fn renew(&self, token: &str, now: i64) -> Result<SessionRecord, ApiError> {
        let session = self.validate(token, now)?;
        self.store.renew_session(&session.id, now + TOKEN_TTL_MS)
    }

    pub fn revoke_device_sessions(&self, device_id: &str, now: i64) -> Result<(), ApiError> {
        self.store.revoke_sessions_for_device(device_id, now)
    }

    /// Creates a browser pairing request and returns a separate polling capability.
    /// The capability is retained as a hash and can claim the approved credential once.
    pub fn create_pair_request(&self, device_id: String, device_name: String, now: i64) -> (PairRequest, String) {
        let request = PairRequest { id: Uuid::new_v4().to_string(), device_id, device_name, status: "pending".into(), created_at: now, expires_at: now + 5 * 60 * 1000 };
        let poll_token = Uuid::new_v4().to_string();
        self.state.lock().expect("auth lock poisoned").pair_requests.insert(request.id.clone(), PairRequestRecord { request: request.clone(), poll_token_hash: Some(hash_token(&poll_token)), credential: None, session: None });
        (request, poll_token)
    }

    pub fn pair_request(&self, id: &str, now: i64) -> Option<PairRequest> {
        let mut state = self.state.lock().expect("auth lock poisoned"); let record = state.pair_requests.get_mut(id)?;
        if record.request.status == "pending" && record.request.expires_at <= now { record.request.status = "expired".into(); }
        Some(record.request.clone())
    }

    /// Polls a request using its one-time browser capability. The approved device
    /// credential is removed from the record when first returned.
    pub fn poll_pair_request(&self, id: &str, poll_token: &str, now: i64) -> Result<(PairRequest, Option<SessionRecord>, Option<String>), ApiError> {
        let mut state = self.state.lock().expect("auth lock poisoned");
        let record = state.pair_requests.get_mut(id).ok_or_else(|| ApiError::new("NOT_FOUND", "pair request not found"))?;
        let poll_token_hash = hash_token(poll_token);
        if record.poll_token_hash.as_deref() != Some(poll_token_hash.as_str()) {
            return Err(ApiError::new("UNAUTHORIZED", "invalid pairing poll token"));
        }
        if record.request.status == "pending" && record.request.expires_at <= now { record.request.status = "expired".into(); }
        let session = record.session.clone();
        let credential = record.credential.take();
        if credential.is_some() || record.request.status == "rejected" || record.request.status == "expired" {
            record.poll_token_hash = None;
        }
        Ok((record.request.clone(), session, credential))
    }

    pub fn approve_pair_request(&self, id: &str, now: i64) -> Result<(PairRequest, SessionRecord, String), ApiError> {
        let mut state = self.state.lock().expect("auth lock poisoned"); let record = state.pair_requests.get_mut(id).ok_or_else(|| ApiError::new("NOT_FOUND", "pair request not found"))?;
        if record.request.status != "pending" || record.request.expires_at <= now { return Err(ApiError::new("INVALID_ARGUMENT", "pair request is not pending")); }
        let credential = Uuid::new_v4().to_string(); let session = self.store.create_session(SessionRecord { id: Uuid::new_v4().to_string(), kind: "device".into(), token_hash: hash_token(&credential), device_id: Some(record.request.device_id.clone()), device_name: Some(record.request.device_name.clone()), last_known_ip: None, expires_at: now + TOKEN_TTL_MS, status: "active".into(), created_at: now, activated_at: Some(now), rotated_at: None, revoked_at: None })?;
        record.request.status = "approved".into(); record.credential = Some(credential.clone()); record.session = Some(session.clone()); Ok((record.request.clone(), session, credential))
    }

    pub fn reject_pair_request(&self, id: &str) -> Result<PairRequest, ApiError> {
        let mut state = self.state.lock().expect("auth lock poisoned"); let record = state.pair_requests.get_mut(id).ok_or_else(|| ApiError::new("NOT_FOUND", "pair request not found"))?;
        if record.request.status != "pending" { return Err(ApiError::new("INVALID_ARGUMENT", "pair request is not pending")); }
        record.request.status = "rejected".into(); Ok(record.request.clone())
    }

}

pub fn hash_token(token: &str) -> String { let mut h = Sha256::new(); h.update(token.as_bytes()); format!("{:x}", h.finalize()) }

// Small Store extensions keep auth rules out of HTTP handlers.
impl Store {
    fn create_session(&self, session: SessionRecord) -> Result<SessionRecord, ApiError> { self.insert_session(session) }
    fn session_by_id(&self, id: &str) -> Option<SessionRecord> { self.find_session_by_id(id) }
    fn session_by_hash(&self, hash: &str, now: i64) -> Option<SessionRecord> { self.find_active_session(hash, now) }
    fn update_session_status(&self, id: &str, status: &str, now: i64) -> Result<(), ApiError> { self.set_session_status(id, status, now) }
}

pub fn device_summary(session: &SessionRecord) -> DeviceRecord { DeviceRecord { id: session.device_id.clone().unwrap_or_default(), kind: "web".into(), name: session.device_name.clone().unwrap_or_default(), created_at: session.created_at, updated_at: session.created_at, ..Default::default() } }
