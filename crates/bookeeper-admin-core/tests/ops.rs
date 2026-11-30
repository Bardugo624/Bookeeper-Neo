use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::host::{FakeHost, HostKind};
use bookeeper_admin_core::install::{InstallCtx, Timeouts};
use bookeeper_admin_core::keys::{domain_change, restart, uninstall};
use bookeeper_admin_core::model::*;
use bookeeper_admin_core::net::FakeNet;
use bookeeper_admin_core::progress::VecSink;
use bookeeper_admin_core::secrets::{account, MemorySecrets, SecretKind, Secrets};
use bookeeper_admin_core::store::Store;
use std::time::Duration;

const COMPOSE: &str = "docker compose -f /opt/bookeeper/compose.yaml -p bookeeper";
const OLD_COMPOSE: &str = "name: bookeeper\nservices:\n  server:\n    image: bookeeper-server:current\n  caddy:\n    image: caddy:2.8-alpine\n    ports:\n      - \"80:80\"\n";

struct Rig {
    _dir: tempfile::TempDir,
    store: Store,
    secrets: MemorySecrets,
    sink: VecSink,
    host: FakeHost,
    net: FakeNet,
    id: ServerId,
    place: Place,
}

impl Rig {
    fn new(place: Place, marker: bool) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("data")).unwrap();
        let id = new_server_id();
        let vps = (place == Place::Vps).then(|| Vps {
            host: "203.0.113.24".into(),
            port: 22,
            user: "root".into(),
        });
        let mut rec = ServerRecord::new(id.clone(), "Libreria", place, vps);
        let (d, project) = match place {
            Place::Vps => ("/opt/bookeeper".to_string(), "bookeeper".to_string()),
            Place::Local => (
                "/home/me/servers/x".to_string(),
                "bookeeper-abc123".to_string(),
            ),
        };
        rec.layout = Some(Layout {
            compose_file: format!("{d}/compose.yaml"),
            env_file: Some(format!("{d}/.env")),
            dir: d,
            project,
            service: "server".into(),
            image_ref: "bookeeper-server:current".into(),
            caddy_service: (place == Place::Vps).then(|| "caddy".to_string()),
            sudo: false,
            marker,
        });
        rec.address = Some(AddressChoice::Caddy {
            domain: "old.example.org".into(),
            email: Some("anna@example.org".into()),
        });
        rec.public_url = Some("https://old.example.org".into());
        store.insert(rec).unwrap();
        Rig {
            _dir: dir,
            store,
            secrets: MemorySecrets::new(),
            sink: VecSink::new(),
            host: FakeHost::new(match place {
                Place::Vps => HostKind::Ssh,
                Place::Local => HostKind::Local,
            }),
            net: FakeNet::new(),
            id,
            place,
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

    fn script_uninstall(&self) {
        let c = if self.place == Place::Vps {
            COMPOSE.to_string()
        } else {
            "docker compose -f /home/me/servers/x/compose.yaml -p bookeeper-abc123".to_string()
        };
        self.host.ok(&format!("{c} down"), "");
        self.host.ok(
            "docker image ls",
            "bookeeper-server:2.6.0\nbookeeper-server:current\nbookeeper-server:<none>\ncaddy:2\n",
        );
        self.host.ok("docker image rm", "");
        self.host.ok("rm -rf", "");
    }

    fn put_marker(&self) {
        let text = format!(r#"{{"layout":1,"serverId":"{}","proxy":"caddy"}}"#, self.id);
        self.host
            .put_file("/opt/bookeeper/.bookeeper-admin.json", text.as_bytes());
    }
}

#[tokio::test]
async fn uninstall_keeps_data_by_default() {
    let r = Rig::new(Place::Vps, true);
    r.script_uninstall();
    r.put_marker();
    r.secrets
        .set(&account(&r.id, SecretKind::GoogleKey), "k")
        .unwrap();
    let out = uninstall(&r.ctx(), false).await;
    assert!(out.ok, "{out:?}");
    let cmds = r.host.commands();
    assert!(cmds.contains(&format!("{COMPOSE} down")));
    assert!(cmds.contains(&"docker image rm bookeeper-server:2.6.0".to_string()));
    assert!(cmds.contains(&"docker image rm bookeeper-server:current".to_string()));
    assert!(!cmds.iter().any(|c| c.contains("caddy:2")));
    assert!(!cmds.iter().any(|c| c.contains("<none>")));
    assert!(!cmds.iter().any(|c| c.starts_with("rm -rf")));
    // The server is forgotten.
    assert!(r.store.get(&r.id).is_none());
    assert!(r
        .secrets
        .get(&account(&r.id, SecretKind::GoogleKey))
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn uninstall_deletes_data_only_with_the_marker() {
    // The mark is not in the folder: nothing is deleted, the server stays known.
    let r = Rig::new(Place::Vps, true);
    r.script_uninstall();
    let out = uninstall(&r.ctx(), true).await;
    assert!(!out.ok);
    assert_eq!(out.error, Some(ErrorCode::NotAdminManaged));
    assert_eq!(out.step, Some(StepId::DeleteData));
    assert!(!r.host.commands().iter().any(|c| c.starts_with("rm -rf")));
    assert!(r.store.get(&r.id).is_some());

    // The mark of another server: the same.
    r.host.put_file(
        "/opt/bookeeper/.bookeeper-admin.json",
        br#"{"layout":1,"serverId":"other","proxy":"caddy"}"#,
    );
    let out = uninstall(&r.ctx(), true).await;
    assert_eq!(out.error, Some(ErrorCode::NotAdminManaged));

    // With the mark: the folder goes.
    r.put_marker();
    let out = uninstall(&r.ctx(), true).await;
    assert!(out.ok, "{out:?}");
    assert!(r
        .host
        .commands()
        .contains(&"rm -rf -- /opt/bookeeper".to_string()));
    assert!(r.store.get(&r.id).is_none());

    // A server that Admin did not install is not touched at all.
    let adopted = Rig::new(Place::Vps, false);
    adopted.script_uninstall();
    let out = uninstall(&adopted.ctx(), true).await;
    assert_eq!(out.error, Some(ErrorCode::NotAdminManaged));
    assert!(adopted.host.commands().is_empty());
}

#[tokio::test]
async fn uninstall_at_home_uses_down_v() {
    let r = Rig::new(Place::Local, true);
    r.script_uninstall();
    let out = uninstall(&r.ctx(), true).await;
    assert!(out.ok, "{out:?}");
    let cmds = r.host.commands();
    assert!(cmds.contains(
        &"docker compose -f /home/me/servers/x/compose.yaml -p bookeeper-abc123 down -v"
            .to_string()
    ));
    assert!(!cmds.iter().any(|c| c.starts_with("rm -rf")));

    // Without «delete the data», the volume stays.
    let keep = Rig::new(Place::Local, true);
    keep.script_uninstall();
    assert!(uninstall(&keep.ctx(), false).await.ok);
    assert!(!keep.host.commands().iter().any(|c| c.ends_with("down -v")));
}

fn domain_rig() -> Rig {
    let mut r = Rig::new(Place::Vps, true);
    r.host.ok("id -u", "0\n");
    r.host
        .put_file("/opt/bookeeper/compose.yaml", OLD_COMPOSE.as_bytes());
    r.host.put_file("/opt/bookeeper/Caddyfile", b"old\n");
    r.host.ok(&format!("{COMPOSE} up -d"), "");
    let net = std::mem::take(&mut r.net);
    r.net = net.cert_for(
        "new.example.org",
        CertInfo {
            not_after: "2027-02-01T00:00:00Z".into(),
            issuer: "Let’s Encrypt".into(),
            sha256: "ab".into(),
            webpki_valid: true,
        },
    );
    r
}

#[tokio::test]
async fn domain_change_checks_dns_first() {
    let mut r = domain_rig();
    let net = std::mem::take(&mut r.net);
    r.net = net.resolve_to("new.example.org", &["198.51.100.9"]);
    let out = domain_change(&r.ctx(), "new.example.org", None).await;
    assert!(!out.ok);
    assert_eq!(out.error, Some(ErrorCode::DnsMismatch));
    // Nothing was written or started.
    assert_eq!(
        r.host.file("/opt/bookeeper/compose.yaml").unwrap().0,
        OLD_COMPOSE.as_bytes()
    );
    assert!(!r.host.commands().iter().any(|c| c.contains(" up ")));
    assert_eq!(
        r.store.get(&r.id).unwrap().public_url.as_deref(),
        Some("https://old.example.org")
    );
}

#[tokio::test]
async fn domain_change_rewrites_both_files() {
    let mut r = domain_rig();
    let net = std::mem::take(&mut r.net);
    r.net = net.resolve_to("new.example.org", &["203.0.113.24"]);
    let out = domain_change(&r.ctx(), "new.example.org", Some("anna@example.org")).await;
    assert!(out.ok, "{out:?}");
    let compose = String::from_utf8(r.host.file("/opt/bookeeper/compose.yaml").unwrap().0).unwrap();
    assert!(compose.contains("BOOKEEPER_PUBLIC_URL: https://new.example.org"));
    assert!(compose.contains("image: caddy:2.8-alpine"));
    let caddyfile = String::from_utf8(r.host.file("/opt/bookeeper/Caddyfile").unwrap().0).unwrap();
    assert!(caddyfile.contains("new.example.org {"));
    assert!(caddyfile.contains("email anna@example.org"));
    assert!(r.host.commands().contains(&format!("{COMPOSE} up -d")));
    let rec = r.store.get(&r.id).unwrap();
    assert_eq!(rec.public_url.as_deref(), Some("https://new.example.org"));
    assert_eq!(
        rec.address,
        Some(AddressChoice::Caddy {
            domain: "new.example.org".into(),
            email: Some("anna@example.org".into())
        })
    );
    assert_eq!(rec.journal[0].kind, JournalKind::DomainChanged);
    let steps: Vec<StepId> = r
        .sink
        .progress_events()
        .iter()
        .filter(|e| e.state == StepState::Done)
        .map(|e| e.step)
        .collect();
    assert_eq!(steps, [StepId::Write, StepId::Start, StepId::Certificate]);
}

#[tokio::test]
async fn domain_change_puts_the_old_files_back_when_the_certificate_never_comes() {
    let mut r = domain_rig();
    r.net = FakeNet::new().resolve_to("new.example.org", &["203.0.113.24"]);
    let out = domain_change(&r.ctx(), "new.example.org", None).await;
    assert_eq!(out.error, Some(ErrorCode::CertificateTimeout));
    assert!(out.rolled_back);
    assert_eq!(
        r.host.file("/opt/bookeeper/compose.yaml").unwrap().0,
        OLD_COMPOSE.as_bytes()
    );
    assert_eq!(
        r.store.get(&r.id).unwrap().public_url.as_deref(),
        Some("https://old.example.org")
    );
}

#[tokio::test]
async fn restart_waits_for_the_health() {
    let r = Rig::new(Place::Vps, true);
    r.host.ok(&format!("{COMPOSE} restart server"), "");
    r.host.ok("curl -fsS", "{\"version\":\"2.6.0\"}");
    r.store.update(&r.id, |rec| rec.public_url = None).unwrap();
    let out = restart(&r.ctx()).await;
    assert!(out.ok, "{out:?}");
    assert_eq!(
        r.store.get(&r.id).unwrap().journal[0].kind,
        JournalKind::Restarted
    );
}

#[tokio::test]
async fn domain_change_rejects_a_bad_email_before_writing() {
    let mut r = domain_rig();
    let net = std::mem::take(&mut r.net);
    r.net = net.resolve_to("new.example.org", &["203.0.113.24"]);
    let out = domain_change(&r.ctx(), "new.example.org", Some("a@b.org}")).await;
    assert!(!out.ok);
    assert_eq!(out.error, Some(ErrorCode::InvalidInput));
    assert_eq!(
        r.host.file("/opt/bookeeper/compose.yaml").unwrap().0,
        OLD_COMPOSE.as_bytes()
    );
    assert!(!r.host.commands().iter().any(|c| c.contains(" up ")));
}

#[tokio::test]
async fn domain_change_without_email_clears_the_old_one() {
    let mut r = domain_rig();
    let net = std::mem::take(&mut r.net);
    r.net = net.resolve_to("new.example.org", &["203.0.113.24"]);
    let out = domain_change(&r.ctx(), "new.example.org", None).await;
    assert!(out.ok, "{out:?}");
    let caddyfile = String::from_utf8(r.host.file("/opt/bookeeper/Caddyfile").unwrap().0).unwrap();
    assert!(!caddyfile.contains("email"));
    assert_eq!(
        r.store.get(&r.id).unwrap().address,
        Some(AddressChoice::Caddy {
            domain: "new.example.org".into(),
            email: None
        })
    );
}
