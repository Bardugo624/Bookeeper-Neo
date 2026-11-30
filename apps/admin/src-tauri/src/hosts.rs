//! The host of each server: this computer, or the VPS over SSH.

use crate::state::AppState;
use bookeeper_admin_core::error::{AdminError, ErrorCode};
use bookeeper_admin_core::host::{Host, LocalHost};
use bookeeper_admin_core::model::{Place, ServerId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct HostPool {
    #[allow(dead_code)] // the SSH branch (admin-core-ssh) keeps one connection per server here
    connections: Mutex<HashMap<ServerId, Arc<dyn Host>>>,
}

impl HostPool {
    pub fn new() -> Self {
        Self::default()
    }

    /// The host of a server. At home it is this computer. A VPS is not ready yet.
    pub async fn get(&self, state: &AppState, id: &ServerId) -> Result<Arc<dyn Host>, AdminError> {
        let record = state
            .store
            .get(id)
            .ok_or_else(|| AdminError::new(ErrorCode::NotFound, None))?;
        match record.place {
            Place::Local => Ok(Arc::new(LocalHost::new())),
            Place::Vps => Err(AdminError::not_ready()),
        }
    }
}
