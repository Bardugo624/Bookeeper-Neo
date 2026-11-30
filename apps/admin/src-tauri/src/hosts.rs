//! The host of each server: this computer, or the VPS over SSH.

use crate::state::AppState;
use bookeeper_admin_core::error::{AdminError, ErrorCode};
use bookeeper_admin_core::host::{Cmd, Host, LocalHost};
use bookeeper_admin_core::model::{Place, ServerId};
use bookeeper_admin_core::secrets::{account, SecretKind};
use bookeeper_admin_core::ssh::{self, SshAuth, SshHost, SshTarget};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct HostPool {
    /// One connection per VPS.
    connections: Mutex<HashMap<ServerId, Arc<SshHost>>>,
    /// One connection is opened at a time per server: two commands that need it do not make
    /// two, and a VPS that is off does not hold the others.
    opening: Mutex<HashMap<ServerId, Arc<tokio::sync::Mutex<()>>>>,
}

/// Whether commands on this host need `sudo -n`: no for root, yes for a user that has it
/// without a password, `not_root` for anyone else.
pub async fn probe_sudo(host: &dyn Host) -> Result<bool, AdminError> {
    let id = host.run(&Cmd::new("id").arg("-u")).await?;
    if id.success() && id.stdout.trim() == "0" {
        return Ok(false);
    }
    let sudo = host.run(&Cmd::new("sudo").args(&["-n", "true"])).await?;
    if sudo.success() {
        Ok(true)
    } else {
        Err(AdminError::new(
            ErrorCode::NotRoot,
            Some(sudo.stderr.trim().to_string()).filter(|s| !s.is_empty()),
        ))
    }
}

impl HostPool {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<ServerId, Arc<SshHost>>> {
        self.connections.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The open connection of a server, if it is still up.
    fn cached(&self, id: &ServerId) -> Option<Arc<SshHost>> {
        let mut map = self.lock();
        match map.get(id) {
            Some(h) if !h.is_closed() => Some(h.clone()),
            Some(_) => {
                map.remove(id);
                None
            }
            None => None,
        }
    }

    /// Keeps `host` as the connection of a server. The one before is closed.
    pub fn put(&self, id: &ServerId, host: Arc<SshHost>) {
        self.lock().insert(id.clone(), host);
    }

    /// Closes the connection of a server (the key or the host key changed, or it was forgotten).
    pub fn drop_conn(&self, id: &ServerId) {
        self.lock().remove(id);
    }

    /// The host of a server. At home it is this computer. A VPS is reached over SSH with the
    /// key in the keychain and the host key the person trusted; a connection that fell is
    /// opened again once.
    pub async fn get(&self, state: &AppState, id: &ServerId) -> Result<Arc<dyn Host>, AdminError> {
        let record = state
            .store
            .get(id)
            .ok_or_else(|| AdminError::new(ErrorCode::NotFound, None))?;
        match record.place {
            Place::Local => Ok(Arc::new(LocalHost::new())),
            Place::Vps => {
                if let Some(h) = self.cached(id) {
                    return Ok(h);
                }
                let gate = self
                    .opening
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .entry(id.clone())
                    .or_default()
                    .clone();
                let _opening = gate.lock().await;
                if let Some(h) = self.cached(id) {
                    return Ok(h);
                }
                let host = match self.open(state, id).await {
                    Err(e) if e.code() == ErrorCode::SshUnreachable => self.open(state, id).await?,
                    other => other?,
                };
                let host = Arc::new(host);
                self.put(id, host.clone());
                Ok(host)
            }
        }
    }

    async fn open(&self, state: &AppState, id: &ServerId) -> Result<SshHost, AdminError> {
        let record = state
            .store
            .get(id)
            .ok_or_else(|| AdminError::new(ErrorCode::NotFound, None))?;
        let vps = record
            .vps
            .clone()
            .ok_or_else(|| AdminError::invalid("vps"))?;
        // No key yet: the access is not set up.
        let key = state
            .secrets
            .get(&account(id, SecretKind::SshKey))?
            .ok_or_else(AdminError::not_ready)?;
        let known = record.host_key.as_ref().map(|k| k.fingerprint.as_str());
        let target = SshTarget {
            host: vps.host,
            port: vps.port,
            user: vps.user,
        };
        let host = ssh::connect(&target, SshAuth::Key(key), known, false).await?;
        let sudo = match &record.layout {
            Some(layout) => layout.sudo,
            None => probe_sudo(&host).await?,
        };
        host.set_sudo(sudo);
        Ok(host)
    }
}
