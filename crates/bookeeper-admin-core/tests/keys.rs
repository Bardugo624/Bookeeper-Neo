use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::host::{FakeHost, HostKind};
use bookeeper_admin_core::install::{InstallCtx, Timeouts};
use bookeeper_admin_core::keys::*;
use bookeeper_admin_core::model::*;
use bookeeper_admin_core::net::FakeNet;
use bookeeper_admin_core::progress::VecSink;
use bookeeper_admin_core::secrets::{account, MemorySecrets, SecretKind, Secrets};
use bookeeper_admin_core::store::Store;
use std::time::Duration;

const KEY: &str = "AIzaSyTopSecretKey1234";
const COMPOSE: &str = "docker compose -f /opt/bookeeper/compose.yaml -p bookeeper";
const CANDIDATE: &str = "/opt/bookeeper/.env.candidate";

fn layout(env_file: Option<&str>) -> Layout {
    Layout {
        dir: "/opt/bookeeper".into(),
        compose_file: "/opt/bookeeper/compose.yaml".into(),
        project: "bookeeper".into(),
        service: "server".into(),
        image_ref: "bookeeper-server:current".into(),
        caddy_service: None,
        env_file: env_file.map(str::to_string),
        sudo: false,
        marker: true,
    }
}

struct Rig {
    _dir: tempfile::TempDir,
    store: Store,
    secrets: MemorySecrets,
    sink: VecSink,
    host: FakeHost,
    net: FakeNet,
    id: ServerId,
}

impl Rig {
    fn new(env_file: Option<&str>) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("data")).unwrap();
        let id = new_server_id();
        let mut rec = ServerRecord::new(
            id.clone(),
            "Libreria",
            Place::Vps,
            Some(Vps {
                host: "203.0.113.24".into(),
                port: 22,
                user: "root".into(),
            }),
        );
        rec.layout = Some(layout(env_file));
        store.insert(rec).unwrap();
        Rig {
            _dir: dir,
            store,
            secrets: MemorySecrets::new(),
            sink: VecSink::new(),
            host: FakeHost::new(HostKind::Ssh),
            net: FakeNet::new(),
            id,
        }
    }

    fn ctx(&self) -> InstallCtx<'_> {
        InstallCtx {
            host: &self.host,
            net: &self.net,
            sink: &self.sink,
            store: &self.store,
            secrets: &self.secrets,
            base: "https://u.test/v2",
            pubkey: None,
            id: self.id.clone(),
            local_dir: None,
            timeouts: Timeouts {
                cert: Duration::from_millis(40),
                health: Duration::from_millis(40),
                poll: Duration::from_millis(5),
            },
        }
    }

    /// The server answers the check with `status`.
    fn script(&self, status: &str) {
        self.host.ok(
            "docker run --rm --env-file",
            &format!("{{\"source\":\"google\",\"status\":\"{status}\"}}\n"),
        );
        self.host.ok("rm -f", "");
        self.host.ok(&format!("{COMPOSE} up -d server"), "");
    }
}

#[tokio::test]
async fn the_candidate_goes_through_stdin_with_0600() {
    let r = Rig::new(Some("/opt/bookeeper/.env"));
    r.script("ok");
    let status = google_check_candidate(&r.host, &layout(Some("/opt/bookeeper/.env")), KEY)
        .await
        .unwrap();
    assert_eq!(status, KeyStatus::Ok);
    let cmds = r.host.commands();
    assert_eq!(
        cmds[0],
        format!(
            "docker run --rm --env-file {CANDIDATE} bookeeper-server:current check-source google"
        )
    );
    assert_eq!(cmds[1], format!("rm -f {CANDIDATE}"));
    // The file was written with the key and 0600 (the fake keeps what was written last).
    let (bytes, mode) = r.host.file(CANDIDATE).unwrap();
    assert_eq!(
        String::from_utf8(bytes).unwrap(),
        format!("BOOKEEPER_GOOGLE_BOOKS_KEY={KEY}\n")
    );
    assert_eq!(mode, 0o600);
}

#[tokio::test]
async fn the_candidate_file_is_removed_even_when_docker_fails() {
    let r = Rig::new(Some("/opt/bookeeper/.env"));
    r.host.fail("docker run", 125, "docker: boom");
    r.host.ok("rm -f", "");
    let e = google_check_candidate(&r.host, &layout(Some("/opt/bookeeper/.env")), KEY)
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::CommandFailed);
    assert!(r.host.commands().contains(&format!("rm -f {CANDIDATE}")));
}

#[tokio::test]
async fn an_invalid_key_is_not_saved() {
    let r = Rig::new(Some("/opt/bookeeper/.env"));
    r.script("invalid_key");
    let saved = google_save(&r.ctx(), KEY, true).await.unwrap();
    assert_eq!(
        saved,
        GoogleKeySave {
            status: KeyStatus::InvalidKey,
            saved: false
        }
    );
    assert!(r.host.file("/opt/bookeeper/.env").is_none());
    assert!(r
        .secrets
        .get(&account(&r.id, SecretKind::GoogleKey))
        .unwrap()
        .is_none());
    assert!(r.store.get(&r.id).unwrap().journal.is_empty());
}

#[tokio::test]
async fn a_quota_key_is_saved() {
    let r = Rig::new(Some("/opt/bookeeper/.env"));
    r.script("quota");
    let saved = google_save(&r.ctx(), KEY, false).await.unwrap();
    assert_eq!(
        saved,
        GoogleKeySave {
            status: KeyStatus::Quota,
            saved: true
        }
    );
    let env = r.host.file("/opt/bookeeper/.env").unwrap();
    assert_eq!(env.1, 0o600);
    assert!(String::from_utf8(env.0).unwrap().contains(KEY));
    assert_eq!(
        r.secrets
            .get(&account(&r.id, SecretKind::GoogleKey))
            .unwrap()
            .unwrap()
            .as_str(),
        KEY
    );
    let rec = r.store.get(&r.id).unwrap();
    assert_eq!(rec.google.unwrap().state, GoogleState::Quota);
    assert_eq!(rec.journal[0].kind, JournalKind::KeySaved);
    assert!(r
        .host
        .commands()
        .contains(&format!("{COMPOSE} up -d server")));
}

#[tokio::test]
async fn unreachable_is_saved_only_with_force() {
    let r = Rig::new(Some("/opt/bookeeper/.env"));
    r.script("unreachable");
    let not = google_save(&r.ctx(), KEY, false).await.unwrap();
    assert_eq!(
        not,
        GoogleKeySave {
            status: KeyStatus::Unreachable,
            saved: false
        }
    );
    assert!(r.host.file("/opt/bookeeper/.env").is_none());
    let yes = google_save(&r.ctx(), KEY, true).await.unwrap();
    assert!(yes.saved);
    assert!(r.host.file("/opt/bookeeper/.env").is_some());
    assert_eq!(
        r.store.get(&r.id).unwrap().google.unwrap().state,
        GoogleState::Unknown
    );
}

#[tokio::test]
async fn save_keeps_the_other_env_lines() {
    let r = Rig::new(Some("/opt/bookeeper/.env"));
    r.script("ok");
    r.host.put_file(
        "/opt/bookeeper/.env",
        b"TZ=Europe/Rome\nBOOKEEPER_GOOGLE_BOOKS_KEY=old\nOTHER=1\n",
    );
    google_save(&r.ctx(), KEY, false).await.unwrap();
    let env = String::from_utf8(r.host.file("/opt/bookeeper/.env").unwrap().0).unwrap();
    assert_eq!(
        env,
        format!("TZ=Europe/Rome\nBOOKEEPER_GOOGLE_BOOKS_KEY={KEY}\nOTHER=1\n")
    );

    google_remove(&r.ctx()).await.unwrap();
    let env = String::from_utf8(r.host.file("/opt/bookeeper/.env").unwrap().0).unwrap();
    assert_eq!(
        env,
        "TZ=Europe/Rome\nBOOKEEPER_GOOGLE_BOOKS_KEY=\nOTHER=1\n"
    );
    assert!(r
        .secrets
        .get(&account(&r.id, SecretKind::GoogleKey))
        .unwrap()
        .is_none());
    let rec = r.store.get(&r.id).unwrap();
    assert_eq!(rec.journal[0].kind, JournalKind::KeyRemoved);
    assert_eq!(rec.google.unwrap().state, GoogleState::None);
}

#[tokio::test]
async fn a_layout_without_env_file_is_not_admin_managed() {
    let r = Rig::new(None);
    let e = google_check_candidate(&r.host, &layout(None), KEY)
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::NotAdminManaged);
    let e = google_save(&r.ctx(), KEY, true).await.unwrap_err();
    assert_eq!(e.code(), ErrorCode::NotAdminManaged);
    assert!(r.host.commands().is_empty());
}

#[tokio::test]
async fn the_key_never_reaches_commands_or_tech_lines() {
    let r = Rig::new(Some("/opt/bookeeper/.env"));
    r.script("ok");
    google_save(&r.ctx(), KEY, false).await.unwrap();
    google_remove(&r.ctx()).await.unwrap();
    for c in r.host.commands() {
        assert!(!c.contains(KEY), "{c}");
    }
    for l in r.sink.tech_lines() {
        assert!(!l.text.contains(KEY), "{}", l.text);
    }
    let rec = serde_json::to_string(&r.store.get(&r.id).unwrap()).unwrap();
    assert!(!rec.contains(KEY));
}
