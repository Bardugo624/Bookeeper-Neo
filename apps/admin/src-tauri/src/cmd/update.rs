//! Update commands: written by admin-core-update.
//! The commands answer `not_ready` until then; the signatures are fixed.

use crate::error::CmdError;
use crate::state::AppState;
use bookeeper_admin_core::error::AdminError;
use bookeeper_admin_core::model::{HistoryEntry, OpOutcome, ReleaseInfo, ServerId};
use tauri::State;

pub async fn release_info_impl(
    _state: &AppState,
    _id: ServerId,
) -> Result<ReleaseInfo, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn release_info(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<ReleaseInfo, CmdError> {
    release_info_impl(&state, id).await.map_err(Into::into)
}

pub async fn update_run_impl(
    _state: &AppState,
    _id: ServerId,
    _version: String,
) -> Result<OpOutcome, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn update_run(
    state: State<'_, AppState>,
    id: ServerId,
    version: String,
) -> Result<OpOutcome, CmdError> {
    update_run_impl(&state, id, version)
        .await
        .map_err(Into::into)
}

pub async fn rollback_retry_impl(
    _state: &AppState,
    _id: ServerId,
) -> Result<OpOutcome, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn rollback_retry(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<OpOutcome, CmdError> {
    rollback_retry_impl(&state, id).await.map_err(Into::into)
}

pub async fn update_history_impl(
    _state: &AppState,
    _id: ServerId,
) -> Result<Vec<HistoryEntry>, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn update_history(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<Vec<HistoryEntry>, CmdError> {
    update_history_impl(&state, id).await.map_err(Into::into)
}
