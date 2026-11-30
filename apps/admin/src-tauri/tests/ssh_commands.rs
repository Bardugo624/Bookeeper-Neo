use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::host::Cmd;
use bookeeper_admin_core::model::*;
use bookeeper_admin_core::progress::VecSink;
use bookeeper_admin_core::secrets::{account, MemorySecrets, SecretKind, Secrets};
use bookeeper_admin_core::ssh::testing::TestServer;
use bookeeper_admin_core::ssh::{connect, load_private, SshAuth};
use bookeeper_admin_lib::cmd::{servers, ssh};
use bookeeper_admin_lib::state::AppState;
use std::sync::Arc;

struct Rig {
    _dir: tempfile::TempDir,
    state: AppState,
    secrets: Arc<MemorySecrets>,
    sink: Arc<VecSink>,
    server: TestServer,
    id: ServerId,
}

async fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemorySecrets::new());
    let sink = Arc::new(VecSink::new());
    let state = AppState::new(dir.path().to_path_buf(), secrets.clone(), sink.clone()).unwrap();
    let server = TestServer::start().await;
    let id = servers::install_start_impl(
        &state,
        Place::Vps,
        "Libreria",
        Some(Vps {
            host: "127.0.0.1".into(),
            port: server.port(),
            user: "root".into(),
        }),
    )
    .unwrap();
    Rig {
        _dir: dir,
        state,
        secrets,
        sink,
        server,
        id,
    }
}

fn password(p: &str) -> VpsAuth {
    VpsAuth::Password {
        password: p.to_string(),
    }
}

impl Rig {
    /// The first connection, all the way: host key trusted, key installed.
    async fn connected(&self) {
        let fp = self.server.host_key_fingerprint();
        ssh::vps_trust_host_key_impl(&self.state, self.id.clone(), fp)
            .await
            .unwrap();
        let r = ssh::vps_connect_impl(&self.state, self.id.clone(), password("secret"))
            .await
            .unwrap();
        assert_eq!(r, ConnectResult::Ok);
    }

    fn stored_key(&self) -> String {
        self.secrets
            .get(&account(&self.id, SecretKind::SshKey))
            .unwrap()
            .unwrap()
            .to_string()
    }
}

#[tokio::test]
async fn vps_connect_asks_for_the_host_key_then_installs_the_key() {
    let r = rig().await;
    let public = ssh::ssh_public_key_impl(&r.state, r.id.clone())
        .await
        .unwrap();
    assert!(public.starts_with("ssh-ed25519 "));
    assert!(public.contains(" bookeeper-admin@"));
    // The same key the second time; the private one is in the keychain, not in the record.
    assert_eq!(
        ssh::ssh_public_key_impl(&r.state, r.id.clone())
            .await
            .unwrap(),
        public
    );
    assert_eq!(r.secrets.accounts(), vec![format!("{}/ssh-key", r.id)]);
    let rec = r.state.store.get(&r.id).unwrap();
    assert_eq!(rec.ssh_key.as_ref().unwrap().public_line, public);
    assert_eq!(rec.ssh_key.unwrap().algo, KeyAlgo::Ed25519);

    // First time: the fingerprint is an answer, and nothing was sent.
    let first = ssh::vps_connect_impl(&r.state, r.id.clone(), password("secret"))
        .await
        .unwrap();
    assert_eq!(
        first,
        ConnectResult::HostKey {
            fingerprint: r.server.host_key_fingerprint()
        }
    );
    assert!(r.server.executed().is_empty());
    assert!(r.server.authorized().is_empty());
    assert!(r.state.store.get(&r.id).unwrap().host_key.is_none());

    ssh::vps_trust_host_key_impl(&r.state, r.id.clone(), r.server.host_key_fingerprint())
        .await
        .unwrap();
    let rec = r.state.store.get(&r.id).unwrap();
    assert_eq!(
        rec.host_key.unwrap().fingerprint,
        r.server.host_key_fingerprint()
    );

    let e = ssh::vps_connect_impl(&r.state, r.id.clone(), password("wrong"))
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::SshAuthRefused);
    assert!(r.server.authorized().is_empty());

    let ok = ssh::vps_connect_impl(&r.state, r.id.clone(), password("secret"))
        .await
        .unwrap();
    assert_eq!(ok, ConnectResult::Ok);
    assert_eq!(r.server.authorized(), vec![public]);
    // The password is nowhere: not in the keychain, not in a record.
    assert_eq!(r.secrets.accounts(), vec![format!("{}/ssh-key", r.id)]);
    let json = serde_json::to_string(&r.state.store.get(&r.id).unwrap()).unwrap();
    assert!(!json.contains("secret\""));
    // The step is done, and the connection is the key's.
    let p = r.state.store.get(&r.id).unwrap().install.unwrap();
    assert!(p.done.contains(&InstallStep::Access));
    assert_eq!(p.step, InstallStep::Checks);
    let host = r.state.hosts.get(&r.state, &r.id).await.unwrap();
    assert!(host.run(&Cmd::new("id").arg("-u")).await.unwrap().success());
}

#[tokio::test]
async fn a_different_host_key_is_never_accepted_in_silence() {
    let r = rig().await;
    r.connected().await;
    let e = ssh::vps_trust_host_key_impl(
        &r.state,
        r.id.clone(),
        "SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into(),
    )
    .await
    .unwrap_err();
    assert_eq!(e.code(), ErrorCode::SshHostKeyChanged);
    let e = ssh::vps_trust_host_key_impl(&r.state, r.id.clone(), "nonsense".into())
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::InvalidInput);
    // The record holds a fingerprint the server does not have: stop.
    r.state
        .store
        .update(&r.id, |x| {
            x.host_key = Some(HostKey {
                fingerprint: "SHA256:BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB".into(),
                seen_at: now_iso(),
            })
        })
        .unwrap();
    let e = ssh::vps_connect_impl(&r.state, r.id.clone(), VpsAuth::ThisKey)
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::SshHostKeyChanged);
}

#[tokio::test]
async fn this_key_and_a_key_file() {
    let r = rig().await;
    r.connected().await;
    // This key, once installed, gets in without the password.
    assert_eq!(
        ssh::vps_connect_impl(&r.state, r.id.clone(), VpsAuth::ThisKey)
            .await
            .unwrap(),
        ConnectResult::Ok
    );

    // A file with another key: it replaces the one of the server, once it works.
    let other = bookeeper_admin_core::ssh::generate("mine@laptop").unwrap();
    let path = r._dir.path().join("id_ed25519");
    std::fs::write(&path, other.private_openssh.as_bytes()).unwrap();
    let auth = VpsAuth::KeyFile {
        path: path.to_string_lossy().into_owned(),
        passphrase: None,
    };
    let before = r.stored_key();
    let e = ssh::vps_connect_impl(&r.state, r.id.clone(), auth.clone())
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::SshAuthRefused);
    assert_eq!(r.stored_key(), before);

    r.server
        .set_authorized(&[&other.public_line.replace("mine@laptop", "x")]);
    assert_eq!(
        ssh::vps_connect_impl(&r.state, r.id.clone(), auth)
            .await
            .unwrap(),
        ConnectResult::Ok
    );
    assert_eq!(
        load_private(&r.stored_key(), None).unwrap().fingerprint,
        other.fingerprint
    );
    let info = ssh::access_info_impl(&r.state, r.id.clone()).await.unwrap();
    assert_eq!(info.key_fingerprint, Some(other.fingerprint));

    let bad = path.with_file_name("not-a-key");
    std::fs::write(&bad, "hello").unwrap();
    let e = ssh::ssh_use_key_file_impl(
        &r.state,
        r.id.clone(),
        bad.to_string_lossy().into_owned(),
        None,
    )
    .await
    .unwrap_err();
    assert_eq!(e.code(), ErrorCode::SshKeyFileInvalid);
}

#[tokio::test]
async fn a_user_without_root_or_sudo_is_not_root() {
    let r = rig().await;
    r.server.ok("id -u", "1000\n");
    // The first answer is used once, the second stays.
    r.server.fail("sudo -n true", 1, "a password is required\n");
    r.server.ok("sudo -n true", "");
    let fp = r.server.host_key_fingerprint();
    ssh::vps_trust_host_key_impl(&r.state, r.id.clone(), fp)
        .await
        .unwrap();
    let e = ssh::vps_connect_impl(&r.state, r.id.clone(), password("secret"))
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::NotRoot);
    // The access is not done.
    let p = r.state.store.get(&r.id).unwrap().install.unwrap();
    assert!(!p.done.contains(&InstallStep::Access));
    assert_eq!(p.step, InstallStep::Access);

    // With sudo it goes on, and the commands that need it get `sudo -n`.
    ssh::vps_connect_impl(&r.state, r.id.clone(), password("secret"))
        .await
        .unwrap();
    let host = r.state.hosts.get(&r.state, &r.id).await.unwrap();
    host.run(&Cmd::new("docker").arg("ps").sudo(true))
        .await
        .unwrap();
    assert_eq!(r.server.executed().last().unwrap(), "sudo -n docker ps");
}

#[tokio::test]
async fn rotate_key_adds_tests_and_removes() {
    let r = rig().await;
    r.connected().await;
    let old = r.stored_key();
    let old_line = load_private(&old, None).unwrap().public_line;
    let other = bookeeper_admin_core::ssh::generate("other@x").unwrap();
    r.server.set_authorized(&[&other.public_line, &old_line]);

    let out = ssh::ssh_rotate_key_impl(&r.state, r.id.clone())
        .await
        .unwrap();
    assert_eq!(out, OpOutcome::done());

    let new = load_private(&r.stored_key(), None).unwrap();
    assert_ne!(r.stored_key(), old);
    assert_eq!(
        r.server.authorized(),
        vec![other.public_line, new.public_line.clone()]
    );
    let rec = r.state.store.get(&r.id).unwrap();
    assert_eq!(rec.ssh_key.unwrap().fingerprint, new.fingerprint);
    assert_eq!(rec.journal[0].kind, JournalKind::SshKeyRotated);
    // The steps, in order, each running then done.
    let steps: Vec<(StepId, StepState)> = r
        .sink
        .progress_events()
        .iter()
        .map(|e| (e.step, e.state))
        .collect();
    let mut want = Vec::new();
    for s in [
        StepId::Generate,
        StepId::AddKey,
        StepId::TestKey,
        StepId::RemoveKey,
    ] {
        want.push((s, StepState::Running));
        want.push((s, StepState::Done));
    }
    assert_eq!(steps, want);
    // The new key is the one that gets in, and the old one no longer does.
    let t = r.server.target("root");
    let fp = r.server.host_key_fingerprint();
    connect(&t, SshAuth::Key(new_text(&r)), Some(&fp), false)
        .await
        .unwrap();
    let e = connect(&t, SshAuth::Key(old.into()), Some(&fp), false)
        .await
        .err()
        .unwrap();
    assert_eq!(e.code(), ErrorCode::SshAuthRefused);
    // And Admin still reaches the server.
    let host = r.state.hosts.get(&r.state, &r.id).await.unwrap();
    assert!(host.run(&Cmd::new("id").arg("-u")).await.unwrap().success());
}

fn new_text(r: &Rig) -> bookeeper_admin_core::ssh::Zeroizing<String> {
    bookeeper_admin_core::ssh::Zeroizing::new(r.stored_key())
}

#[tokio::test]
async fn rotate_key_keeps_the_old_key_when_the_test_fails() {
    let r = rig().await;
    r.connected().await;
    let old = r.stored_key();
    let old_line = load_private(&old, None).unwrap().public_line;
    assert_eq!(r.server.authorized(), vec![old_line.clone()]);

    // The server stops taking keys: the new one cannot be proved.
    r.server.set_keys_accepted(false);
    let out = ssh::ssh_rotate_key_impl(&r.state, r.id.clone())
        .await
        .unwrap();
    assert!(!out.ok);
    assert_eq!(out.error, Some(ErrorCode::SshAuthRefused));
    assert_eq!(out.step, Some(StepId::TestKey));
    assert!(out.rolled_back);

    // The old key stays, the new one is gone, and nothing else changed.
    assert_eq!(r.server.authorized(), vec![old_line]);
    assert_eq!(r.stored_key(), old);
    let rec = r.state.store.get(&r.id).unwrap();
    assert_eq!(
        rec.ssh_key.unwrap().fingerprint,
        load_private(&old, None).unwrap().fingerprint
    );
    assert!(rec.journal.is_empty());
    let last = r.sink.progress_events().pop().unwrap();
    assert_eq!(
        (last.step, last.state),
        (StepId::TestKey, StepState::Failed)
    );

    r.server.set_keys_accepted(true);
    connect(
        &r.server.target("root"),
        SshAuth::Key(old.into()),
        Some(&r.server.host_key_fingerprint()),
        false,
    )
    .await
    .unwrap();
    // The guard is free again.
    assert!(r.state.ops.current(&r.id).is_none());
}

#[tokio::test]
async fn reinstall_key_with_password() {
    let r = rig().await;
    r.connected().await;
    // The provider's panel wiped the key.
    r.server.set_authorized(&[]);
    r.state.hosts.drop_conn(&r.id);
    let e = r.state.hosts.get(&r.state, &r.id).await.err().unwrap();
    assert_eq!(e.code(), ErrorCode::SshAuthRefused);

    let out = ssh::ssh_reinstall_key_impl(&r.state, r.id.clone(), "wrong".into())
        .await
        .unwrap();
    assert!(!out.ok);
    assert_eq!(out.error, Some(ErrorCode::SshAuthRefused));
    assert!(r.server.authorized().is_empty());

    let out = ssh::ssh_reinstall_key_impl(&r.state, r.id.clone(), "secret".into())
        .await
        .unwrap();
    assert_eq!(out, OpOutcome::done());
    let line = load_private(&r.stored_key(), None).unwrap().public_line;
    assert_eq!(r.server.authorized(), vec![line]);
    let host = r.state.hosts.get(&r.state, &r.id).await.unwrap();
    assert!(host.run(&Cmd::new("id").arg("-u")).await.unwrap().success());
}

#[tokio::test]
async fn access_info_reports_fingerprints() {
    let r = rig().await;
    let none = ssh::access_info_impl(&r.state, r.id.clone()).await.unwrap();
    assert_eq!(none.key_fingerprint, None);
    assert_eq!(none.host_key, None);
    assert!(!none.refused);
    assert_eq!(none.vps.unwrap().host, "127.0.0.1");

    r.connected().await;
    let info = ssh::access_info_impl(&r.state, r.id.clone()).await.unwrap();
    let key = load_private(&r.stored_key(), None).unwrap();
    assert_eq!(info.key_fingerprint, Some(key.fingerprint));
    assert_eq!(info.key_algo, Some(KeyAlgo::Ed25519));
    let host_key = info.host_key.unwrap();
    assert_eq!(host_key.fingerprint, r.server.host_key_fingerprint());
    assert!(!host_key.seen_at.is_empty());
    assert!(!info.refused);
    assert_eq!(info.account, None);

    let e = ssh::access_info_impl(&r.state, "nope".into())
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::NotFound);
}

#[tokio::test]
async fn rotate_key_records_the_journal_when_remove_fails() {
    let r = rig().await;
    r.connected().await;
    let old = r.stored_key();
    // The key is added (one write); taking the old one out fails.
    r.server.fail_writes_after(1);
    let out = ssh::ssh_rotate_key_impl(&r.state, r.id.clone())
        .await
        .unwrap();
    assert!(!out.ok);
    assert_eq!(out.step, Some(StepId::RemoveKey));
    assert_ne!(r.stored_key(), old);
    let rec = r.state.store.get(&r.id).unwrap();
    assert_eq!(rec.journal[0].kind, JournalKind::SshKeyRotated);
    assert_eq!(
        rec.journal[0].params.get("oldKeyLeft"),
        Some(&Param::Text("1".into()))
    );
    let last = r.sink.progress_events().pop().unwrap();
    assert_eq!(
        (last.step, last.state),
        (StepId::RemoveKey, StepState::Failed)
    );
}

#[tokio::test]
async fn an_offline_vps_does_not_block_another() {
    let r = rig().await;
    r.connected().await;
    // A second server whose port answers nothing: the connection hangs.
    let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = silent.local_addr().unwrap().port();
    let _hold = tokio::spawn(async move {
        let mut socks = Vec::new();
        while let Ok(s) = silent.accept().await {
            socks.push(s);
        }
    });
    let off = servers::install_start_impl(
        &r.state,
        Place::Vps,
        "Spenta",
        Some(Vps {
            host: "127.0.0.1".into(),
            port,
            user: "root".into(),
        }),
    )
    .unwrap();
    r.secrets
        .set(&account(&off, SecretKind::SshKey), &r.stored_key())
        .unwrap();
    r.state.hosts.drop_conn(&r.id);
    let slow = async {
        // Gives up on its own: the silent port would keep it waiting for 20 s.
        tokio::time::timeout(
            std::time::Duration::from_secs(3),
            r.state.hosts.get(&r.state, &off),
        )
        .await
        .is_err()
    };
    let fast = async {
        // The first one is already waiting on its own port; this one answers at once.
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        let started = std::time::Instant::now();
        r.state.hosts.get(&r.state, &r.id).await.unwrap();
        started.elapsed()
    };
    let (still_waiting, took) = tokio::join!(slow, fast);
    assert!(still_waiting);
    assert!(took < std::time::Duration::from_secs(2), "{took:?}");
}
