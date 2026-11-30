//! Uninstall, restart, source keys, Caddy and domain: written by admin-core-ops.
//! The commands answer `not_ready` until then; the signatures are fixed.

use crate::error::CmdError;
use crate::state::AppState;
use bookeeper_admin_core::error::AdminError;
use bookeeper_admin_core::model::{GoogleKeyInfo, GoogleKeySave, OpOutcome, ServerId};
use tauri::State;

pub async fn server_uninstall_impl(
    _state: &AppState,
    _id: ServerId,
    _delete_data: bool,
) -> Result<OpOutcome, AdminError> {
    Err(AdminError::not_ready())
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

pub async fn server_restart_impl(
    _state: &AppState,
    _id: ServerId,
) -> Result<OpOutcome, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn server_restart(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<OpOutcome, CmdError> {
    server_restart_impl(&state, id).await.map_err(Into::into)
}

pub async fn docker_start_impl(_state: &AppState) -> Result<(), AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn docker_start(state: State<'_, AppState>) -> Result<(), CmdError> {
    docker_start_impl(&state).await.map_err(Into::into)
}

pub async fn google_key_info_impl(
    _state: &AppState,
    _id: ServerId,
) -> Result<GoogleKeyInfo, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn google_key_info(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<GoogleKeyInfo, CmdError> {
    google_key_info_impl(&state, id).await.map_err(Into::into)
}

pub async fn google_key_save_impl(
    _state: &AppState,
    _id: ServerId,
    _key: String,
    _force: bool,
) -> Result<GoogleKeySave, AdminError> {
    Err(AdminError::not_ready())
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

pub async fn google_key_remove_impl(_state: &AppState, _id: ServerId) -> Result<(), AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn google_key_remove(state: State<'_, AppState>, id: ServerId) -> Result<(), CmdError> {
    google_key_remove_impl(&state, id).await.map_err(Into::into)
}

pub async fn caddy_restart_impl(_state: &AppState, _id: ServerId) -> Result<OpOutcome, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn caddy_restart(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<OpOutcome, CmdError> {
    caddy_restart_impl(&state, id).await.map_err(Into::into)
}

pub async fn domain_change_impl(
    _state: &AppState,
    _id: ServerId,
    _domain: String,
    _email: Option<String>,
) -> Result<OpOutcome, AdminError> {
    Err(AdminError::not_ready())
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
