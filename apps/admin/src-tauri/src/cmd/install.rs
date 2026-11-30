//! Install and adopt commands: written by admin-core-install.
//! The commands answer `not_ready` until then; the signatures are fixed.

use crate::error::CmdError;
use crate::state::AppState;
use bookeeper_admin_core::error::AdminError;
use bookeeper_admin_core::model::{
    AddressChoice, AdoptFound, Checks, DomainCheck, OpOutcome, OwnerInvite, ServerId,
};
use tauri::State;

pub async fn install_checks_impl(_state: &AppState, _id: ServerId) -> Result<Checks, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn install_checks(state: State<'_, AppState>, id: ServerId) -> Result<Checks, CmdError> {
    install_checks_impl(&state, id).await.map_err(Into::into)
}

pub async fn install_docker_impl(
    _state: &AppState,
    _id: ServerId,
) -> Result<OpOutcome, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn install_docker(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<OpOutcome, CmdError> {
    install_docker_impl(&state, id).await.map_err(Into::into)
}

pub async fn check_domain_impl(
    _state: &AppState,
    _id: ServerId,
    _domain: String,
) -> Result<DomainCheck, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn check_domain(
    state: State<'_, AppState>,
    id: ServerId,
    domain: String,
) -> Result<DomainCheck, CmdError> {
    check_domain_impl(&state, id, domain)
        .await
        .map_err(Into::into)
}

pub async fn install_set_address_impl(
    _state: &AppState,
    _id: ServerId,
    _address: AddressChoice,
) -> Result<(), AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn install_set_address(
    state: State<'_, AppState>,
    id: ServerId,
    address: AddressChoice,
) -> Result<(), CmdError> {
    install_set_address_impl(&state, id, address)
        .await
        .map_err(Into::into)
}

pub async fn install_run_impl(_state: &AppState, _id: ServerId) -> Result<OpOutcome, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn install_run(state: State<'_, AppState>, id: ServerId) -> Result<OpOutcome, CmdError> {
    install_run_impl(&state, id).await.map_err(Into::into)
}

pub async fn owner_invite_impl(
    _state: &AppState,
    _id: ServerId,
    _reissue: bool,
) -> Result<OwnerInvite, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn owner_invite(
    state: State<'_, AppState>,
    id: ServerId,
    reissue: bool,
) -> Result<OwnerInvite, CmdError> {
    owner_invite_impl(&state, id, reissue)
        .await
        .map_err(Into::into)
}

pub async fn adopt_scan_impl(
    _state: &AppState,
    _id: ServerId,
) -> Result<Option<AdoptFound>, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn adopt_scan(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<Option<AdoptFound>, CmdError> {
    adopt_scan_impl(&state, id).await.map_err(Into::into)
}

pub async fn adopt_confirm_impl(_state: &AppState, _id: ServerId) -> Result<(), AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn adopt_confirm(state: State<'_, AppState>, id: ServerId) -> Result<(), CmdError> {
    adopt_confirm_impl(&state, id).await.map_err(Into::into)
}
