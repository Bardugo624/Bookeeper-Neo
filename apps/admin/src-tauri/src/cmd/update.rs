//! Update commands: what is new, the update with the copy of the database and the way back
//! (`CONTRATTO.md` §3, §6.6).
//!
//! The work is in `bookeeper_admin_core::update`; here are the host of the server, the real
//! network and the rule of one operation at a time.

use crate::error::CmdError;
use crate::state::AppState;
use bookeeper_admin_core::api;
use bookeeper_admin_core::docker::health_via;
use bookeeper_admin_core::error::{AdminError, ErrorCode};
use bookeeper_admin_core::host::Host;
use bookeeper_admin_core::install::Timeouts;
use bookeeper_admin_core::model::{
    AddressChoice, HistoryEntry, LatestRelease, OpKind, OpOutcome, Place, ReleaseInfo, ServerId,
    ServerRecord,
};
use bookeeper_admin_core::net::{Net, RealNet};
use bookeeper_admin_core::release;
use bookeeper_admin_core::update::{self, UpdateCtx};
use std::sync::Arc;
use tauri::State;

fn record(state: &AppState, id: &ServerId) -> Result<ServerRecord, AdminError> {
    state
        .store
        .get(id)
        .ok_or_else(|| AdminError::new(ErrorCode::NotFound, None))
}

/// The version that runs, from the address of the server (or from the VPS itself).
async fn running_version(host: &dyn Host, net: &dyn Net, rec: &ServerRecord) -> Option<String> {
    let layout = rec.layout.as_ref()?;
    let through = match rec.address {
        Some(AddressChoice::External { .. }) => None,
        _ => rec.public_url.as_deref(),
    };
    let pin = rec.tls_pin.as_deref().and_then(api::parse_pin);
    health_via(host, net, layout, through, pin).await.ok()
}

/// The version that runs and, when the channel has a newer one, that one.
pub async fn release_info_impl(state: &AppState, id: ServerId) -> Result<ReleaseInfo, AdminError> {
    let host = state.hosts.get(state, &id).await.ok();
    release_info_with(state, id, host.as_deref(), &RealNet::new()).await
}

/// `release_info_impl` on the host and the network it is given (the tests give their own).
pub async fn release_info_with(
    state: &AppState,
    id: ServerId,
    host: Option<&dyn Host>,
    net: &dyn Net,
) -> Result<ReleaseInfo, AdminError> {
    let rec = record(state, &id)?;
    let current = match host {
        Some(host) => running_version(host, net, &rec).await,
        None => None,
    }
    .or_else(|| rec.status.as_ref().and_then(|s| s.facts.version.clone()));
    let latest = match release::fetch_latest(net, &state.base, rec.channel, state.pubkey).await {
        Ok(m) => Some(m),
        Err(e) => {
            tracing::warn!(code = ?e.code(), "the channel did not answer");
            None
        }
    }
    .filter(|m| match &current {
        Some(c) => release::is_newer(&m.version, c),
        None => false,
    })
    .map(|m| LatestRelease {
        version: m.version,
        pub_date: m.pub_date,
        notes: m.notes,
    });
    Ok(ReleaseInfo {
        current,
        latest,
        channel: rec.channel,
    })
}

#[tauri::command]
pub async fn release_info(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<ReleaseInfo, CmdError> {
    release_info_impl(&state, id).await.map_err(Into::into)
}

/// What a context borrows: the host of the server and the real network.
struct Parts {
    host: Arc<dyn Host>,
    net: RealNet,
    local_dir: Option<std::path::PathBuf>,
}

impl Parts {
    async fn of(state: &AppState, id: &ServerId) -> Result<Parts, AdminError> {
        let rec = record(state, id)?;
        let host = state.hosts.get(state, id).await?;
        Ok(Parts {
            host,
            net: RealNet::new(),
            local_dir: (rec.place == Place::Local).then(|| state.data_dir.join("servers").join(id)),
        })
    }

    fn ctx<'a>(&'a self, state: &'a AppState, id: &ServerId) -> UpdateCtx<'a> {
        UpdateCtx {
            host: self.host.as_ref(),
            net: &self.net,
            sink: state.sink.as_ref(),
            store: &state.store,
            secrets: state.secrets.as_ref(),
            base: &state.base,
            pubkey: state.pubkey,
            id: id.clone(),
            local_dir: self.local_dir.clone(),
            timeouts: Timeouts::real(),
        }
    }
}

/// Refused when another operation runs on the server, otherwise the outcome, also when the
/// host cannot be reached.
async fn operation(
    state: &AppState,
    id: &ServerId,
    op: OpKind,
    version: Option<&str>,
) -> Result<OpOutcome, AdminError> {
    record(state, id)?;
    let _ticket = state.ops.begin(id, op)?;
    let parts = match Parts::of(state, id).await {
        Ok(p) => p,
        Err(e) => return Ok(OpOutcome::from_error(&e, None)),
    };
    let ctx = parts.ctx(state, id);
    Ok(match version {
        Some(v) => update::run(&ctx, v).await,
        None => update::retry_rollback(&ctx).await,
    })
}

pub async fn update_run_impl(
    state: &AppState,
    id: ServerId,
    version: String,
) -> Result<OpOutcome, AdminError> {
    operation(state, &id, OpKind::Update, Some(&version)).await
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

pub async fn rollback_retry_impl(state: &AppState, id: ServerId) -> Result<OpOutcome, AdminError> {
    operation(state, &id, OpKind::Rollback, None).await
}

#[tauri::command]
pub async fn rollback_retry(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<OpOutcome, CmdError> {
    rollback_retry_impl(&state, id).await.map_err(Into::into)
}

/// The history of updates, the most recent first.
pub async fn update_history_impl(
    state: &AppState,
    id: ServerId,
) -> Result<Vec<HistoryEntry>, AdminError> {
    Ok(record(state, &id)?.history)
}

#[tauri::command]
pub async fn update_history(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<Vec<HistoryEntry>, CmdError> {
    update_history_impl(&state, id).await.map_err(Into::into)
}
