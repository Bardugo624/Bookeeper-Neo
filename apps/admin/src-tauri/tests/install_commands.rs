//! The install commands that need no Docker: the address, the busy rule and taking over a server.

use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::model::*;
use bookeeper_admin_core::progress::NullSink;
use bookeeper_admin_core::secrets::MemorySecrets;
use bookeeper_admin_core::ssh::testing::TestServer;
use bookeeper_admin_lib::cmd::{install, servers, ssh};
use bookeeper_admin_lib::state::AppState;
use serde_json::json;
use std::sync::Arc;

fn state(dir: &tempfile::TempDir) -> AppState {
    AppState::new(
        dir.path().to_path_buf(),
        Arc::new(MemorySecrets::new()),
        Arc::new(NullSink),
    )
    .unwrap()
}

fn home(s: &AppState) -> ServerId {
    servers::install_start_impl(s, Place::Local, "Casa", None).unwrap()
}

#[tokio::test]
async fn set_address_saves_the_public_url() {
    let dir = tempfile::tempdir().unwrap();
    let s = state(&dir);
    let id = home(&s);
    let address = AddressChoice::Home {
        lan_ip: "192.168.1.20".into(),
        port: 7843,
    };
    install::install_set_address_impl(&s, id.clone(), address.clone())
        .await
        .unwrap();
    let rec = s.store.get(&id).unwrap();
    assert_eq!(rec.address, Some(address));
    assert_eq!(rec.public_url.as_deref(), Some("https://192.168.1.20:7843"));
    let progress = rec.install.unwrap();
    assert!(progress.done.contains(&InstallStep::Address));
    assert_eq!(progress.step, InstallStep::Install);
    // The step that came before stays done.
    assert!(progress.done.contains(&InstallStep::Where));

    // A VPS: the domain, or the address of the web server that is already there.
    let vps = servers::install_start_impl(
        &s,
        Place::Vps,
        "VPS",
        Some(Vps {
            host: "203.0.113.24".into(),
            port: 22,
            user: "root".into(),
        }),
    )
    .unwrap();
    install::install_set_address_impl(
        &s,
        vps.clone(),
        AddressChoice::Caddy {
            domain: "libri.famigliarossi.it".into(),
            email: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        s.store.get(&vps).unwrap().public_url.as_deref(),
        Some("https://libri.famigliarossi.it")
    );
    install::install_set_address_impl(
        &s,
        vps.clone(),
        AddressChoice::External {
            public_url: "https://mobile.famigliarossi.it/".into(),
        },
    )
    .await
    .unwrap();
    assert_eq!(
        s.store.get(&vps).unwrap().public_url.as_deref(),
        Some("https://mobile.famigliarossi.it")
    );
}

#[tokio::test]
async fn set_address_refuses_what_does_not_fit_the_place() {
    let dir = tempfile::tempdir().unwrap();
    let s = state(&dir);
    let id = home(&s);
    for bad in [
        AddressChoice::Caddy {
            domain: "libri.example.org".into(),
            email: None,
        },
        AddressChoice::Home {
            lan_ip: "not an ip".into(),
            port: 7842,
        },
    ] {
        let e = install::install_set_address_impl(&s, id.clone(), bad)
            .await
            .unwrap_err();
        assert_eq!(e.code(), ErrorCode::InvalidInput);
    }
    assert!(s.store.get(&id).unwrap().address.is_none());
    let missing = install::install_set_address_impl(
        &s,
        "nope".to_string(),
        AddressChoice::Home {
            lan_ip: "192.168.1.20".into(),
            port: 7842,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(missing.code(), ErrorCode::NotFound);
}

#[tokio::test]
async fn install_run_is_busy_while_running() {
    let dir = tempfile::tempdir().unwrap();
    let s = state(&dir);
    let id = home(&s);
    let _running = s.ops.begin(&id, OpKind::Install).unwrap();
    let e = install::install_run_impl(&s, id.clone()).await.unwrap_err();
    assert_eq!(e.code(), ErrorCode::Busy);
    let e = install::install_docker_impl(&s, id.clone())
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::Busy);
    let e = install::adopt_confirm_impl(&s, id).await.unwrap_err();
    assert_eq!(e.code(), ErrorCode::Busy);
}

#[tokio::test]
async fn the_owner_invite_needs_the_keychain() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = state(&dir);
    s.keychain_ok = false;
    let id = home(&s);
    let e = install::owner_invite_impl(&s, id, false).await.unwrap_err();
    assert_eq!(e.code(), ErrorCode::KeychainUnavailable);
}

/// A VPS reached over the test SSH server, with the deploy layout of `ops/vps/deploy`.
async fn vps_with_bookeeper() -> (tempfile::TempDir, AppState, TestServer, ServerId) {
    let dir = tempfile::tempdir().unwrap();
    let s = state(&dir);
    let server = TestServer::start().await;
    let id = servers::install_start_impl(
        &s,
        Place::Vps,
        "VPS",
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

    server.ok(
        "docker ps -a",
        "{\"ID\":\"9f8e7d6c5b4a\",\"Image\":\"bookeeper-server:deploy\",\"State\":\"running\"}\n",
    );
    server.ok(
        "docker inspect 9f8e7d6c5b4a",
        &json!([{"Config": {"Image": "bookeeper-server:deploy",
            "Env": ["BOOKEEPER_TLS=off", "BOOKEEPER_PUBLIC_URL=https://mobile.neokeeper.dev"],
            "Labels": {
                "com.docker.compose.project": "bookeeper",
                "com.docker.compose.project.working_dir": "/opt/bookeeper",
                "com.docker.compose.project.config_files": "/opt/bookeeper/docker-compose.yml",
                "com.docker.compose.service": "bookeeper"}}}])
        .to_string(),
    );
    server.put_file(
        "/opt/bookeeper/docker-compose.yml",
        include_bytes!("../../../../ops/vps/deploy/docker-compose.yml"),
        0o644,
    );
    server.ok("docker compose", "bookeeper-server 2.5.0\n");
    (dir, s, server, id)
}

#[tokio::test]
async fn adopt_confirm_saves_the_layout() {
    let (_dir, s, _server, id) = vps_with_bookeeper().await;
    let found = install::adopt_scan_impl(&s, id.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.service, "bookeeper");
    assert_eq!(found.version.as_deref(), Some("2.5.0"));
    assert_eq!(found.proxy, ProxyKind::External);

    install::adopt_confirm_impl(&s, id.clone()).await.unwrap();
    let rec = s.store.get(&id).unwrap();
    let layout = rec.layout.unwrap();
    assert_eq!(layout.dir, "/opt/bookeeper");
    assert_eq!(layout.compose_file, "/opt/bookeeper/docker-compose.yml");
    assert_eq!(layout.service, "bookeeper");
    assert_eq!(layout.image_ref, "bookeeper-server:deploy");
    assert!(!layout.marker);
    assert!(!layout.sudo, "the test server runs as root");
    assert_eq!(layout.env_file.as_deref(), Some("/opt/bookeeper/.env"));
    assert_eq!(
        rec.public_url.as_deref(),
        Some("https://mobile.neokeeper.dev")
    );
    assert_eq!(rec.origin, Origin::Adopted);
    assert!(rec.install.is_none());
    assert_eq!(rec.journal[0].kind, JournalKind::Adopted);
}

#[tokio::test]
async fn adopt_without_a_server_finds_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let s = state(&dir);
    let server = TestServer::start().await;
    let id = servers::install_start_impl(
        &s,
        Place::Vps,
        "VPS",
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
    server.ok("docker ps -a", "");
    assert!(install::adopt_scan_impl(&s, id.clone())
        .await
        .unwrap()
        .is_none());
    let e = install::adopt_confirm_impl(&s, id.clone())
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::NotFound);
    assert!(s.store.get(&id).unwrap().layout.is_none());
}
