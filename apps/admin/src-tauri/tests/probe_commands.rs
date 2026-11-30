//! The status, certificate and log commands, without Docker: the VPS is a scripted SSH server.

use bookeeper_admin_core::model::*;
use bookeeper_admin_core::progress::NullSink;
use bookeeper_admin_core::secrets::{account, MemorySecrets, SecretKind, Secrets};
use bookeeper_admin_core::ssh::testing::TestServer;
use bookeeper_admin_core::ssh::{self as core_ssh};
use bookeeper_admin_lib::cmd::{probe, servers, ssh};
use bookeeper_admin_lib::state::AppState;
use std::sync::Arc;

const COMPOSE_LOGS: &str = "docker compose -f /opt/bookeeper/compose.yaml -p bookeeper logs";

fn layout() -> Layout {
    Layout {
        dir: "/opt/bookeeper".into(),
        compose_file: "/opt/bookeeper/compose.yaml".into(),
        project: "bookeeper".into(),
        service: "bookeeper".into(),
        image_ref: "bookeeper-server:2.5.0".into(),
        caddy_service: None,
        env_file: None,
        sudo: false,
        marker: true,
    }
}

fn state(dir: &tempfile::TempDir, secrets: Arc<MemorySecrets>) -> AppState {
    AppState::new(dir.path().to_path_buf(), secrets, Arc::new(NullSink)).unwrap()
}

#[tokio::test]
async fn server_check_of_an_unreachable_vps_reports_vps_down() {
    // A port where nobody listens.
    let port = {
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        l.local_addr().unwrap().port()
    };
    let dir = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemorySecrets::new());
    let s = state(&dir, secrets.clone());
    let id = servers::install_start_impl(
        &s,
        Place::Vps,
        "Libreria",
        Some(Vps {
            host: "127.0.0.1".into(),
            port,
            user: "root".into(),
        }),
    )
    .unwrap();
    let key = core_ssh::generate("test").unwrap();
    secrets
        .set(&account(&id, SecretKind::SshKey), &key.private_openssh)
        .unwrap();
    // The install is over: the record has no half-done step.
    s.store
        .update(&id, |r| {
            r.install = None;
            r.layout = Some(layout());
        })
        .unwrap();

    let snap = probe::server_check_impl(&s, id.clone()).await.unwrap();
    assert_eq!(snap.headline.key, HeadlineKey::VpsDown);
    assert_eq!(snap.tone, Tone::Warn);
    assert_eq!(s.store.get(&id).unwrap().status, Some(snap));
}

#[tokio::test]
async fn tls_info_at_home_has_the_phrase() {
    let dir = tempfile::tempdir().unwrap();
    let s = state(&dir, Arc::new(MemorySecrets::new()));
    let id = servers::install_start_impl(&s, Place::Local, "Casa", None).unwrap();
    let pin = "0102030405060708".repeat(4);
    s.store
        .update(&id, |r| {
            r.address = Some(AddressChoice::Home {
                lan_ip: "192.168.1.20".into(),
                port: 7843,
            });
            r.tls_pin = Some(pin.clone());
        })
        .unwrap();
    let info = probe::tls_info_impl(&s, id).await.unwrap();
    assert_eq!(info.kind, TlsKind::SelfSigned);
    assert_eq!(info.fingerprint.as_deref(), Some(pin.as_str()));
    assert_eq!(info.managed_by, ManagedBy::Server);
    let phrase = info.phrase.unwrap();
    assert_eq!(phrase.split_whitespace().count(), 6, "{phrase}");
    assert_eq!(info.last_renewal_error, None);
}

#[tokio::test]
async fn logs_save_writes_redacted_text() {
    let dir = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemorySecrets::new());
    let s = state(&dir, secrets.clone());
    let server = TestServer::start().await;
    let id = servers::install_start_impl(
        &s,
        Place::Vps,
        "Libreria",
        Some(Vps {
            host: "127.0.0.1".into(),
            port: server.port(),
            user: "root".into(),
        }),
    )
    .unwrap();
    ssh::vps_trust_host_key_impl(&s, id.clone(), server.host_key_fingerprint())
        .await
        .unwrap();
    ssh::vps_connect_impl(
        &s,
        id.clone(),
        VpsAuth::Password {
            password: "secret".into(),
        },
    )
    .await
    .unwrap();
    s.store.update(&id, |r| r.layout = Some(layout())).unwrap();
    server.ok(
        COMPOSE_LOGS,
        "bookeeper-1  | 2026-11-30T10:00:00Z 2026-11-30T10:00:00Z  INFO bookeeper_server: setup code ABCD-EFGH-JKMN\n\
         bookeeper-1  | 2026-11-30T10:00:01Z 2026-11-30T10:00:01Z  WARN bookeeper_server: slow\n",
    );

    let lines = probe::logs_fetch_impl(&s, id.clone()).await.unwrap();
    assert_eq!(lines.len(), 2);

    let path = dir.path().join("log.txt");
    probe::logs_save_impl(&s, id, path.to_string_lossy().into_owned())
        .await
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("‹codice›"), "{text}");
    assert!(!text.contains("ABCD-EFGH-JKMN"));
    assert!(text.contains("WARN bookeeper_server: slow"));
    assert_eq!(text.lines().count(), 2);
}
