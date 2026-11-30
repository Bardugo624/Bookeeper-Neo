//! The list of servers, their names and channels, and the first and last steps of an install.

use crate::error::CmdError;
use crate::state::AppState;
use bookeeper_admin_core::error::{AdminError, ErrorCode};
use bookeeper_admin_core::model::{
    new_server_id, now_iso, Channel, InstallProgress, InstallStep, JournalKind, Place, ServerId,
    ServerRecord, ServerSummary, Vps,
};
use bookeeper_admin_core::secrets;
use std::net::IpAddr;
use tauri::State;

const NAME_MAX: usize = 60;

fn not_found() -> AdminError {
    AdminError::new(ErrorCode::NotFound, None)
}

pub fn servers_list_impl(state: &AppState) -> Vec<ServerSummary> {
    state
        .store
        .list()
        .iter()
        .map(ServerRecord::summary)
        .collect()
}

fn valid_name(name: &str) -> Result<String, AdminError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NAME_MAX {
        return Err(AdminError::invalid("name"));
    }
    Ok(name.to_string())
}

pub fn server_rename_impl(state: &AppState, id: &ServerId, name: &str) -> Result<(), AdminError> {
    let name = valid_name(name)?;
    state.store.update(id, |r| r.name = name).map(|_| ())
}

pub fn server_set_channel_impl(
    state: &AppState,
    id: &ServerId,
    channel: Channel,
) -> Result<(), AdminError> {
    state.store.update(id, |r| r.channel = channel).map(|_| ())
}

/// Removes the record, all its secrets and what Admin downloaded for it.
pub fn server_forget_impl(state: &AppState, id: &ServerId) -> Result<(), AdminError> {
    if state.store.get(id).is_none() {
        return Err(not_found());
    }
    if state.ops.current(id).is_some() {
        return Err(AdminError::new(ErrorCode::Busy, None));
    }
    state.store.remove(id)?;
    let forgotten = secrets::forget_all(state.secrets.as_ref(), id);
    let _ = std::fs::remove_dir_all(state.data_dir.join("servers").join(id));
    forgotten
}

/// The private IPv4 addresses of this computer, sorted.
pub fn local_addresses_impl() -> Vec<String> {
    let mut out: Vec<std::net::Ipv4Addr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !i.is_loopback())
        .filter_map(|i| match i.ip() {
            IpAddr::V4(ip) if ip.is_private() => Some(ip),
            _ => None,
        })
        .collect();
    out.sort();
    out.dedup();
    out.iter().map(|ip| ip.to_string()).collect()
}

pub fn install_start_impl(
    state: &AppState,
    place: Place,
    name: &str,
    vps: Option<Vps>,
) -> Result<ServerId, AdminError> {
    let name = valid_name(name)?;
    let vps = match place {
        Place::Local => {
            if state.store.list().iter().any(|r| r.place == Place::Local) {
                return Err(AdminError::invalid("a server at home already exists"));
            }
            None
        }
        Place::Vps => {
            let v = vps.ok_or_else(|| AdminError::invalid("vps"))?;
            if v.host.trim().is_empty() || v.user.trim().is_empty() || v.port == 0 {
                return Err(AdminError::invalid("vps"));
            }
            Some(v)
        }
    };
    let mut record = ServerRecord::new(new_server_id(), &name, place, vps);
    record.install = Some(InstallProgress {
        step: if place == Place::Local {
            InstallStep::Checks
        } else {
            InstallStep::Access
        },
        done: vec![InstallStep::Where],
        updated_at: now_iso(),
    });
    let id = record.id.clone();
    state.store.insert(record)?;
    Ok(id)
}

pub fn install_finish_impl(state: &AppState, id: &ServerId) -> Result<(), AdminError> {
    let record = state.store.update(id, |r| r.install = None)?;
    let version = record
        .status
        .and_then(|s| s.facts.version)
        .unwrap_or_default();
    state
        .store
        .journal(id, JournalKind::Installed, vec![("version", version)])
}

pub fn install_abandon_impl(state: &AppState, id: &ServerId) -> Result<(), AdminError> {
    server_forget_impl(state, id)
}

#[tauri::command]
pub async fn servers_list(state: State<'_, AppState>) -> Result<Vec<ServerSummary>, CmdError> {
    Ok(servers_list_impl(&state))
}

#[tauri::command]
pub async fn server_rename(
    state: State<'_, AppState>,
    id: ServerId,
    name: String,
) -> Result<(), CmdError> {
    server_rename_impl(&state, &id, &name).map_err(Into::into)
}

#[tauri::command]
pub async fn server_set_channel(
    state: State<'_, AppState>,
    id: ServerId,
    channel: Channel,
) -> Result<(), CmdError> {
    server_set_channel_impl(&state, &id, channel).map_err(Into::into)
}

#[tauri::command]
pub async fn server_forget(state: State<'_, AppState>, id: ServerId) -> Result<(), CmdError> {
    server_forget_impl(&state, &id).map_err(Into::into)
}

#[tauri::command]
pub async fn local_addresses() -> Result<Vec<String>, CmdError> {
    Ok(local_addresses_impl())
}

#[tauri::command]
pub async fn install_start(
    state: State<'_, AppState>,
    place: Place,
    name: String,
    vps: Option<Vps>,
) -> Result<ServerId, CmdError> {
    install_start_impl(&state, place, &name, vps).map_err(Into::into)
}

#[tauri::command]
pub async fn install_finish(state: State<'_, AppState>, id: ServerId) -> Result<(), CmdError> {
    install_finish_impl(&state, &id).map_err(Into::into)
}

#[tauri::command]
pub async fn install_abandon(state: State<'_, AppState>, id: ServerId) -> Result<(), CmdError> {
    install_abandon_impl(&state, &id).map_err(Into::into)
}
