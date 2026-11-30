//! Status, certificate and logs: written by admin-core-probe.
//! The commands answer `not_ready` until then; the signatures are fixed.

use crate::error::CmdError;
use crate::state::AppState;
use bookeeper_admin_core::error::AdminError;
use bookeeper_admin_core::model::{LogLine, ServerId, StatusSnapshot, TlsInfo};
use tauri::State;

pub async fn server_check_impl(
    _state: &AppState,
    _id: ServerId,
) -> Result<StatusSnapshot, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn server_check(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<StatusSnapshot, CmdError> {
    server_check_impl(&state, id).await.map_err(Into::into)
}

pub async fn tls_info_impl(_state: &AppState, _id: ServerId) -> Result<TlsInfo, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn tls_info(state: State<'_, AppState>, id: ServerId) -> Result<TlsInfo, CmdError> {
    tls_info_impl(&state, id).await.map_err(Into::into)
}

pub async fn logs_fetch_impl(_state: &AppState, _id: ServerId) -> Result<Vec<LogLine>, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn logs_fetch(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<Vec<LogLine>, CmdError> {
    logs_fetch_impl(&state, id).await.map_err(Into::into)
}

pub async fn logs_save_impl(
    _state: &AppState,
    _id: ServerId,
    _path: String,
) -> Result<(), AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn logs_save(
    state: State<'_, AppState>,
    id: ServerId,
    path: String,
) -> Result<(), CmdError> {
    logs_save_impl(&state, id, path).await.map_err(Into::into)
}
