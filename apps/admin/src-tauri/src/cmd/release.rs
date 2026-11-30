//! `app_update_check` and `app_update_install`: written by admin-core-release.
//! The commands answer `not_ready` until then; the signatures are fixed.

use crate::error::CmdError;
use crate::state::AppState;
use bookeeper_admin_core::error::AdminError;
use bookeeper_admin_core::model::{AppUpdate, Channel};
use tauri::State;

pub async fn app_update_check_impl(
    _state: &AppState,
    _channel: Channel,
) -> Result<Option<AppUpdate>, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn app_update_check(
    state: State<'_, AppState>,
    channel: Channel,
) -> Result<Option<AppUpdate>, CmdError> {
    app_update_check_impl(&state, channel)
        .await
        .map_err(Into::into)
}

pub async fn app_update_install_impl(_state: &AppState) -> Result<(), AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn app_update_install(state: State<'_, AppState>) -> Result<(), CmdError> {
    app_update_install_impl(&state).await.map_err(Into::into)
}
