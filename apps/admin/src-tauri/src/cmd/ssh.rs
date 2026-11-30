//! SSH access: the key of this computer for a VPS, how the first connection is made, the
//! fingerprint of the VPS, and the key's rotation (`CONTRATTO.md` §6.3, §9).

use crate::error::CmdError;
use crate::hosts::probe_sudo;
use crate::state::AppState;
use bookeeper_admin_core::error::{AdminError, ErrorCode};
use bookeeper_admin_core::host::Host;
use bookeeper_admin_core::model::{
    now_iso, AccessInfo, ConnectResult, HostKey, InstallStep, JournalKind, KeyAlgo, OpKind,
    OpOutcome, ProgressEvent, ServerId, ServerRecord, SshKeyInfo, SshState, StepId, StepState, Vps,
    VpsAuth,
};
use bookeeper_admin_core::secrets::{account, SecretKind};
use bookeeper_admin_core::ssh::{
    connect, generate, install_public_key, load_private, remove_public_key, KeyPair, SshAuth,
    SshHost, SshTarget, Zeroizing,
};
use std::sync::Arc;
use tauri::State;

fn record_and_target(
    state: &AppState,
    id: &ServerId,
) -> Result<(ServerRecord, SshTarget), AdminError> {
    let record = state
        .store
        .get(id)
        .ok_or_else(|| AdminError::new(ErrorCode::NotFound, None))?;
    let vps: Vps = match (&record.vps, record.place) {
        (Some(v), bookeeper_admin_core::model::Place::Vps) => v.clone(),
        _ => return Err(AdminError::invalid("not a VPS")),
    };
    let target = SshTarget {
        host: vps.host,
        port: vps.port,
        user: vps.user,
    };
    Ok((record, target))
}

fn known(record: &ServerRecord) -> Option<String> {
    record.host_key.as_ref().map(|k| k.fingerprint.clone())
}

/// Secrets only go to the keychain: with none, the command stops.
fn require_keychain(state: &AppState) -> Result<(), AdminError> {
    if state.keychain_ok {
        Ok(())
    } else {
        Err(AdminError::new(ErrorCode::KeychainUnavailable, None))
    }
}

fn key_algo(name: &str) -> KeyAlgo {
    match name {
        "rsa" => KeyAlgo::Rsa,
        "ecdsa" => KeyAlgo::Ecdsa,
        _ => KeyAlgo::Ed25519,
    }
}

fn key_info(key: &KeyPair) -> SshKeyInfo {
    SshKeyInfo {
        fingerprint: key.fingerprint.clone(),
        algo: key_algo(&key.algo),
        public_line: key.public_line.clone(),
    }
}

/// The key of this computer for the server, from the keychain.
fn stored_key(state: &AppState, id: &ServerId) -> Result<Option<KeyPair>, AdminError> {
    match state.secrets.get(&account(id, SecretKind::SshKey))? {
        Some(text) => load_private(&text, None).map(Some),
        None => Ok(None),
    }
}

/// Keeps `key` as the key of the server: the keychain first, then the record.
fn save_key(state: &AppState, id: &ServerId, key: &KeyPair) -> Result<(), AdminError> {
    require_keychain(state)?;
    state
        .secrets
        .set(&account(id, SecretKind::SshKey), &key.private_openssh)?;
    sync_record(state, id, key)
}

fn sync_record(state: &AppState, id: &ServerId, key: &KeyPair) -> Result<(), AdminError> {
    let info = key_info(key);
    if state.store.get(id).and_then(|r| r.ssh_key) == Some(info.clone()) {
        return Ok(());
    }
    state.store.update(id, |r| r.ssh_key = Some(info))?;
    Ok(())
}

/// The key of this computer for the server: the one in the keychain, or a new one.
fn ensure_key(state: &AppState, id: &ServerId) -> Result<KeyPair, AdminError> {
    if let Some(key) = stored_key(state, id)? {
        sync_record(state, id, &key)?;
        return Ok(key);
    }
    require_keychain(state)?;
    let key = generate(&format!("bookeeper-admin@{}", state.computer_name))?;
    save_key(state, id, &key)?;
    Ok(key)
}

fn key_auth(key: &KeyPair) -> SshAuth {
    SshAuth::Key(key.private_openssh.clone())
}

/// The state of `access` in the install path: done, and the next step is the checks.
fn mark_access_done(state: &AppState, id: &ServerId) -> Result<(), AdminError> {
    state.store.update(id, |r| {
        if let Some(p) = r.install.as_mut() {
            if !p.done.contains(&InstallStep::Access) {
                p.done.push(InstallStep::Access);
            }
            if p.step == InstallStep::Access {
                p.step = InstallStep::Checks;
            }
            p.updated_at = now_iso();
        }
    })?;
    Ok(())
}

pub async fn ssh_public_key_impl(state: &AppState, id: ServerId) -> Result<String, AdminError> {
    record_and_target(state, &id)?;
    Ok(ensure_key(state, &id)?.public_line)
}

#[tauri::command]
pub async fn ssh_public_key(state: State<'_, AppState>, id: ServerId) -> Result<String, CmdError> {
    ssh_public_key_impl(&state, id).await.map_err(Into::into)
}

/// Checks the user (root, or `sudo` without a password) and keeps the connection.
async fn adopt_connection(
    state: &AppState,
    id: &ServerId,
    host: SshHost,
) -> Result<(), AdminError> {
    let sudo = probe_sudo(&host).await?;
    host.set_sudo(sudo);
    state.hosts.put(id, Arc::new(host));
    Ok(())
}

/// A host key not seen before is an answer, not an error.
fn host_key_or_err(e: AdminError) -> Result<ConnectResult, AdminError> {
    if e.code() == ErrorCode::SshHostKeyUnknown {
        return Ok(ConnectResult::HostKey {
            fingerprint: e.detail().unwrap_or_default(),
        });
    }
    Err(e)
}

async fn read_key_file(path: &str, passphrase: Option<&str>) -> Result<KeyPair, AdminError> {
    let text = tokio::fs::read_to_string(path)
        .await
        .map_err(|e| AdminError::new(ErrorCode::SshKeyFileInvalid, Some(e.to_string())))?;
    load_private(&text, passphrase)
}

pub async fn vps_connect_impl(
    state: &AppState,
    id: ServerId,
    auth: VpsAuth,
) -> Result<ConnectResult, AdminError> {
    let (record, target) = record_and_target(state, &id)?;
    let known = known(&record);
    let known = known.as_deref();
    let from_file = matches!(auth, VpsAuth::KeyFile { .. });
    let key: KeyPair = match auth {
        VpsAuth::Password { password } => {
            // Gone from memory when this arm ends.
            let password = Zeroizing::new(password);
            let first = match connect(&target, SshAuth::Password(password), known, false).await {
                Ok(h) => h,
                Err(e) => return host_key_or_err(e),
            };
            let key = ensure_key(state, &id)?;
            install_public_key(&first, &key.public_line).await?;
            first.close().await;
            key
        }
        VpsAuth::ThisKey => ensure_key(state, &id)?,
        VpsAuth::KeyFile { path, passphrase } => {
            require_keychain(state)?;
            read_key_file(&path, passphrase.as_deref()).await?
        }
    };
    // The key proves itself: with the password it was just installed, with the others it
    // is the one that was given.
    let host = match connect(&target, key_auth(&key), known, false).await {
        Ok(h) => h,
        Err(e) => return host_key_or_err(e),
    };
    adopt_connection(state, &id, host).await?;
    if from_file {
        // The file's key takes the place of the one made for this server.
        save_key(state, &id, &key)?;
    }
    mark_access_done(state, &id)?;
    Ok(ConnectResult::Ok)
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
    state: &AppState,
    id: ServerId,
    fingerprint: String,
) -> Result<(), AdminError> {
    let (record, _) = record_and_target(state, &id)?;
    let fingerprint = fingerprint.trim().to_string();
    let body = fingerprint.strip_prefix("SHA256:").unwrap_or("");
    if body.is_empty()
        || !body
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/')
    {
        return Err(AdminError::invalid("fingerprint"));
    }
    match &record.host_key {
        Some(k) if k.fingerprint == fingerprint => return Ok(()),
        // A different one is never accepted in silence.
        Some(_) => {
            return Err(AdminError::new(
                ErrorCode::SshHostKeyChanged,
                Some(fingerprint),
            ))
        }
        None => {}
    }
    state.store.update(&id, |r| {
        r.host_key = Some(HostKey {
            fingerprint,
            seen_at: now_iso(),
        })
    })?;
    state.hosts.drop_conn(&id);
    Ok(())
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

pub async fn access_info_impl(state: &AppState, id: ServerId) -> Result<AccessInfo, AdminError> {
    let record = state
        .store
        .get(&id)
        .ok_or_else(|| AdminError::new(ErrorCode::NotFound, None))?;
    let refused = record
        .status
        .as_ref()
        .is_some_and(|s| s.facts.ssh == Some(SshState::Refused));
    Ok(AccessInfo {
        vps: record.vps,
        key_fingerprint: record.ssh_key.as_ref().map(|k| k.fingerprint.clone()),
        key_algo: record.ssh_key.as_ref().map(|k| k.algo),
        host_key: record.host_key,
        refused,
        account: record.account,
    })
}

#[tauri::command]
pub async fn access_info(state: State<'_, AppState>, id: ServerId) -> Result<AccessInfo, CmdError> {
    access_info_impl(&state, id).await.map_err(Into::into)
}

fn emit(state: &AppState, id: &ServerId, step: StepId, st: StepState) {
    state.sink.progress(ProgressEvent {
        server_id: id.clone(),
        op: OpKind::RotateKey,
        step,
        state: st,
        fraction: None,
        bytes: None,
    });
}

/// A step that stopped: the event, and the outcome to give back.
fn stop(
    state: &AppState,
    id: &ServerId,
    step: StepId,
    e: &AdminError,
    rolled_back: bool,
) -> OpOutcome {
    emit(state, id, step, StepState::Failed);
    OpOutcome::failed(e.code(), Some(step), rolled_back, e.detail())
}

/// Takes the new line out again (best effort). Whether it worked.
async fn undo_add(host: &dyn Host, line: &str) -> bool {
    remove_public_key(host, line).await.is_ok()
}

pub async fn ssh_rotate_key_impl(state: &AppState, id: ServerId) -> Result<OpOutcome, AdminError> {
    let (record, target) = record_and_target(state, &id)?;
    let _ticket = state.ops.begin(&id, OpKind::RotateKey)?;
    let known = known(&record);

    emit(state, &id, StepId::Generate, StepState::Running);
    let new = match require_keychain(state)
        .and_then(|_| generate(&format!("bookeeper-admin@{}", state.computer_name)))
    {
        Ok(k) => k,
        Err(e) => return Ok(stop(state, &id, StepId::Generate, &e, false)),
    };
    let old_line = match stored_key(state, &id) {
        Ok(Some(k)) => Some(k.public_line),
        Ok(None) => record.ssh_key.as_ref().map(|k| k.public_line.clone()),
        Err(e) => return Ok(stop(state, &id, StepId::Generate, &e, false)),
    };
    emit(state, &id, StepId::Generate, StepState::Done);

    emit(state, &id, StepId::AddKey, StepState::Running);
    let old_host = match state.hosts.get(state, &id).await {
        Ok(h) => h,
        Err(e) => return Ok(stop(state, &id, StepId::AddKey, &e, false)),
    };
    if let Err(e) = install_public_key(old_host.as_ref(), &new.public_line).await {
        let undone = undo_add(old_host.as_ref(), &new.public_line).await;
        return Ok(stop(state, &id, StepId::AddKey, &e, undone));
    }
    emit(state, &id, StepId::AddKey, StepState::Done);

    // A new connection with the new key: the old one proves nothing about it.
    emit(state, &id, StepId::TestKey, StepState::Running);
    let new_host = match connect(&target, key_auth(&new), known.as_deref(), false).await {
        Ok(h) => h,
        Err(e) => {
            let undone = undo_add(old_host.as_ref(), &new.public_line).await;
            return Ok(stop(state, &id, StepId::TestKey, &e, undone));
        }
    };
    let sudo = match &record.layout {
        Some(l) => Ok(l.sudo),
        None => probe_sudo(&new_host).await,
    };
    match sudo {
        Ok(s) => new_host.set_sudo(s),
        Err(e) => {
            let undone = undo_add(old_host.as_ref(), &new.public_line).await;
            return Ok(stop(state, &id, StepId::TestKey, &e, undone));
        }
    }
    emit(state, &id, StepId::TestKey, StepState::Done);

    emit(state, &id, StepId::RemoveKey, StepState::Running);
    // The new key is kept before the old one goes: nothing is left without a way in.
    if let Err(e) = save_key(state, &id, &new) {
        let undone = undo_add(&new_host, &new.public_line).await;
        return Ok(stop(state, &id, StepId::RemoveKey, &e, undone));
    }
    let new_host = Arc::new(new_host);
    state.hosts.put(&id, new_host.clone());
    let mut remove_failed = None;
    if let Some(old) = old_line.filter(|l| l != &new.public_line) {
        if let Err(e) = remove_public_key(new_host.as_ref(), &old).await {
            remove_failed = Some(e);
        }
    }
    // The new key is saved either way: the journal says so, and when the old line is
    // still on the server, `oldKeyLeft` tells.
    let mut params = vec![("fingerprint", new.fingerprint.clone())];
    if remove_failed.is_some() {
        params.push(("oldKeyLeft", "1".to_string()));
    }
    state
        .store
        .journal(&id, JournalKind::SshKeyRotated, params)?;
    if let Some(e) = remove_failed {
        return Ok(stop(state, &id, StepId::RemoveKey, &e, false));
    }
    emit(state, &id, StepId::RemoveKey, StepState::Done);
    Ok(OpOutcome::done())
}

#[tauri::command]
pub async fn ssh_rotate_key(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<OpOutcome, CmdError> {
    ssh_rotate_key_impl(&state, id).await.map_err(Into::into)
}

async fn reinstall(
    state: &AppState,
    id: &ServerId,
    target: &SshTarget,
    known: Option<&str>,
    password: String,
) -> Result<(), AdminError> {
    let password = Zeroizing::new(password);
    let first = connect(target, SshAuth::Password(password), known, false).await?;
    let key = ensure_key(state, id)?;
    install_public_key(&first, &key.public_line).await?;
    first.close().await;
    let host = connect(target, key_auth(&key), known, false).await?;
    adopt_connection(state, id, host).await
}

pub async fn ssh_reinstall_key_impl(
    state: &AppState,
    id: ServerId,
    password: String,
) -> Result<OpOutcome, AdminError> {
    let (record, target) = record_and_target(state, &id)?;
    let _ticket = state.ops.begin(&id, OpKind::RotateKey)?;
    let known = known(&record);
    Ok(
        match reinstall(state, &id, &target, known.as_deref(), password).await {
            Ok(()) => OpOutcome::done(),
            Err(e) => OpOutcome::from_error(&e, None),
        },
    )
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
    state: &AppState,
    id: ServerId,
    path: String,
    passphrase: Option<String>,
) -> Result<(), AdminError> {
    let (record, target) = record_and_target(state, &id)?;
    require_keychain(state)?;
    let _ticket = state.ops.begin(&id, OpKind::RotateKey)?;
    let passphrase = passphrase.map(Zeroizing::new);
    let key = read_key_file(&path, passphrase.as_ref().map(|p| p.as_str())).await?;
    // A key the VPS does not take would lock Admin out: it is tried first.
    let host = connect(&target, key_auth(&key), known(&record).as_deref(), false).await?;
    adopt_connection(state, &id, host).await?;
    save_key(state, &id, &key)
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
