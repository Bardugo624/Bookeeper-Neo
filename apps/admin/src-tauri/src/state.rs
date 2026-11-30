//! The state shared by every command.

use crate::hosts::HostPool;
use bookeeper_admin_core::error::{AdminError, ErrorCode};
use bookeeper_admin_core::model::{OpKind, ServerId};
use bookeeper_admin_core::progress::Sink;
use bookeeper_admin_core::release;
use bookeeper_admin_core::secrets::{self, KeyringSecrets, MemorySecrets, Secrets};
use bookeeper_admin_core::store::Store;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// One operation per server: the second asks to wait.
#[derive(Default)]
pub struct OpGuard {
    running: Arc<Mutex<HashMap<ServerId, OpKind>>>,
}

/// Frees the server when it is dropped.
#[derive(Debug)]
pub struct OpTicket {
    id: ServerId,
    running: Arc<Mutex<HashMap<ServerId, OpKind>>>,
}

impl Drop for OpTicket {
    fn drop(&mut self) {
        self.running
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&self.id);
    }
}

impl OpGuard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts `op` on `id`; `busy` when another one is running.
    pub fn begin(&self, id: &ServerId, op: OpKind) -> Result<OpTicket, AdminError> {
        let mut map = self.running.lock().unwrap_or_else(|p| p.into_inner());
        if map.contains_key(id) {
            return Err(AdminError::new(ErrorCode::Busy, None));
        }
        map.insert(id.clone(), op);
        Ok(OpTicket {
            id: id.clone(),
            running: self.running.clone(),
        })
    }

    /// The operation running on `id`.
    pub fn current(&self, id: &ServerId) -> Option<OpKind> {
        self.running
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(id)
            .copied()
    }
}

pub struct AppState {
    pub store: Store,
    pub secrets: Arc<dyn Secrets>,
    pub keychain_ok: bool,
    pub http: reqwest::Client,
    pub data_dir: PathBuf,
    pub sink: Arc<dyn Sink>,
    pub hosts: HostPool,
    pub ops: OpGuard,
    /// Where the server releases live.
    pub base: String,
    /// The public key of the signatures.
    pub pubkey: Option<&'static str>,
    pub computer_name: String,
}

impl AppState {
    /// The state on top of the given secrets, with `keychain_ok` as the probe says.
    pub fn new(
        data_dir: PathBuf,
        secrets: Arc<dyn Secrets>,
        sink: Arc<dyn Sink>,
    ) -> Result<Self, AdminError> {
        let store = Store::open(&data_dir)?;
        let keychain_ok = secrets::probe(secrets.as_ref());
        Ok(AppState {
            store,
            secrets,
            keychain_ok,
            http: reqwest::Client::new(),
            data_dir,
            sink,
            hosts: HostPool::new(),
            ops: OpGuard::new(),
            base: std::env::var("BOOKEEPER_UPDATES_BASE")
                .ok()
                .filter(|b| !b.trim().is_empty())
                .unwrap_or_else(|| release::BASE.to_string()),
            pubkey: option_env!("BOOKEEPER_UPDATER_PUBKEY").filter(|k| !k.trim().is_empty()),
            computer_name: gethostname::gethostname().to_string_lossy().into_owned(),
        })
    }

    /// The real one: the system keychain, or memory (and `keychain_ok` false) when it is silent.
    pub fn open(data_dir: PathBuf, sink: Arc<dyn Sink>) -> Result<Self, AdminError> {
        let real: Arc<dyn Secrets> = Arc::new(KeyringSecrets);
        if secrets::probe(real.as_ref()) {
            return Self::new(data_dir, real, sink);
        }
        tracing::warn!("the keychain does not answer");
        let mut state = Self::new(data_dir, Arc::new(MemorySecrets::new()), sink)?;
        state.keychain_ok = false;
        Ok(state)
    }
}
