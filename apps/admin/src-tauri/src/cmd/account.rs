//! The account on the server's API, people and invites.
//!
//! The tokens live in the keychain of the server and never in the record; the record keeps
//! `account` (what the page shows) and `account_meta` (the ids the session needs).

use crate::error::CmdError;
use crate::state::AppState;
use bookeeper_admin_core::api::{self, Api, AuthOut, Endpoint, Session};
use bookeeper_admin_core::error::{AdminError, ErrorCode};
use bookeeper_admin_core::model::{
    AccountMeta, ApiAccount, CreatedInvite, Invite, InviteRole, JournalKind, LibraryRef, OwnerForm,
    Person, ServerId, ServerRecord, SourceStat,
};
use bookeeper_admin_core::secrets::{account, SecretKind};
use serde::Deserialize;
use tauri::State;

fn record(state: &AppState, id: &ServerId) -> Result<ServerRecord, AdminError> {
    state
        .store
        .get(id)
        .ok_or_else(|| AdminError::new(ErrorCode::NotFound, None))
}

fn keychain(state: &AppState) -> Result<(), AdminError> {
    if state.keychain_ok {
        Ok(())
    } else {
        Err(AdminError::new(ErrorCode::KeychainUnavailable, None))
    }
}

/// The API of a server: its public address and the certificate it registered.
fn api_of(rec: &ServerRecord) -> Result<Api, AdminError> {
    let url = rec
        .public_url
        .as_deref()
        .filter(|u| !u.trim().is_empty())
        .ok_or_else(|| AdminError::invalid("the server has no address yet"))?;
    let pin = match rec.tls_pin.as_deref() {
        Some(p) => Some(
            api::parse_pin(p)
                .ok_or_else(|| AdminError::invalid("the registered pin is not valid"))?,
        ),
        None => None,
    };
    Api::new(Endpoint {
        base_url: url.to_string(),
        pin,
    })
}

/// The API of a server with a signed-in account; without one the person has to sign in.
fn signed_in(state: &AppState, id: &ServerId) -> Result<Api, AdminError> {
    let rec = record(state, id)?;
    if rec.account.is_none() || rec.account_meta.is_none() {
        return Err(AdminError::new(ErrorCode::ApiSessionExpired, None));
    }
    api_of(&rec)
}

/// Saves what a sign-in answered: the tokens in the keychain, the account in the record.
fn save_auth(state: &AppState, id: &ServerId, auth: &AuthOut) -> Result<ApiAccount, AdminError> {
    api::save_tokens(state.secrets.as_ref(), id, &auth.session)?;
    let acct = ApiAccount {
        display_name: auth.user.display_name.clone(),
        role: auth.user.role,
        library_name: auth.library.name.clone(),
    };
    let meta = AccountMeta {
        library_id: auth.library.id.clone(),
        user_id: auth.user.id.clone(),
        device_id: auth.session.device_id.clone(),
    };
    let (a, m) = (acct.clone(), meta);
    state.store.update(id, move |r| {
        r.account = Some(a);
        r.account_meta = Some(m);
    })?;
    Ok(acct)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredCode {
    code: String,
}

pub async fn create_owner_impl(
    state: &AppState,
    id: ServerId,
    form: OwnerForm,
) -> Result<ApiAccount, AdminError> {
    keychain(state)?;
    let rec = record(state, &id)?;
    let api = api_of(&rec)?;
    let code_key = account(&id, SecretKind::SetupCode);
    let stored = state
        .secrets
        .get(&code_key)?
        .ok_or_else(|| AdminError::new(ErrorCode::SetupCodeInvalid, None))?;
    let code: StoredCode = serde_json::from_str(&stored)
        .map_err(|_| AdminError::new(ErrorCode::SetupCodeInvalid, None))?;
    let auth = api
        .setup(&form, &code.code, &api::device_name(&state.computer_name))
        .await?;
    let acct = save_auth(state, &id, &auth)?;
    // the code is used up
    state.secrets.delete(&code_key)?;
    Ok(acct)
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
    state: &AppState,
    id: ServerId,
    email: String,
    password: String,
) -> Result<Vec<LibraryRef>, AdminError> {
    let api = api_of(&record(state, &id)?)?;
    api.libraries(email.trim(), &password).await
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
    state: &AppState,
    id: ServerId,
    email: String,
    password: String,
    library_id: Option<String>,
) -> Result<ApiAccount, AdminError> {
    keychain(state)?;
    let api = api_of(&record(state, &id)?)?;
    let auth = api
        .login(
            email.trim(),
            &password,
            library_id.as_deref(),
            &api::device_name(&state.computer_name),
        )
        .await?;
    save_auth(state, &id, &auth)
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
    state: &AppState,
    id: ServerId,
    code: String,
) -> Result<ApiAccount, AdminError> {
    keychain(state)?;
    let api = api_of(&record(state, &id)?)?;
    let auth = api
        .redeem(&code, &api::device_name(&state.computer_name))
        .await?;
    save_auth(state, &id, &auth)
}

#[tauri::command]
pub async fn api_pair(
    state: State<'_, AppState>,
    id: ServerId,
    code: String,
) -> Result<ApiAccount, CmdError> {
    api_pair_impl(&state, id, code).await.map_err(Into::into)
}

pub async fn api_logout_impl(state: &AppState, id: ServerId) -> Result<(), AdminError> {
    let rec = record(state, &id)?;
    // The server is told when it can be reached; the tokens go either way.
    let gone = match api_of(&rec) {
        Ok(api) => {
            Session::new(&api, state.secrets.as_ref(), &id)
                .logout()
                .await
        }
        Err(_) => api::forget_tokens(state.secrets.as_ref(), &id),
    };
    // The record is cleared even when the keychain failed; the error still shows.
    state.store.update(&id, |r| {
        r.account = None;
        r.account_meta = None;
    })?;
    gone
}

#[tauri::command]
pub async fn api_logout(state: State<'_, AppState>, id: ServerId) -> Result<(), CmdError> {
    api_logout_impl(&state, id).await.map_err(Into::into)
}

pub async fn people_list_impl(state: &AppState, id: ServerId) -> Result<Vec<Person>, AdminError> {
    let api = signed_in(state, &id)?;
    Session::new(&api, state.secrets.as_ref(), &id)
        .users()
        .await
}

#[tauri::command]
pub async fn people_list(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<Vec<Person>, CmdError> {
    people_list_impl(&state, id).await.map_err(Into::into)
}

pub async fn invites_list_impl(state: &AppState, id: ServerId) -> Result<Vec<Invite>, AdminError> {
    let api = signed_in(state, &id)?;
    Session::new(&api, state.secrets.as_ref(), &id)
        .invites()
        .await
}

#[tauri::command]
pub async fn invites_list(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<Vec<Invite>, CmdError> {
    invites_list_impl(&state, id).await.map_err(Into::into)
}

pub async fn invite_create_impl(
    state: &AppState,
    id: ServerId,
    role: InviteRole,
    expires_in_days: u32,
) -> Result<CreatedInvite, AdminError> {
    if !(1..=30).contains(&expires_in_days) {
        return Err(AdminError::invalid("an invite lasts 1 to 30 days"));
    }
    let api = signed_in(state, &id)?;
    let made = Session::new(&api, state.secrets.as_ref(), &id)
        .create_invite(role, expires_in_days)
        .await?;
    state
        .store
        .journal(&id, JournalKind::InviteCreated, Vec::new())?;
    Ok(made)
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
    state: &AppState,
    id: ServerId,
    invite_id: String,
) -> Result<(), AdminError> {
    let api = signed_in(state, &id)?;
    Session::new(&api, state.secrets.as_ref(), &id)
        .revoke_invite(&invite_id)
        .await?;
    state
        .store
        .journal(&id, JournalKind::InviteRevoked, Vec::new())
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
    state: &AppState,
    id: ServerId,
    user_id: String,
    role: InviteRole,
) -> Result<(), AdminError> {
    let api = signed_in(state, &id)?;
    Session::new(&api, state.secrets.as_ref(), &id)
        .update_user(&user_id, role)
        .await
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
    state: &AppState,
    id: ServerId,
    user_id: String,
) -> Result<(), AdminError> {
    let api = signed_in(state, &id)?;
    Session::new(&api, state.secrets.as_ref(), &id)
        .remove_user(&user_id)
        .await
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
    state: &AppState,
    id: ServerId,
    user_id: String,
) -> Result<(), AdminError> {
    let api = signed_in(state, &id)?;
    Session::new(&api, state.secrets.as_ref(), &id)
        .transfer_owner(&user_id)
        .await?;
    // the account of this device is no longer the owner's: ask the server who it is now
    if let Ok(me) = Session::new(&api, state.secrets.as_ref(), &id).me().await {
        let role = me.user.role;
        state.store.update(&id, |r| {
            if let Some(a) = r.account.as_mut() {
                a.role = role;
            }
        })?;
    }
    Ok(())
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
    state: &AppState,
    id: ServerId,
) -> Result<Option<Vec<SourceStat>>, AdminError> {
    let rec = record(state, &id)?;
    if rec.account.is_none() || rec.account_meta.is_none() {
        return Ok(None);
    }
    let api = api_of(&rec)?;
    Session::new(&api, state.secrets.as_ref(), &id)
        .lookup_stats()
        .await
        .map(Some)
}

#[tauri::command]
pub async fn source_stats(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<Option<Vec<SourceStat>>, CmdError> {
    source_stats_impl(&state, id).await.map_err(Into::into)
}
