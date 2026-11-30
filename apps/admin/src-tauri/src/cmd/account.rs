//! The account on the server's API, people and invites: written by admin-core-api.
//! The commands answer `not_ready` until then; the signatures are fixed.

use crate::error::CmdError;
use crate::state::AppState;
use bookeeper_admin_core::error::AdminError;
use bookeeper_admin_core::model::{
    ApiAccount, CreatedInvite, Invite, InviteRole, LibraryRef, OwnerForm, Person, ServerId,
    SourceStat,
};
use tauri::State;

pub async fn create_owner_impl(
    _state: &AppState,
    _id: ServerId,
    _form: OwnerForm,
) -> Result<ApiAccount, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn create_owner(
    state: State<'_, AppState>,
    id: ServerId,
    form: OwnerForm,
) -> Result<ApiAccount, CmdError> {
    create_owner_impl(&state, id, form)
        .await
        .map_err(Into::into)
}

pub async fn api_libraries_impl(
    _state: &AppState,
    _id: ServerId,
    _email: String,
    _password: String,
) -> Result<Vec<LibraryRef>, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn api_libraries(
    state: State<'_, AppState>,
    id: ServerId,
    email: String,
    password: String,
) -> Result<Vec<LibraryRef>, CmdError> {
    api_libraries_impl(&state, id, email, password)
        .await
        .map_err(Into::into)
}

pub async fn api_login_impl(
    _state: &AppState,
    _id: ServerId,
    _email: String,
    _password: String,
    _library_id: Option<String>,
) -> Result<ApiAccount, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn api_login(
    state: State<'_, AppState>,
    id: ServerId,
    email: String,
    password: String,
    library_id: Option<String>,
) -> Result<ApiAccount, CmdError> {
    api_login_impl(&state, id, email, password, library_id)
        .await
        .map_err(Into::into)
}

pub async fn api_pair_impl(
    _state: &AppState,
    _id: ServerId,
    _code: String,
) -> Result<ApiAccount, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn api_pair(
    state: State<'_, AppState>,
    id: ServerId,
    code: String,
) -> Result<ApiAccount, CmdError> {
    api_pair_impl(&state, id, code).await.map_err(Into::into)
}

pub async fn api_logout_impl(_state: &AppState, _id: ServerId) -> Result<(), AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn api_logout(state: State<'_, AppState>, id: ServerId) -> Result<(), CmdError> {
    api_logout_impl(&state, id).await.map_err(Into::into)
}

pub async fn people_list_impl(_state: &AppState, _id: ServerId) -> Result<Vec<Person>, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn people_list(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<Vec<Person>, CmdError> {
    people_list_impl(&state, id).await.map_err(Into::into)
}

pub async fn invites_list_impl(
    _state: &AppState,
    _id: ServerId,
) -> Result<Vec<Invite>, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn invites_list(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<Vec<Invite>, CmdError> {
    invites_list_impl(&state, id).await.map_err(Into::into)
}

pub async fn invite_create_impl(
    _state: &AppState,
    _id: ServerId,
    _role: InviteRole,
    _expires_in_days: u32,
) -> Result<CreatedInvite, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn invite_create(
    state: State<'_, AppState>,
    id: ServerId,
    role: InviteRole,
    expires_in_days: u32,
) -> Result<CreatedInvite, CmdError> {
    invite_create_impl(&state, id, role, expires_in_days)
        .await
        .map_err(Into::into)
}

pub async fn invite_revoke_impl(
    _state: &AppState,
    _id: ServerId,
    _invite_id: String,
) -> Result<(), AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn invite_revoke(
    state: State<'_, AppState>,
    id: ServerId,
    invite_id: String,
) -> Result<(), CmdError> {
    invite_revoke_impl(&state, id, invite_id)
        .await
        .map_err(Into::into)
}

pub async fn person_set_role_impl(
    _state: &AppState,
    _id: ServerId,
    _user_id: String,
    _role: InviteRole,
) -> Result<(), AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn person_set_role(
    state: State<'_, AppState>,
    id: ServerId,
    user_id: String,
    role: InviteRole,
) -> Result<(), CmdError> {
    person_set_role_impl(&state, id, user_id, role)
        .await
        .map_err(Into::into)
}

pub async fn person_remove_impl(
    _state: &AppState,
    _id: ServerId,
    _user_id: String,
) -> Result<(), AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn person_remove(
    state: State<'_, AppState>,
    id: ServerId,
    user_id: String,
) -> Result<(), CmdError> {
    person_remove_impl(&state, id, user_id)
        .await
        .map_err(Into::into)
}

pub async fn person_make_owner_impl(
    _state: &AppState,
    _id: ServerId,
    _user_id: String,
) -> Result<(), AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn person_make_owner(
    state: State<'_, AppState>,
    id: ServerId,
    user_id: String,
) -> Result<(), CmdError> {
    person_make_owner_impl(&state, id, user_id)
        .await
        .map_err(Into::into)
}

pub async fn source_stats_impl(
    _state: &AppState,
    _id: ServerId,
) -> Result<Option<Vec<SourceStat>>, AdminError> {
    Err(AdminError::not_ready())
}

#[tauri::command]
pub async fn source_stats(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<Option<Vec<SourceStat>>, CmdError> {
    source_stats_impl(&state, id).await.map_err(Into::into)
}
