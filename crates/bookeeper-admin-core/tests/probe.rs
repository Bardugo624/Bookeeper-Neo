use base64::Engine;
use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::host::{FakeHost, HostKind};
use bookeeper_admin_core::install::Timeouts;
use bookeeper_admin_core::model::*;
use bookeeper_admin_core::net::FakeNet;
use bookeeper_admin_core::probe::{probe, ProbeCache, ProbeCtx};
use bookeeper_admin_core::progress::NullSink;
use bookeeper_admin_core::release::image_url;
use bookeeper_admin_core::secrets::MemorySecrets;
use bookeeper_admin_core::store::Store;
use serde_json::json;
use std::sync::Mutex;
use std::time::Duration;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

const BASE: &str = "https://u.test/v2";
const DOMAIN: &str = "libri.example.org";
const COMPOSE: &str = "docker compose -f /opt/bookeeper/compose.yaml -p bookeeper";

fn iso(offset_secs: i64) -> String {
    (OffsetDateTime::now_utc() + time::Duration::seconds(offset_secs))
        .format(&Rfc3339)
        .unwrap()
}

fn cert(not_after: String) -> CertInfo {
    CertInfo {
        not_after,
        issuer: "R11".into(),
        sha256: "ab".repeat(32),
        webpki_valid: true,
    }
}

const DF_OK: &str = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/vda1 104857600 52428800 52428800 50% /\n";

/// What the VPS answers.
struct Script<'a> {
    ps: &'a str,
    inspect: &'a str,
    logs: &'a str,
    google: &'a str,
    df: &'a str,
}

impl Default for Script<'_> {
    fn default() -> Self {
        Script {
            ps: "abc123\n",
            inspect: "true 2026-11-20T10:00:00.5Z\n",
            logs: "",
            google: "{\"source\":\"google\",\"status\":\"ok\"}\n",
            df: DF_OK,
        }
    }
}

struct Rig {
    _dir: tempfile::TempDir,
    store: Store,
    secrets: MemorySecrets,
    host: FakeHost,
    cache: ProbeCache,
    id: ServerId,
    pubkey: Option<String>,
}

impl Rig {
    /// A VPS with Caddy, installed, everything answering.
    fn vps() -> Rig {
        Rig::vps_with(Script::default())
    }

    fn vps_with(script: Script<'_>) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("data")).unwrap();
        let id = new_server_id();
        let mut r = ServerRecord::new(
            id.clone(),
            "Libreria",
            Place::Vps,
            Some(Vps {
                host: "203.0.113.24".into(),
                port: 22,
                user: "root".into(),
            }),
        );
        r.address = Some(AddressChoice::Caddy {
            domain: DOMAIN.into(),
            email: None,
        });
        r.public_url = Some(format!("https://{DOMAIN}"));
        r.layout = Some(Layout {
            dir: "/opt/bookeeper".into(),
            compose_file: "/opt/bookeeper/compose.yaml".into(),
            project: "bookeeper".into(),
            service: "bookeeper".into(),
            image_ref: "bookeeper-server:2.5.0".into(),
            caddy_service: Some("caddy".into()),
            env_file: None,
            sudo: false,
            marker: true,
        });
        store.insert(r).unwrap();
        let host = FakeHost::new(HostKind::Ssh);
        host.ok(&format!("{COMPOSE} ps -q bookeeper"), script.ps)
            .ok("docker inspect", script.inspect)
            .ok(&format!("{COMPOSE} logs"), script.logs)
            .ok(
                &format!("{COMPOSE} exec -T bookeeper bookeeper-server check-source google"),
                script.google,
            )
            .ok("df -Pk /opt/bookeeper", script.df);
        Rig {
            _dir: dir,
            store,
            secrets: MemorySecrets::new(),
            host,
            cache: ProbeCache::new(),
            id,
            pubkey: None,
        }
    }

    fn home() -> Rig {
        let mut rig = Rig::vps();
        rig.host = FakeHost::new(HostKind::Local);
        rig.store
            .update(&rig.id, |r| {
                r.place = Place::Local;
                r.vps = None;
                r.address = Some(AddressChoice::Home {
                    lan_ip: "192.168.1.20".into(),
                    port: 7843,
                });
                r.public_url = Some("https://192.168.1.20:7843".into());
                if let Some(l) = r.layout.as_mut() {
                    l.caddy_service = None;
                }
            })
            .unwrap();
        rig
    }

    fn update(&self, f: impl FnOnce(&mut ServerRecord)) {
        self.store.update(&self.id, f).unwrap();
    }

    fn record(&self) -> ServerRecord {
        self.store.get(&self.id).unwrap()
    }

    fn ctx<'a>(&'a self, net: &'a FakeNet, with_host: bool) -> ProbeCtx<'a> {
        ProbeCtx {
            host: with_host.then_some(&self.host as &dyn bookeeper_admin_core::host::Host),
            connect_error: None,
            net,
            sink: &NullSink,
            store: &self.store,
            secrets: &self.secrets,
            base: BASE,
            pubkey: self.pubkey.as_deref(),
            id: self.id.clone(),
            local_dir: None,
            timeouts: Timeouts {
                cert: Duration::from_millis(40),
                health: Duration::from_millis(40),
                poll: Duration::from_millis(5),
            },
            running_op: None,
            cache: &self.cache,
            on_status: None,
        }
    }
}

fn healthy_net(version: &'static str) -> FakeNet {
    FakeNet::new()
        .health_seq(vec![Ok(version)])
        .cert_for(DOMAIN, cert(iso(60 * 86_400)))
}

fn problem_ids(s: &StatusSnapshot) -> Vec<ProblemId> {
    s.problems.iter().map(|p| p.id).collect()
}

#[tokio::test]
async fn a_healthy_vps_is_all_good() {
    let rig = Rig::vps();
    let net = healthy_net("2.5.0");
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.headline.key, HeadlineKey::AllGood, "{:?}", s.problems);
    assert_eq!(s.tone, Tone::Ok);
    assert!(s.problems.is_empty());
    let f = &s.facts;
    assert_eq!(f.version.as_deref(), Some("2.5.0"));
    assert_eq!(f.running_since.as_deref(), Some("2026-11-20T10:00:00.5Z"));
    assert_eq!(f.google, GoogleState::Active);
    assert_eq!(f.disk_free_bytes, Some(52_428_800 * 1024));
    assert_eq!(f.disk_total_bytes, Some(104_857_600 * 1024));
    assert_eq!(f.address.as_deref(), Some("https://libri.example.org"));
    assert_eq!(f.ssh, Some(SshState::ThisKey));
    assert!(f.https_until.is_some());
    assert!(f.last_answer.is_some());
}

#[tokio::test]
async fn an_unreachable_vps_is_vps_down() {
    let rig = Rig::vps();
    let net = FakeNet::new();
    let mut ctx = rig.ctx(&net, false);
    ctx.connect_error = Some(ErrorCode::SshUnreachable);
    let s = probe(&ctx).await;
    assert_eq!(s.headline.key, HeadlineKey::VpsDown);
    assert_eq!(problem_ids(&s), [ProblemId::VpsDown]);
    assert_eq!(s.tone, Tone::Warn);
}

#[tokio::test]
async fn a_stopped_container_is_server_stopped() {
    let rig = Rig::vps_with(Script {
        ps: "",
        ..Script::default()
    });
    let net = FakeNet::new();
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.headline.key, HeadlineKey::ServerStopped);

    // `docker inspect` that says it is not running counts the same.
    let rig = Rig::vps_with(Script {
        inspect: "false 2026-11-20T10:00:00Z\n",
        ..Script::default()
    });
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.headline.key, HeadlineKey::ServerStopped);

    // A container that runs but does not answer, neither outside nor on the loopback.
    let rig = Rig::vps();
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.headline.key, HeadlineKey::ServerStopped);
    assert!(rig
        .host
        .commands()
        .iter()
        .any(|c| c.starts_with("curl -fsS --max-time 5 http://127.0.0.1:7842")));
}

#[tokio::test]
async fn docker_off_at_home() {
    let rig = Rig::home();
    rig.host.fail(
        "docker version",
        1,
        "Cannot connect to the Docker daemon at unix:///var/run/docker.sock",
    );
    let net = FakeNet::new();
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.headline.key, HeadlineKey::DockerOff);
    assert_eq!(s.facts.address.as_deref(), Some("192.168.1.20:7843"));
}

#[tokio::test]
async fn a_refused_key_is_key_refused() {
    let rig = Rig::vps();
    let net = healthy_net("2.5.0");
    let mut ctx = rig.ctx(&net, false);
    ctx.connect_error = Some(ErrorCode::SshAuthRefused);
    let s = probe(&ctx).await;
    assert_eq!(s.headline.key, HeadlineKey::KeyRefused);
    assert_eq!(s.facts.ssh, Some(SshState::Refused));

    let mut ctx = rig.ctx(&net, false);
    ctx.connect_error = Some(ErrorCode::SshHostKeyChanged);
    let s = probe(&ctx).await;
    assert_eq!(s.headline.key, HeadlineKey::HostKeyChanged);
}

#[tokio::test]
async fn a_certificate_near_expiry_is_reported_with_renew_error() {
    let rig = Rig::vps_with(Script {
        logs: "caddy-1  | 2026-11-30T09:00:00Z {\"level\":\"error\",\"msg\":\"could not get certificate\",\"error\":\"acme: challenge failed\",\"host\":\"libri.example.org\"}\n",
        ..Script::default()
    });
    let net = FakeNet::new()
        .health_seq(vec![Ok("2.5.0")])
        .cert_for(DOMAIN, cert(iso(5 * 86_400)));
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.headline.key, HeadlineKey::CertExpiring);
    assert_eq!(problem_ids(&s), [ProblemId::CertExpiring]);
    // Admin's Caddy: renewal can be tried again.
    assert_eq!(s.problems[0].action, Some(ActionId::RetryRenewal));
    assert!(net.calls().contains(&format!("cert {DOMAIN}:443")));

    // An outside web server: only «see why».
    let rig = Rig::vps();
    rig.update(|r| {
        r.address = Some(AddressChoice::External {
            public_url: format!("https://{DOMAIN}"),
        });
        r.layout.as_mut().unwrap().caddy_service = None;
    });
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.problems[0].action, Some(ActionId::SeeWhy));
}

#[tokio::test]
async fn google_invalid_from_check_source() {
    let rig = Rig::vps_with(Script {
        google: "{\"source\":\"google\",\"status\":\"invalid_key\"}\n",
        ..Script::default()
    });
    let net = healthy_net("2.5.0");
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.headline.key, HeadlineKey::GoogleInvalid);
    assert_eq!(s.facts.google, GoogleState::Invalid);
    assert_eq!(rig.record().google.unwrap().state, GoogleState::Invalid);
}

#[tokio::test]
async fn the_google_check_is_cached_for_30_minutes() {
    let check = format!("{COMPOSE} exec -T bookeeper bookeeper-server check-source google");
    let rig = Rig::vps();
    rig.update(|r| {
        r.google = Some(GoogleCache {
            state: GoogleState::Quota,
            checked_at: iso(-10 * 60),
        })
    });
    let net = healthy_net("2.5.0");
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.facts.google, GoogleState::Quota);
    assert!(!rig.host.commands().iter().any(|c| c.starts_with(&check)));

    rig.update(|r| {
        r.google = Some(GoogleCache {
            state: GoogleState::Quota,
            checked_at: iso(-40 * 60),
        })
    });
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.facts.google, GoogleState::Active);
    assert!(rig.host.commands().iter().any(|c| c.starts_with(&check)));
}

#[tokio::test]
async fn low_disk_is_reported() {
    let rig = Rig::vps_with(Script {
        df: "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/vda1 10485760 9437184 1048576 91% /\n",
        ..Script::default()
    });
    let net = healthy_net("2.5.0");
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.headline.key, HeadlineKey::DiskLow);
    assert_eq!(s.facts.disk_free_bytes, Some(1 << 30));
}

fn release_net(pubkey: &mut String) -> FakeNet {
    let b64 = |s: &str| base64::engine::general_purpose::STANDARD.encode(s);
    let manifest = json!({
        "version": "2.6.0",
        "pub_date": "2026-12-01T10:00:00Z",
        "notes": "n",
        "caddy_image": "caddy:2-alpine",
        "images": {}
    })
    .to_string();
    let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    *pubkey = b64(&kp.pk.to_box().unwrap().to_string());
    let sig = minisign::sign(
        Some(&kp.pk),
        &kp.sk,
        std::io::Cursor::new(manifest.as_bytes()),
        None,
        None,
    )
    .unwrap();
    let manifest_url = format!("{BASE}/server/2.6.0/server-manifest.json");
    let _ = image_url;
    FakeNet::new()
        .health_seq(vec![Ok("2.5.0")])
        .cert_for(DOMAIN, cert(iso(60 * 86_400)))
        .bytes(
            &format!("{BASE}/server/stable.json"),
            json!({"version": "2.6.0", "manifest": manifest_url})
                .to_string()
                .as_bytes(),
        )
        .bytes(&manifest_url, manifest.as_bytes())
        .bytes(
            &format!("{manifest_url}.sig"),
            b64(&sig.to_string()).as_bytes(),
        )
}

#[tokio::test]
async fn a_newer_release_is_update_available() {
    let mut rig = Rig::vps();
    let mut key = String::new();
    let net = release_net(&mut key);
    rig.pubkey = Some(key);
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.headline.key, HeadlineKey::UpdateAvailable);
    assert_eq!(s.update.as_ref().map(|u| u.version.as_str()), Some("2.6.0"));
    assert_eq!(s.tone, Tone::Ok);

    // The answer is remembered for an hour: no second look.
    let calls = net.calls().len();
    probe(&rig.ctx(&net, true)).await;
    let gets = |n: &FakeNet| n.calls().iter().filter(|c| c.starts_with("get ")).count();
    assert_eq!(gets(&net), 3);
    assert!(net.calls().len() > calls);
}

fn history(result: HistoryResult, at: String) -> HistoryEntry {
    HistoryEntry {
        at,
        from: Some("2.5.0".into()),
        to: "2.6.0".into(),
        result,
        seconds: Some(40),
    }
}

#[tokio::test]
async fn a_recent_rollback_is_reported() {
    let rig = Rig::vps();
    rig.update(|r| {
        r.history
            .push(history(HistoryResult::RolledBack, iso(-2 * 3600)))
    });
    let net = healthy_net("2.5.0");
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.headline.key, HeadlineKey::UpdateRolledBack);
    assert_eq!(s.headline.params["from"], Param::Text("2.5.0".into()));
    assert_eq!(s.headline.params["to"], Param::Text("2.6.0".into()));

    // Two days later it is no longer news.
    let rig = Rig::vps();
    rig.update(|r| {
        r.history
            .push(history(HistoryResult::RolledBack, iso(-2 * 86_400)))
    });
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.headline.key, HeadlineKey::AllGood);
}

#[tokio::test]
async fn a_failed_rollback_wins() {
    let rig = Rig::vps();
    rig.update(|r| {
        r.history
            .push(history(HistoryResult::RolledBack, iso(-3600)));
        r.operation = Some(OperationJournal {
            op: OpKind::Rollback,
            step: StepId::Start,
            from: Some("2.5.0".into()),
            to: Some("2.6.0".into()),
            started_at: iso(-600),
        });
    });
    let net = healthy_net("2.5.0");
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.headline.key, HeadlineKey::RollbackFailed);
    assert_eq!(s.headline.params["version"], Param::Text("2.5.0".into()));
    assert!(problem_ids(&s).contains(&ProblemId::UpdateRolledBack));
}

#[tokio::test]
async fn an_outside_update_lands_in_history() {
    let rig = Rig::vps();
    let net = healthy_net("2.4.0");
    probe(&rig.ctx(&net, true)).await;
    assert!(rig.record().history.is_empty());

    let net = healthy_net("2.5.0");
    probe(&rig.ctx(&net, true)).await;
    let h = rig.record().history;
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].result, HistoryResult::External);
    assert_eq!(h[0].from.as_deref(), Some("2.4.0"));
    assert_eq!(h[0].to, "2.5.0");

    // The same version again: nothing new.
    probe(&rig.ctx(&net, true)).await;
    assert_eq!(rig.record().history.len(), 1);

    // An update that Admin did is already in the history: not «external».
    let rig = Rig::vps();
    probe(&rig.ctx(&healthy_net("2.4.0"), true)).await;
    rig.update(|r| r.history.insert(0, history_of("2.4.0", "2.5.0")));
    probe(&rig.ctx(&healthy_net("2.5.0"), true)).await;
    assert_eq!(rig.record().history.len(), 1);
}

fn history_of(from: &str, to: &str) -> HistoryEntry {
    HistoryEntry {
        at: iso(-60),
        from: Some(from.into()),
        to: to.into(),
        result: HistoryResult::Ok,
        seconds: Some(30),
    }
}

#[tokio::test]
async fn a_missing_fact_does_not_fail_the_check() {
    let rig = Rig::vps();
    // The host answers nothing and the network neither.
    let host = FakeHost::new(HostKind::Ssh);
    let net = FakeNet::new();
    let mut ctx = rig.ctx(&net, true);
    ctx.host = Some(&host);
    let s = probe(&ctx).await;
    let f = &s.facts;
    assert_eq!(f.version, None);
    assert_eq!(f.disk_free_bytes, None);
    assert_eq!(f.https_until, None);
    assert_eq!(f.people, None);
    assert_eq!(f.google, GoogleState::Unknown);
    assert_eq!(f.last_answer, None);
}

#[tokio::test]
async fn the_snapshot_is_saved_and_emitted() {
    let rig = Rig::vps();
    let net = healthy_net("2.5.0");
    let seen: Mutex<Vec<StatusEvent>> = Mutex::new(Vec::new());
    let emit = |e: &StatusEvent| seen.lock().unwrap().push(e.clone());
    let mut ctx = rig.ctx(&net, true);
    ctx.on_status = Some(&emit);
    let s = probe(&ctx).await;
    assert_eq!(rig.record().status, Some(s.clone()));
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].server_id, rig.id);
    assert_eq!(seen[0].status, s);
}

#[tokio::test]
async fn an_operation_in_progress_is_working() {
    let rig = Rig::vps();
    let net = healthy_net("2.5.0");
    let mut ctx = rig.ctx(&net, true);
    ctx.running_op = Some(OpKind::Update);
    let s = probe(&ctx).await;
    assert_eq!(s.headline.key, HeadlineKey::Working);
    assert_eq!(s.tone, Tone::Work);
}

#[tokio::test]
async fn a_failed_update_is_not_an_outside_update() {
    let rig = Rig::vps();
    probe(&rig.ctx(&healthy_net("2.5.0"), true)).await;
    // The update to 2.6.0 failed: the server is still on 2.5.0.
    rig.update(|r| {
        r.history
            .insert(0, history(HistoryResult::Failed, iso(-60)))
    });
    probe(&rig.ctx(&healthy_net("2.5.0"), true)).await;
    assert_eq!(rig.record().history.len(), 1);

    // Nothing known before: no «outside» either.
    let rig = Rig::vps();
    rig.update(|r| {
        r.history
            .insert(0, history(HistoryResult::Failed, iso(-60)))
    });
    probe(&rig.ctx(&healthy_net("2.5.0"), true)).await;
    assert_eq!(rig.record().history.len(), 1);

    // A failure after the last check explains the new version too.
    let rig = Rig::vps();
    probe(&rig.ctx(&healthy_net("2.4.0"), true)).await;
    rig.update(|r| r.history.insert(0, history(HistoryResult::Failed, iso(60))));
    probe(&rig.ctx(&healthy_net("2.5.0"), true)).await;
    assert_eq!(rig.record().history.len(), 1);
}

#[tokio::test]
async fn cert_reason_from_caddy_errors() {
    let line = |err: &str| {
        format!(
            "caddy-1  | 2026-11-30T09:00:00Z {{\"level\":\"error\",\"msg\":\"could not get certificate\",\"error\":\"acme: {err}\"}}\n"
        )
    };
    let cases = [
        (
            "port80",
            line("challenge failed: Timeout during connect (likely firewall problem)"),
        ),
        ("port80", line("http-01 challenge failed")),
        (
            "dns",
            line("DNS problem: NXDOMAIN looking up A for libri.example.org"),
        ),
        ("other", line("rate limited")),
    ];
    for (want, logs) in &cases {
        let rig = Rig::vps_with(Script {
            logs,
            ..Script::default()
        });
        let net = FakeNet::new()
            .health_seq(vec![Ok("2.5.0")])
            .cert_for(DOMAIN, cert(iso(5 * 86_400)));
        let s = probe(&rig.ctx(&net, true)).await;
        assert_eq!(
            s.problems[0].params["reason"],
            Param::Text((*want).into()),
            "{logs}"
        );
    }
    // No error: Caddy is renewing; not Admin's Caddy: external.
    let rig = Rig::vps();
    let net = FakeNet::new()
        .health_seq(vec![Ok("2.5.0")])
        .cert_for(DOMAIN, cert(iso(5 * 86_400)));
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(
        s.problems[0].params["reason"],
        Param::Text("renewing".into())
    );
    rig.update(|r| {
        r.address = Some(AddressChoice::External {
            public_url: format!("https://{DOMAIN}"),
        });
        r.layout.as_mut().unwrap().caddy_service = None;
    });
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(
        s.problems[0].params["reason"],
        Param::Text("external".into())
    );
}

#[tokio::test]
async fn port_8080_is_not_port_80() {
    let logs = "caddy-1  | 2026-11-30T09:00:00Z {\"level\":\"error\",\"msg\":\"x\",\"error\":\"acme: dial tcp: port 8080 is closed\"}\n";
    let rig = Rig::vps_with(Script {
        logs,
        ..Script::default()
    });
    let net = FakeNet::new()
        .health_seq(vec![Ok("2.5.0")])
        .cert_for(DOMAIN, cert(iso(5 * 86_400)));
    let s = probe(&rig.ctx(&net, true)).await;
    assert_eq!(s.problems[0].params["reason"], Param::Text("other".into()));
}
