//! Bookeeper Admin: the Tauri shell around `bookeeper-admin-core`.

pub mod cmd;
pub mod error;
pub mod events;
pub mod hosts;
pub mod state;

use state::AppState;
use std::sync::Arc;
use tauri::Manager;

/// The updater key is baked in at build time: without one the plugin is not loaded.
fn updater_pubkey() -> Option<&'static str> {
    option_env!("BOOKEEPER_UPDATER_PUBKEY").filter(|k| !k.trim().is_empty())
}

fn focus_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn run() {
    let mut context = tauri::generate_context!();
    let mut builder = tauri::Builder::default()
        // First: a second launch must not get past this.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            focus_main(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init());
    if let Some(key) = updater_pubkey() {
        context
            .config_mut()
            .plugins
            .0
            .insert("updater".into(), serde_json::json!({ "pubkey": key }));
        builder = builder
            .plugin(tauri_plugin_updater::Builder::new().build())
            .plugin(tauri_plugin_process::init());
    }
    let result = builder
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let sink = Arc::new(events::TauriSink::new(app.handle().clone()));
            app.manage(AppState::open(dir, sink)?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            cmd::app::app_info,
            cmd::release::app_update_check,
            cmd::release::app_update_install,
            cmd::servers::servers_list,
            cmd::servers::server_rename,
            cmd::servers::server_set_channel,
            cmd::servers::server_forget,
            cmd::servers::local_addresses,
            cmd::servers::install_start,
            cmd::servers::install_finish,
            cmd::servers::install_abandon,
            cmd::probe::server_check,
            cmd::probe::tls_info,
            cmd::probe::logs_fetch,
            cmd::probe::logs_save,
            cmd::ops::server_uninstall,
            cmd::ops::server_restart,
            cmd::ops::docker_start,
            cmd::ops::google_key_info,
            cmd::ops::google_key_save,
            cmd::ops::google_key_remove,
            cmd::ops::caddy_restart,
            cmd::ops::domain_change,
            cmd::ssh::ssh_public_key,
            cmd::ssh::vps_connect,
            cmd::ssh::vps_trust_host_key,
            cmd::ssh::access_info,
            cmd::ssh::ssh_rotate_key,
            cmd::ssh::ssh_reinstall_key,
            cmd::ssh::ssh_use_key_file,
            cmd::install::install_checks,
            cmd::install::install_docker,
            cmd::install::check_domain,
            cmd::install::install_set_address,
            cmd::install::install_run,
            cmd::install::owner_invite,
            cmd::install::adopt_scan,
            cmd::install::adopt_confirm,
            cmd::update::release_info,
            cmd::update::update_run,
            cmd::update::rollback_retry,
            cmd::update::update_history,
            cmd::account::create_owner,
            cmd::account::api_libraries,
            cmd::account::api_login,
            cmd::account::api_pair,
            cmd::account::api_logout,
            cmd::account::people_list,
            cmd::account::invites_list,
            cmd::account::invite_create,
            cmd::account::invite_revoke,
            cmd::account::person_set_role,
            cmd::account::person_remove,
            cmd::account::person_make_owner,
            cmd::account::source_stats,
        ])
        .run(context);
    if let Err(e) = result {
        eprintln!("bookeeper-admin: {e}");
        std::process::exit(1);
    }
}
