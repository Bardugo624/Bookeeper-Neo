use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::model::*;
use bookeeper_admin_core::progress::NullSink;
use bookeeper_admin_core::secrets::{account, MemorySecrets, SecretKind, Secrets};
use bookeeper_admin_lib::cmd::{app, ops, servers};
use bookeeper_admin_lib::state::{AppState, OpGuard};
use std::sync::Arc;

fn state(dir: &tempfile::TempDir) -> (AppState, Arc<MemorySecrets>) {
    let secrets = Arc::new(MemorySecrets::new());
    let state = AppState::new(
        dir.path().to_path_buf(),
        secrets.clone(),
        Arc::new(NullSink),
    )
    .unwrap();
    (state, secrets)
}

fn vps() -> Vps {
    Vps {
        host: "203.0.113.24".into(),
        port: 22,
        user: "root".into(),
    }
}

#[test]
fn install_start_at_home_and_on_a_vps() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = state(&dir);
    let home = servers::install_start_impl(&s, Place::Local, "In casa", None).unwrap();
    let r = s.store.get(&home).unwrap();
    assert_eq!(
        (r.place, r.origin, r.channel),
        (Place::Local, Origin::Installed, Channel::Stable)
    );
    let p = r.install.unwrap();
    assert_eq!(p.step, InstallStep::Checks);
    assert_eq!(p.done, vec![InstallStep::Where]);

    let remote = servers::install_start_impl(&s, Place::Vps, "  Libreria  ", Some(vps())).unwrap();
    let r = s.store.get(&remote).unwrap();
    assert_eq!(r.name, "Libreria");
    assert_eq!(r.vps, Some(vps()));
    assert_eq!(r.install.unwrap().step, InstallStep::Access);
    assert_eq!(remote.len(), 12);

    assert_eq!(servers::servers_list_impl(&s).len(), 2);
}

#[test]
fn a_second_server_at_home_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = state(&dir);
    servers::install_start_impl(&s, Place::Local, "In casa", None).unwrap();
    let e = servers::install_start_impl(&s, Place::Local, "Ancora", None).unwrap_err();
    assert_eq!(e.code(), ErrorCode::InvalidInput);
    assert_eq!(s.store.list().len(), 1);
}

#[test]
fn install_start_checks_its_input() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = state(&dir);
    for (place, name, v) in [
        (Place::Vps, "x", None),
        (Place::Vps, "", Some(vps())),
        (
            Place::Vps,
            "x",
            Some(Vps {
                host: " ".into(),
                ..vps()
            }),
        ),
        (Place::Local, &"a".repeat(61)[..], None),
    ] {
        assert_eq!(
            servers::install_start_impl(&s, place, name, v)
                .unwrap_err()
                .code(),
            ErrorCode::InvalidInput
        );
    }
    assert!(s.store.list().is_empty());
}

#[test]
fn rename_checks_the_length_of_the_name() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = state(&dir);
    let id = servers::install_start_impl(&s, Place::Vps, "Uno", Some(vps())).unwrap();
    servers::server_rename_impl(&s, &id, "Due").unwrap();
    assert_eq!(s.store.get(&id).unwrap().name, "Due");
    for bad in ["", "   ", &"a".repeat(61)] {
        assert_eq!(
            servers::server_rename_impl(&s, &id, bad)
                .unwrap_err()
                .code(),
            ErrorCode::InvalidInput
        );
    }
    servers::server_rename_impl(&s, &id, &"a".repeat(60)).unwrap();
    assert_eq!(
        servers::server_rename_impl(&s, &"nope".to_string(), "x")
            .unwrap_err()
            .code(),
        ErrorCode::NotFound
    );
    servers::server_set_channel_impl(&s, &id, Channel::Beta).unwrap();
    assert_eq!(s.store.get(&id).unwrap().channel, Channel::Beta);
}

#[test]
fn forget_removes_the_record_and_every_secret() {
    let dir = tempfile::tempdir().unwrap();
    let (s, secrets) = state(&dir);
    let id = servers::install_start_impl(&s, Place::Vps, "Uno", Some(vps())).unwrap();
    let other = servers::install_start_impl(&s, Place::Vps, "Due", Some(vps())).unwrap();
    for kind in [
        SecretKind::SshKey,
        SecretKind::Access,
        SecretKind::Refresh,
        SecretKind::SetupCode,
        SecretKind::GoogleKey,
    ] {
        secrets.set(&account(&id, kind), "x").unwrap();
    }
    secrets
        .set(&account(&other, SecretKind::Access), "keep")
        .unwrap();
    let images = dir.path().join("servers").join(&id).join("images");
    std::fs::create_dir_all(&images).unwrap();

    servers::server_forget_impl(&s, &id).unwrap();
    assert!(s.store.get(&id).is_none());
    assert_eq!(
        secrets.accounts(),
        vec![account(&other, SecretKind::Access)]
    );
    assert!(images.exists(), "the server folder stays");
    assert_eq!(
        servers::server_forget_impl(&s, &id).unwrap_err().code(),
        ErrorCode::NotFound
    );

    // Abandoning an install is the same.
    servers::install_abandon_impl(&s, &other).unwrap();
    assert!(secrets.accounts().is_empty());
}

#[test]
fn forget_waits_for_a_running_operation() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = state(&dir);
    let id = servers::install_start_impl(&s, Place::Vps, "Uno", Some(vps())).unwrap();
    let ticket = s.ops.begin(&id, OpKind::Update).unwrap();
    assert_eq!(
        servers::server_forget_impl(&s, &id).unwrap_err().code(),
        ErrorCode::Busy
    );
    drop(ticket);
    servers::server_forget_impl(&s, &id).unwrap();
}

#[test]
fn install_finish_ends_the_install_and_writes_the_journal() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = state(&dir);
    let id = servers::install_start_impl(&s, Place::Vps, "Uno", Some(vps())).unwrap();
    servers::install_finish_impl(&s, &id).unwrap();
    let r = s.store.get(&id).unwrap();
    assert!(r.install.is_none());
    assert_eq!(r.journal.len(), 1);
    assert_eq!(r.journal[0].kind, JournalKind::Installed);
    assert_eq!(
        servers::install_finish_impl(&s, &"nope".to_string())
            .unwrap_err()
            .code(),
        ErrorCode::NotFound
    );
}

#[test]
fn the_list_keeps_the_order_of_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = state(&dir);
    servers::install_start_impl(&s, Place::Vps, "Zeta", Some(vps())).unwrap();
    servers::install_start_impl(&s, Place::Vps, "Alfa", Some(vps())).unwrap();
    let names: Vec<_> = servers::servers_list_impl(&s)
        .into_iter()
        .map(|x| x.name)
        .collect();
    assert_eq!(names, ["Zeta", "Alfa"]);
}

#[test]
fn app_info_tells_about_the_keychain() {
    let dir = tempfile::tempdir().unwrap();
    let (mut s, _) = state(&dir);
    let info = app::app_info_impl(&s);
    assert_eq!(info.keychain, KeychainState::Ok);
    assert!(!info.version.is_empty() && !info.computer_name.is_empty());
    s.keychain_ok = false;
    assert_eq!(app::app_info_impl(&s).keychain, KeychainState::Unavailable);
}

#[test]
fn one_operation_per_server() {
    let guard = OpGuard::new();
    let a = "a".to_string();
    let t = guard.begin(&a, OpKind::Install).unwrap();
    assert_eq!(guard.current(&a), Some(OpKind::Install));
    assert_eq!(
        guard.begin(&a, OpKind::Update).unwrap_err().code(),
        ErrorCode::Busy
    );
    assert!(guard.begin(&"b".to_string(), OpKind::Update).is_ok());
    drop(t);
    assert_eq!(guard.current(&a), None);
    assert!(guard.begin(&a, OpKind::Update).is_ok());
}

#[tokio::test]
async fn a_stub_answers_not_ready() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = state(&dir);
    let e = ops::server_restart_impl(&s, "a".to_string())
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::NotReady);
    let id = servers::install_start_impl(&s, Place::Vps, "Uno", Some(vps())).unwrap();
    assert_eq!(
        s.hosts.get(&s, &id).await.err().unwrap().code(),
        ErrorCode::NotReady
    );
}

#[test]
fn local_addresses_are_private_ipv4() {
    for a in servers::local_addresses_impl() {
        let ip: std::net::Ipv4Addr = a.parse().unwrap();
        assert!(ip.is_private());
    }
}
