//! Uninstall, restart, the key of Google, Caddy and the domain (`CONTRATTO.md` §3, §7).
//!
//! The work is in `bookeeper_admin_core::keys`; here are the host of the server, the real
//! network, the keychain and the rule of one operation at a time.

use crate::error::CmdError;
use crate::state::{AppState, OpTicket};
use bookeeper_admin_core::error::{AdminError, ErrorCode};
use bookeeper_admin_core::host::Host;
use bookeeper_admin_core::install::{InstallCtx, Timeouts};
use bookeeper_admin_core::keys;
use bookeeper_admin_core::model::{
    GoogleKeyInfo, GoogleKeySave, GoogleState, OpKind, OpOutcome, Place, ServerId, ServerRecord,
};
use bookeeper_admin_core::net::RealNet;
use bookeeper_admin_core::secrets::{account, SecretKind};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State;

fn record(state: &AppState, id: &ServerId) -> Result<ServerRecord, AdminError> {
    state
        .store
        .get(id)
        .ok_or_else(|| AdminError::new(ErrorCode::NotFound, None))
}

fn not_admin_managed() -> AdminError {
    AdminError::new(ErrorCode::NotAdminManaged, None)
}

fn keychain(state: &AppState) -> Result<(), AdminError> {
    if state.keychain_ok {
        Ok(())
    } else {
        Err(AdminError::new(ErrorCode::KeychainUnavailable, None))
    }
}

/// What a context borrows: the host of the server and the network.
struct Parts {
    host: Arc<dyn Host>,
    net: RealNet,
    local_dir: Option<PathBuf>,
}

impl Parts {
    async fn of(state: &AppState, rec: &ServerRecord) -> Result<Parts, AdminError> {
        Ok(Parts {
            host: state.hosts.get(state, &rec.id).await?,
            net: RealNet::new(),
            local_dir: (rec.place == Place::Local)
                .then(|| state.data_dir.join("servers").join(&rec.id)),
        })
    }

    fn ctx<'a>(&'a self, state: &'a AppState, id: &ServerId) -> InstallCtx<'a> {
        InstallCtx {
            host: self.host.as_ref(),
            net: &self.net,
            sink: state.sink.as_ref(),
            store: &state.store,
            secrets: state.secrets.as_ref(),
            base: &state.base,
            pubkey: state.pubkey,
            id: id.clone(),
            local_dir: self.local_dir.clone(),
            timeouts: Timeouts::real(),
        }
    }
}

/// The ticket of the operation and the parts of its context. A host that cannot be reached is
/// left to the caller: an operation answers with an outcome that failed, not with an error.
async fn begin(
    state: &AppState,
    rec: &ServerRecord,
    op: OpKind,
) -> Result<(OpTicket, Result<Parts, AdminError>), AdminError> {
    let ticket = state.ops.begin(&rec.id, op)?;
    Ok((ticket, Parts::of(state, rec).await))
}

/// Runs `$work` (a function of the context) as an operation that answers with an outcome.
macro_rules! outcome_of {
    ($state:expr, $rec:expr, $op:expr, |$ctx:ident| $work:expr) => {{
        let (_ticket, parts) = begin($state, $rec, $op).await?;
        match parts {
            Ok(parts) => {
                let $ctx = parts.ctx($state, &$rec.id);
                Ok($work.await)
            }
            Err(e) => Ok(OpOutcome::from_error(&e, None)),
        }
    }};
}

/// Runs `$work` (a function of the context) as an operation that answers with a value.
macro_rules! value_of {
    ($state:expr, $rec:expr, $op:expr, |$ctx:ident| $work:expr) => {{
        let (_ticket, parts) = begin($state, $rec, $op).await?;
        let parts = parts?;
        let $ctx = parts.ctx($state, &$rec.id);
        $work.await
    }};
}

// ---------------------------------------------------------------- uninstall and restart

pub async fn server_uninstall_impl(
    state: &AppState,
    id: ServerId,
    delete_data: bool,
) -> Result<OpOutcome, AdminError> {
    let rec = record(state, &id)?;
    // Only a server that Admin installed; a server that was taken over is not Admin's to remove.
    if !rec.layout.as_ref().is_some_and(|l| l.marker) {
        return Err(not_admin_managed());
    }
    outcome_of!(state, &rec, OpKind::Uninstall, |ctx| keys::uninstall(
        &ctx,
        delete_data
    ))
}

#[tauri::command]
pub async fn server_uninstall(
    state: State<'_, AppState>,
    id: ServerId,
    delete_data: bool,
) -> Result<OpOutcome, CmdError> {
    server_uninstall_impl(&state, id, delete_data)
        .await
        .map_err(Into::into)
}

pub async fn server_restart_impl(state: &AppState, id: ServerId) -> Result<OpOutcome, AdminError> {
    let rec = record(state, &id)?;
    if rec.layout.is_none() {
        return Err(AdminError::invalid("the server is not installed"));
    }
    outcome_of!(state, &rec, OpKind::Restart, |ctx| keys::restart(&ctx))
}

#[tauri::command]
pub async fn server_restart(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<OpOutcome, CmdError> {
    server_restart_impl(&state, id).await.map_err(Into::into)
}

// ---------------------------------------------------------------- Docker

/// Starts Docker Desktop where there is one. On Linux the engine is the system's: Admin says so.
pub async fn docker_start_impl(_state: &AppState) -> Result<(), AdminError> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let dir = std::env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
            .join("Docker")
            .join("Docker");
        let exe = dir.join("Docker Desktop.exe");
        if !exe.exists() {
            return Err(AdminError::new(
                ErrorCode::DockerMissing,
                Some(exe.display().to_string()),
            ));
        }
        std::process::Command::new(&exe)
            .current_dir(&dir)
            .creation_flags(0x0800_0000)
            .spawn()
            .map(|_| ())
            .map_err(AdminError::io)
    }
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("open")
            .args(["-a", "Docker"])
            .output()
            .map_err(AdminError::io)?;
        if out.status.success() {
            Ok(())
        } else {
            Err(AdminError::new(
                ErrorCode::DockerMissing,
                Some(String::from_utf8_lossy(&out.stderr).trim().to_string())
                    .filter(|d| !d.is_empty()),
            ))
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Err(AdminError::new(
            ErrorCode::NotReady,
            Some(
                "On Linux Docker is a service of the system: start it with systemctl start docker."
                    .into(),
            ),
        ))
    }
}

#[tauri::command]
pub async fn docker_start(state: State<'_, AppState>) -> Result<(), CmdError> {
    docker_start_impl(&state).await.map_err(Into::into)
}

// ---------------------------------------------------------------- the key of Google

/// The state the last check left, the last four letters of the key and whether Admin can change it.
pub async fn google_key_info_impl(
    state: &AppState,
    id: ServerId,
) -> Result<GoogleKeyInfo, AdminError> {
    let rec = record(state, &id)?;
    let last4 = state
        .secrets
        .get(&account(&id, SecretKind::GoogleKey))
        .ok()
        .flatten()
        .map(|k| {
            let chars: Vec<char> = k.trim().chars().collect();
            chars[chars.len().saturating_sub(4)..]
                .iter()
                .collect::<String>()
        })
        .filter(|l| !l.is_empty());
    Ok(GoogleKeyInfo {
        status: rec
            .google
            .as_ref()
            .map_or(GoogleState::Unknown, |g| g.state),
        last4,
        editable: rec.layout.as_ref().is_some_and(|l| l.env_file.is_some()),
    })
}

#[tauri::command]
pub async fn google_key_info(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<GoogleKeyInfo, CmdError> {
    google_key_info_impl(&state, id).await.map_err(Into::into)
}

fn editable(rec: &ServerRecord) -> Result<(), AdminError> {
    if rec.layout.as_ref().is_some_and(|l| l.env_file.is_some()) {
        Ok(())
    } else {
        Err(not_admin_managed())
    }
}

pub async fn google_key_save_impl(
    state: &AppState,
    id: ServerId,
    key: String,
    force: bool,
) -> Result<GoogleKeySave, AdminError> {
    let rec = record(state, &id)?;
    editable(&rec)?;
    keychain(state)?;
    value_of!(state, &rec, OpKind::GoogleKey, |ctx| keys::google_save(
        &ctx, &key, force
    ))
}

#[tauri::command]
pub async fn google_key_save(
    state: State<'_, AppState>,
    id: ServerId,
    key: String,
    force: bool,
) -> Result<GoogleKeySave, CmdError> {
    google_key_save_impl(&state, id, key, force)
        .await
        .map_err(Into::into)
}

pub async fn google_key_remove_impl(state: &AppState, id: ServerId) -> Result<(), AdminError> {
    let rec = record(state, &id)?;
    editable(&rec)?;
    keychain(state)?;
    value_of!(state, &rec, OpKind::GoogleKey, |ctx| keys::google_remove(
        &ctx
    ))
}

#[tauri::command]
pub async fn google_key_remove(state: State<'_, AppState>, id: ServerId) -> Result<(), CmdError> {
    google_key_remove_impl(&state, id).await.map_err(Into::into)
}

// ---------------------------------------------------------------- Caddy and the domain

pub async fn caddy_restart_impl(state: &AppState, id: ServerId) -> Result<OpOutcome, AdminError> {
    let rec = record(state, &id)?;
    let admin_caddy = rec
        .layout
        .as_ref()
        .is_some_and(|l| l.marker && l.caddy_service.is_some());
    if !admin_caddy {
        return Err(not_admin_managed());
    }
    outcome_of!(state, &rec, OpKind::Caddy, |ctx| keys::caddy_restart(&ctx))
}

#[tauri::command]
pub async fn caddy_restart(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<OpOutcome, CmdError> {
    caddy_restart_impl(&state, id).await.map_err(Into::into)
}

pub async fn domain_change_impl(
    state: &AppState,
    id: ServerId,
    domain: String,
    email: Option<String>,
) -> Result<OpOutcome, AdminError> {
    let rec = record(state, &id)?;
    let admin_caddy = rec
        .layout
        .as_ref()
        .is_some_and(|l| l.marker && l.caddy_service.is_some());
    if !admin_caddy || rec.place != Place::Vps {
        return Err(not_admin_managed());
    }
    outcome_of!(state, &rec, OpKind::Domain, |ctx| keys::domain_change(
        &ctx,
        &domain,
        email.as_deref()
    ))
}

#[tauri::command]
pub async fn domain_change(
    state: State<'_, AppState>,
    id: ServerId,
    domain: String,
    email: Option<String>,
) -> Result<OpOutcome, CmdError> {
    domain_change_impl(&state, id, domain, email)
        .await
        .map_err(Into::into)
}
