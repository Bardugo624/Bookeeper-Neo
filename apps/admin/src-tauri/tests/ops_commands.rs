use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::model::*;
use bookeeper_admin_core::progress::NullSink;
use bookeeper_admin_core::secrets::{account, MemorySecrets, SecretKind, Secrets};
use bookeeper_admin_core::ssh::testing::TestServer;
use bookeeper_admin_lib::cmd::{ops, servers, ssh};
use bookeeper_admin_lib::state::AppState;
use std::sync::Arc;

fn state(dir: &tempfile::TempDir) -> (AppState, Arc<MemorySecrets>) {
    let secrets = Arc::new(MemorySecrets::new());
    let s = AppState::new(
        dir.path().to_path_buf(),
        secrets.clone(),
        Arc::new(NullSink),
    )
    .unwrap();
    (s, secrets)
}

fn layout(marker: bool, caddy: bool, env: bool) -> Layout {
    Layout {
        dir: "/opt/bookeeper".into(),
        compose_file: "/opt/bookeeper/compose.yaml".into(),
        project: "bookeeper".into(),
        service: "server".into(),
        image_ref: "bookeeper-server:current".into(),
        caddy_service: caddy.then(|| "caddy".to_string()),
        env_file: env.then(|| "/opt/bookeeper/.env".to_string()),
        sudo: false,
        marker,
    }
}

fn vps(s: &AppState, port: u16) -> ServerId {
    servers::install_start_impl(
        s,
        Place::Vps,
        "VPS",
        Some(Vps {
            host: "127.0.0.1".into(),
            port,
            user: "root".into(),
        }),
    )
    .unwrap()
}

fn set_layout(s: &AppState, id: &ServerId, l: Layout) {
    s.store.update(id, |r| r.layout = Some(l)).unwrap();
}

#[tokio::test]
async fn google_key_info_reads_last4_and_editable() {
    let dir = tempfile::tempdir().unwrap();
    let (s, secrets) = state(&dir);
    let id = vps(&s, 22);
    set_layout(&s, &id, layout(true, true, true));
    s.store
        .update(&id, |r| {
            r.google = Some(GoogleCache {
                state: GoogleState::Quota,
                checked_at: now_iso(),
            })
        })
        .unwrap();
    secrets
        .set(&account(&id, SecretKind::GoogleKey), "AIzaSyABCDwxyz")
        .unwrap();
    let info = ops::google_key_info_impl(&s, id.clone()).await.unwrap();
    assert_eq!(
        info,
        GoogleKeyInfo {
            status: GoogleState::Quota,
            last4: Some("wxyz".into()),
            editable: true
        }
    );

    // A server taken over whose compose does not read the key: nothing to change, no key.
    let other = vps(&s, 22);
    set_layout(&s, &other, layout(false, false, false));
    let info = ops::google_key_info_impl(&s, other.clone()).await.unwrap();
    assert_eq!(
        info,
        GoogleKeyInfo {
            status: GoogleState::Unknown,
            last4: None,
            editable: false
        }
    );
    let e = ops::google_key_save_impl(&s, other, "k".into(), false)
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::NotAdminManaged);
}

#[tokio::test]
async fn caddy_restart_needs_admin_caddy() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = state(&dir);
    let id = vps(&s, 22);
    // An external web server.
    set_layout(&s, &id, layout(true, false, true));
    let e = ops::caddy_restart_impl(&s, id.clone()).await.unwrap_err();
    assert_eq!(e.code(), ErrorCode::NotAdminManaged);
    // A Caddy that is not Admin's.
    set_layout(&s, &id, layout(false, true, true));
    let e = ops::caddy_restart_impl(&s, id.clone()).await.unwrap_err();
    assert_eq!(e.code(), ErrorCode::NotAdminManaged);
    let e = ops::domain_change_impl(&s, id, "libri.example.org".into(), None)
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::NotAdminManaged);
}

#[tokio::test]
async fn uninstall_of_an_adopted_server_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = state(&dir);
    let id = vps(&s, 22);
    set_layout(&s, &id, layout(false, false, true));
    let e = ops::server_uninstall_impl(&s, id.clone(), true)
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::NotAdminManaged);
    assert!(s.store.get(&id).is_some());
}

#[tokio::test]
async fn restart_records_the_journal() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = state(&dir);
    let server = TestServer::start().await;
    let id = vps(&s, server.port());
    ssh::vps_trust_host_key_impl(&s, id.clone(), server.host_key_fingerprint())
        .await
        .unwrap();
    let connected = ssh::vps_connect_impl(
        &s,
        id.clone(),
        VpsAuth::Password {
            password: "secret".into(),
        },
    )
    .await
    .unwrap();
    assert_eq!(connected, ConnectResult::Ok);
    set_layout(&s, &id, layout(true, true, true));
    server.ok(
        "docker compose -f /opt/bookeeper/compose.yaml -p bookeeper restart server",
        "",
    );
    server.ok("curl -fsS", "{\"version\":\"2.6.0\"}");

    let out = ops::server_restart_impl(&s, id.clone()).await.unwrap();
    assert!(out.ok, "{out:?}");
    let rec = s.store.get(&id).unwrap();
    assert_eq!(rec.journal[0].kind, JournalKind::Restarted);
    assert!(server
        .executed()
        .iter()
        .any(|c| c.ends_with("restart server")));
}
