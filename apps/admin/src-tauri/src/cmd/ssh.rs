//! SSH access commands: written by admin-core-ssh.
//! The commands answer `not_ready` until then; the signatures are fixed.

use crate::error::CmdError;
use crate::state::AppState;
use bookeeper_admin_core::error::AdminError;
use bookeeper_admin_core::model::{AccessInfo, ConnectResult, OpOutcome, ServerId, VpsAuth};
use tauri::State;

pub async fn ssh_public_key_impl(_state: &AppState, _id: ServerId) -> Result<String, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn ssh_public_key(state: State<'_, AppState>, id: ServerId) -> Result<String, CmdError> {
    ssh_public_key_impl(&state, id).await.map_err(Into::into)
}

pub async fn vps_connect_impl(
    _state: &AppState,
    _id: ServerId,
    _auth: VpsAuth,
) -> Result<ConnectResult, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn vps_connect(
    state: State<'_, AppState>,
    id: ServerId,
    auth: VpsAuth,
) -> Result<ConnectResult, CmdError> {
    vps_connect_impl(&state, id, auth).await.map_err(Into::into)
}

pub async fn vps_trust_host_key_impl(
    _state: &AppState,
    _id: ServerId,
    _fingerprint: String,
) -> Result<(), AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn vps_trust_host_key(
    state: State<'_, AppState>,
    id: ServerId,
    fingerprint: String,
) -> Result<(), CmdError> {
    vps_trust_host_key_impl(&state, id, fingerprint)
        .await
        .map_err(Into::into)
}

pub async fn access_info_impl(_state: &AppState, _id: ServerId) -> Result<AccessInfo, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn access_info(state: State<'_, AppState>, id: ServerId) -> Result<AccessInfo, CmdError> {
    access_info_impl(&state, id).await.map_err(Into::into)
}

pub async fn ssh_rotate_key_impl(
    _state: &AppState,
    _id: ServerId,
) -> Result<OpOutcome, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn ssh_rotate_key(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<OpOutcome, CmdError> {
    ssh_rotate_key_impl(&state, id).await.map_err(Into::into)
}

pub async fn ssh_reinstall_key_impl(
    _state: &AppState,
    _id: ServerId,
    _password: String,
) -> Result<OpOutcome, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn ssh_reinstall_key(
    state: State<'_, AppState>,
    id: ServerId,
    password: String,
) -> Result<OpOutcome, CmdError> {
    ssh_reinstall_key_impl(&state, id, password)
        .await
        .map_err(Into::into)
}

pub async fn ssh_use_key_file_impl(
    _state: &AppState,
    _id: ServerId,
    _path: String,
    _passphrase: Option<String>,
) -> Result<(), AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn ssh_use_key_file(
    state: State<'_, AppState>,
    id: ServerId,
    path: String,
    passphrase: Option<String>,
) -> Result<(), CmdError> {
    ssh_use_key_file_impl(&state, id, path, passphrase)
        .await
        .map_err(Into::into)
}
