//! Install and adopt commands: the checks, Docker, the address, the run, the first invite and
//! taking over a server that is already there (`CONTRATTO.md` §3).
//!
//! The work is in `bookeeper_admin_core::install` and `adopt`; here are the host of the
//! server, the real network, the keychain and the rule of one operation at a time.

use crate::error::CmdError;
use crate::hosts::probe_sudo;
use crate::state::AppState;
use bookeeper_admin_core::adopt;
use bookeeper_admin_core::error::{AdminError, ErrorCode};
use bookeeper_admin_core::host::Host;
use bookeeper_admin_core::install::{self as engine, InstallCtx, Timeouts};
use bookeeper_admin_core::model::{
    now_iso, AddressChoice, AdoptFound, Checks, DomainCheck, InstallProgress, InstallStep,
    JournalKind, OpKind, OpOutcome, Origin, OwnerInvite, Place, ServerId, ServerRecord,
};
use bookeeper_admin_core::net::RealNet;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State;

fn record(state: &AppState, id: &ServerId) -> Result<ServerRecord, AdminError> {
    state
        .store
        .get(id)
        .ok_or_else(|| AdminError::new(ErrorCode::NotFound, None))
}

/// What a context borrows: the host of the server and the network.
struct Parts {
    host: Arc<dyn Host>,
    net: RealNet,
    local_dir: Option<PathBuf>,
    timeouts: Timeouts,
}

impl Parts {
    async fn of(state: &AppState, id: &ServerId) -> Result<Parts, AdminError> {
        let rec = record(state, id)?;
        let host = state.hosts.get(state, id).await?;
        Ok(Parts {
            host,
            net: RealNet::new(),
            local_dir: (rec.place == Place::Local).then(|| state.data_dir.join("servers").join(id)),
            timeouts: Timeouts::real(),
        })
    }

    fn ctx<'a>(&'a self, state: &'a AppState, id: &ServerId) -> InstallCtx<'a> {
        InstallCtx {
            host: self.host.as_ref(),
            net: &self.net,
            sink: state.sink.as_ref(),
            store: &state.store,
            secrets: state.secrets.as_ref(),
            base: &state.base,
            pubkey: state.pubkey,
            id: id.clone(),
            local_dir: self.local_dir.clone(),
            timeouts: self.timeouts,
        }
    }
}

pub async fn install_checks_impl(state: &AppState, id: ServerId) -> Result<Checks, AdminError> {
    let parts = Parts::of(state, &id).await?;
    engine::checks(&parts.ctx(state, &id)).await
}

#[tauri::command]
pub async fn install_checks(state: State<'_, AppState>, id: ServerId) -> Result<Checks, CmdError> {
    install_checks_impl(&state, id).await.map_err(Into::into)
}

/// A long operation: refused when another runs on the server, otherwise the outcome, also when
/// the host cannot be reached.
async fn operation<F>(
    state: &AppState,
    id: &ServerId,
    op: OpKind,
    work: F,
) -> Result<OpOutcome, AdminError>
where
    F: for<'a> FnOnce(
        &'a AppState,
        &'a InstallCtx<'a>,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = OpOutcome> + Send + 'a>,
    >,
{
    record(state, id)?;
    let _ticket = state.ops.begin(id, op)?;
    let parts = match Parts::of(state, id).await {
        Ok(p) => p,
        Err(e) => return Ok(OpOutcome::from_error(&e, None)),
    };
    let ctx = parts.ctx(state, id);
    Ok(work(state, &ctx).await)
}

pub async fn install_docker_impl(state: &AppState, id: ServerId) -> Result<OpOutcome, AdminError> {
    operation(state, &id, OpKind::Docker, |_, ctx| {
        Box::pin(engine::install_docker(ctx))
    })
    .await
}

#[tauri::command]
pub async fn install_docker(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<OpOutcome, CmdError> {
    install_docker_impl(&state, id).await.map_err(Into::into)
}

pub async fn check_domain_impl(
    state: &AppState,
    id: ServerId,
    domain: String,
) -> Result<DomainCheck, AdminError> {
    let parts = Parts::of(state, &id).await?;
    engine::check_domain(&parts.ctx(state, &id), &domain).await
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

/// Saves the choice and the address the apps will use, and marks «Indirizzo» as done.
pub async fn install_set_address_impl(
    state: &AppState,
    id: ServerId,
    address: AddressChoice,
) -> Result<(), AdminError> {
    let rec = record(state, &id)?;
    engine::validate_address(&address, rec.place)?;
    let public_url = engine::public_url_of(&address);
    state.store.update(&id, |r| {
        r.address = Some(address);
        r.public_url = Some(public_url);
        let now = now_iso();
        match r.install.as_mut() {
            Some(p) => {
                if !p.done.contains(&InstallStep::Address) {
                    p.done.push(InstallStep::Address);
                }
                p.step = InstallStep::Install;
                p.updated_at = now;
            }
            None => {
                r.install = Some(InstallProgress {
                    step: InstallStep::Install,
                    done: vec![InstallStep::Address],
                    updated_at: now,
                })
            }
        }
    })?;
    Ok(())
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

pub async fn install_run_impl(state: &AppState, id: ServerId) -> Result<OpOutcome, AdminError> {
    operation(state, &id, OpKind::Install, |_, ctx| {
        Box::pin(engine::run(ctx))
    })
    .await
}

#[tauri::command]
pub async fn install_run(state: State<'_, AppState>, id: ServerId) -> Result<OpOutcome, CmdError> {
    install_run_impl(&state, id).await.map_err(Into::into)
}

pub async fn owner_invite_impl(
    state: &AppState,
    id: ServerId,
    reissue: bool,
) -> Result<OwnerInvite, AdminError> {
    record(state, &id)?;
    if !state.keychain_ok {
        return Err(AdminError::new(ErrorCode::KeychainUnavailable, None));
    }
    let _ticket = state.ops.begin(&id, OpKind::Install)?;
    let parts = Parts::of(state, &id).await?;
    engine::owner_invite(&parts.ctx(state, &id), reissue).await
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

async fn scan(
    state: &AppState,
    id: &ServerId,
) -> Result<Option<(AdoptFound, bookeeper_admin_core::model::Layout)>, AdminError> {
    let rec = record(state, id)?;
    let host = state.hosts.get(state, id).await?;
    let sudo = match rec.place {
        Place::Local => false,
        Place::Vps => probe_sudo(host.as_ref()).await?,
    };
    adopt::scan(host.as_ref(), sudo).await
}

pub async fn adopt_scan_impl(
    state: &AppState,
    id: ServerId,
) -> Result<Option<AdoptFound>, AdminError> {
    Ok(scan(state, &id).await?.map(|(found, _)| found))
}

#[tauri::command]
pub async fn adopt_scan(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<Option<AdoptFound>, CmdError> {
    adopt_scan_impl(&state, id).await.map_err(Into::into)
}

/// Takes the server that was found: its layout and address are the record's, and the install
/// is over.
pub async fn adopt_confirm_impl(state: &AppState, id: ServerId) -> Result<(), AdminError> {
    let _ticket = state.ops.begin(&id, OpKind::Install)?;
    let (found, layout) = scan(state, &id).await?.ok_or_else(|| {
        AdminError::new(
            ErrorCode::NotFound,
            Some("no Bookeeper server found".to_string()),
        )
    })?;
    state.store.update(&id, |r| {
        r.layout = Some(layout);
        r.public_url = found.public_url.clone().or_else(|| r.public_url.take());
        r.origin = Origin::Adopted;
        r.install = None;
        r.operation = None;
    })?;
    state.store.journal(
        &id,
        JournalKind::Adopted,
        vec![("version", found.version.unwrap_or_default())],
    )
}

#[tauri::command]
pub async fn adopt_confirm(state: State<'_, AppState>, id: ServerId) -> Result<(), CmdError> {
    adopt_confirm_impl(&state, id).await.map_err(Into::into)
}
