//! `app_info`.

use crate::error::CmdError;
use crate::state::AppState;
use bookeeper_admin_core::model::{AppInfo, KeychainState, Platform};
use tauri::State;

pub fn platform() -> Platform {
    if cfg!(windows) {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::Macos
    } else {
        Platform::Linux
    }
}

pub fn app_info_impl(state: &AppState) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        platform: platform(),
        computer_name: state.computer_name.clone(),
        keychain: if state.keychain_ok {
            KeychainState::Ok
        } else {
            KeychainState::Unavailable
        },
    }
}

#[tauri::command]
pub async fn app_info(state: State<'_, AppState>) -> Result<AppInfo, CmdError> {
    Ok(app_info_impl(&state))
}
