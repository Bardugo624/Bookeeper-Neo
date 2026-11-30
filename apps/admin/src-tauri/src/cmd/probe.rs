//! Status, certificate and logs commands (`CONTRATTO.md` §3).
//!
//! The work is in `bookeeper_admin_core::probe` and `logs`; here are the host of the server,
//! the real network and the event that tells the page.

use crate::error::CmdError;
use crate::events;
use crate::state::AppState;
use bookeeper_admin_core::error::{AdminError, ErrorCode};
use bookeeper_admin_core::host::Host;
use bookeeper_admin_core::install::Timeouts;
use bookeeper_admin_core::logs;
use bookeeper_admin_core::model::{
    LogLine, Place, ServerId, ServerRecord, StatusEvent, StatusSnapshot, TlsInfo,
};
use bookeeper_admin_core::net::RealNet;
use bookeeper_admin_core::probe::{self, ProbeCache, ProbeCtx};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

fn record(state: &AppState, id: &ServerId) -> Result<ServerRecord, AdminError> {
    state
        .store
        .get(id)
        .ok_or_else(|| AdminError::new(ErrorCode::NotFound, None))
}

/// What the probe remembers between two checks (the release it saw, for an hour).
fn cache() -> &'static ProbeCache {
    static CACHE: OnceLock<ProbeCache> = OnceLock::new();
    CACHE.get_or_init(ProbeCache::new)
}

type OnStatus<'a> = Option<&'a (dyn Fn(&StatusEvent) + Send + Sync)>;

async fn check(
    state: &AppState,
    id: ServerId,
    on_status: OnStatus<'_>,
) -> Result<StatusSnapshot, AdminError> {
    let rec = record(state, &id)?;
    // A connection that fails is not an error of the check: it is the state.
    let (host, connect_error) = match state.hosts.get(state, &id).await {
        Ok(h) => (Some(h), None),
        Err(e) => (None, Some(e.code())),
    };
    let net = RealNet::new();
    let ctx = ProbeCtx {
        host: host.as_deref(),
        connect_error,
        net: &net,
        sink: state.sink.as_ref(),
        store: &state.store,
        secrets: state.secrets.as_ref(),
        base: &state.base,
        pubkey: state.pubkey,
        id: id.clone(),
        local_dir: (rec.place == Place::Local).then(|| state.data_dir.join("servers").join(&id)),
        timeouts: Timeouts::real(),
        running_op: state.ops.current(&id),
        cache: cache(),
        on_status,
    };
    Ok(probe::probe(&ctx).await)
}

pub async fn server_check_impl(
    state: &AppState,
    id: ServerId,
) -> Result<StatusSnapshot, AdminError> {
    check(state, id, None).await
}

#[tauri::command]
pub async fn server_check(
    app: AppHandle,
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<StatusSnapshot, CmdError> {
    let emit = move |e: &StatusEvent| {
        let _ = app.emit(events::STATUS, e);
    };
    check(&state, id, Some(&emit)).await.map_err(Into::into)
}

pub async fn tls_info_impl(state: &AppState, id: ServerId) -> Result<TlsInfo, AdminError> {
    let rec = record(state, &id)?;
    // Only a VPS with Caddy has a log to read; the host is optional.
    let host: Option<Arc<dyn Host>> = if rec.place == Place::Vps
        && rec
            .layout
            .as_ref()
            .is_some_and(|l| l.caddy_service.is_some())
    {
        state.hosts.get(state, &id).await.ok()
    } else {
        None
    };
    let net = RealNet::new();
    Ok(probe::tls_info(&net, &rec, host.as_deref()).await)
}

#[tauri::command]
pub async fn tls_info(state: State<'_, AppState>, id: ServerId) -> Result<TlsInfo, CmdError> {
    tls_info_impl(&state, id).await.map_err(Into::into)
}

async fn fetch_lines(state: &AppState, id: &ServerId) -> Result<Vec<LogLine>, AdminError> {
    let rec = record(state, id)?;
    let layout = rec
        .layout
        .ok_or_else(|| AdminError::invalid("the server is not installed yet"))?;
    let host = state.hosts.get(state, id).await?;
    logs::fetch(host.as_ref(), &layout).await
}

pub async fn logs_fetch_impl(state: &AppState, id: ServerId) -> Result<Vec<LogLine>, AdminError> {
    fetch_lines(state, &id).await
}

#[tauri::command]
pub async fn logs_fetch(
    state: State<'_, AppState>,
    id: ServerId,
) -> Result<Vec<LogLine>, CmdError> {
    logs_fetch_impl(&state, id).await.map_err(Into::into)
}

/// Writes the log, cleaned of secrets, in the file the person chose.
pub async fn logs_save_impl(
    state: &AppState,
    id: ServerId,
    path: String,
) -> Result<(), AdminError> {
    if path.trim().is_empty() {
        return Err(AdminError::invalid("path"));
    }
    let lines = fetch_lines(state, &id).await?;
    write_text(&path, logs::to_text(&lines)).await
}

async fn write_text(path: &str, text: String) -> Result<(), AdminError> {
    tokio::time::timeout(Duration::from_secs(30), tokio::fs::write(path, text))
        .await
        .map_err(|_| AdminError::io("timeout"))?
        .map_err(AdminError::io)
}

#[tauri::command]
pub async fn logs_save(
    state: State<'_, AppState>,
    id: ServerId,
    path: String,
) -> Result<(), CmdError> {
    logs_save_impl(&state, id, path).await.map_err(Into::into)
}
