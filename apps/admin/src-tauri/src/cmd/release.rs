//! `app_update_check` and `app_update_install`: the updates of Bookeeper Admin itself.
//! Like `apps/desktop/src-tauri/src/updates.rs`: the manifest is `<base>/admin/<channel>/latest.json`,
//! the public key is baked in at build time and without it the check answers `null`.

use crate::error::CmdError;
use crate::state::AppState;
use bookeeper_admin_core::error::{AdminError, ErrorCode};
use bookeeper_admin_core::model::{AppUpdate, Channel};
use bookeeper_admin_core::release;
use std::sync::Mutex;
use tauri::{AppHandle, State};
use tauri_plugin_updater::UpdaterExt;

/// The channel of the last check: the install takes the same one.
static LAST_CHANNEL: Mutex<Channel> = Mutex::new(Channel::Stable);

fn channel_name(c: Channel) -> &'static str {
    match c {
        Channel::Stable => "stable",
        Channel::Beta => "beta",
    }
}

/// `<base>/admin/<channel>/latest.json`.
pub fn manifest_url(base: &str, channel: Channel) -> String {
    format!(
        "{}/admin/{}/latest.json",
        base.trim_end_matches('/'),
        channel_name(channel)
    )
}

/// On `stable` only stable releases count; on `beta` any later one does.
pub fn is_update(current: &str, remote: &str, channel: Channel) -> bool {
    if channel == Channel::Stable && release::is_prerelease(remote) {
        return false;
    }
    release::is_newer(remote, current)
}

fn fail(e: tauri_plugin_updater::Error, fallback: ErrorCode) -> AdminError {
    use tauri_plugin_updater::Error as E;
    let code = match &e {
        E::Minisign(_)
        | E::Base64(_)
        | E::SignatureUtf8(_)
        | E::SignedVersionMismatch { .. }
        | E::MissingSignedVersion => ErrorCode::SignatureInvalid,
        _ => fallback,
    };
    AdminError::new(code, Some(e.to_string()))
}

fn updater(
    app: &AppHandle,
    state: &AppState,
    channel: Channel,
) -> Result<tauri_plugin_updater::Updater, AdminError> {
    let url = manifest_url(&state.base, channel)
        .parse::<tauri::Url>()
        .map_err(|e| AdminError::new(ErrorCode::ReleaseUnavailable, Some(e.to_string())))?;
    app.updater_builder()
        .endpoints(vec![url])
        .map_err(|e| fail(e, ErrorCode::ReleaseUnavailable))?
        .version_comparator(move |current, remote| {
            is_update(&current.to_string(), &remote.version.to_string(), channel)
        })
        .build()
        .map_err(|e| fail(e, ErrorCode::ReleaseUnavailable))
}

pub async fn app_update_check_impl(
    app: &AppHandle,
    state: &AppState,
    channel: Channel,
) -> Result<Option<AppUpdate>, AdminError> {
    *LAST_CHANNEL.lock().unwrap_or_else(|p| p.into_inner()) = channel;
    if state.pubkey.is_none() {
        return Ok(None);
    }
    let found = updater(app, state, channel)?
        .check()
        .await
        .map_err(|e| fail(e, ErrorCode::ReleaseUnavailable))?;
    Ok(found.map(|u| AppUpdate {
        version: u.version,
        notes: u.body.unwrap_or_default(),
    }))
}

#[tauri::command]
pub async fn app_update_check(
    app: AppHandle,
    state: State<'_, AppState>,
    channel: Channel,
) -> Result<Option<AppUpdate>, CmdError> {
    app_update_check_impl(&app, &state, channel)
        .await
        .map_err(Into::into)
}

/// Downloads, verifies the signature, installs and restarts.
pub async fn app_update_install_impl(app: &AppHandle, state: &AppState) -> Result<(), AdminError> {
    if state.pubkey.is_none() {
        return Err(AdminError::not_ready());
    }
    let channel = *LAST_CHANNEL.lock().unwrap_or_else(|p| p.into_inner());
    let update = updater(app, state, channel)?
        .check()
        .await
        .map_err(|e| fail(e, ErrorCode::ReleaseUnavailable))?
        .ok_or_else(|| AdminError::new(ErrorCode::ReleaseUnavailable, None))?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| fail(e, ErrorCode::DownloadFailed))?;
    app.restart()
}

#[tauri::command]
pub async fn app_update_install(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), CmdError> {
    app_update_install_impl(&app, &state)
        .await
        .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_url_has_the_admin_folder() {
        assert_eq!(
            manifest_url("https://u.test/v2/", Channel::Beta),
            "https://u.test/v2/admin/beta/latest.json"
        );
    }

    #[test]
    fn stable_ignores_betas() {
        assert!(!is_update("2.5.0", "2.6.0-beta.1", Channel::Stable));
        assert!(is_update("2.5.0", "2.6.0-beta.1", Channel::Beta));
        assert!(is_update("2.6.0-beta.1", "2.6.0", Channel::Stable));
    }

    #[test]
    fn build_metadata_is_not_a_prerelease() {
        assert!(is_update("2.5.0", "2.6.0+build-5", Channel::Stable));
        assert!(is_update("2.5.0", "2.6.0-1+x", Channel::Beta));
        assert!(!is_update("2.5.0", "2.6.0-rc.1", Channel::Stable));
    }
}
