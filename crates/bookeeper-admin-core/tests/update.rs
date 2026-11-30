use base64::Engine;
use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::host::{FakeHost, HostKind};
use bookeeper_admin_core::install::Timeouts;
use bookeeper_admin_core::model::*;
use bookeeper_admin_core::net::FakeNet;
use bookeeper_admin_core::progress::VecSink;
use bookeeper_admin_core::release::image_url;
use bookeeper_admin_core::secrets::MemorySecrets;
use bookeeper_admin_core::store::Store;
use bookeeper_admin_core::update::{retry_rollback, run, UpdateCtx};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::time::Duration;

const BASE: &str = "https://u.test/v2";
const IMAGE: &[u8] = b"the image of the server";
const FILE: &str = "/opt/bookeeper/images/bookeeper-server-2.6.0-linux-amd64.tar.gz";

fn b64(s: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(s)
}

fn sha() -> String {
    hex::encode(Sha256::digest(IMAGE))
}

fn release_net(pubkey: &mut String, health: Vec<Result<&str, ErrorCode>>) -> FakeNet {
    let file = "bookeeper-server-2.6.0-linux-amd64.tar.gz";
    let manifest = json!({
        "version": "2.6.0", "pub_date": "2026-12-01T10:00:00Z", "notes": "n",
        "caddy_image": "caddy:2-alpine",
        "images": {"linux-amd64": {"file": file, "size": IMAGE.len(), "sha256": sha()}}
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
    let url = format!("{BASE}/server/2.6.0/server-manifest.json");
    FakeNet::new()
        .bytes(
            &format!("{BASE}/server/stable.json"),
            json!({"version": "2.6.0", "manifest": url})
                .to_string()
                .as_bytes(),
        )
        .bytes(&url, manifest.as_bytes())
        .bytes(&format!("{url}.sig"), b64(&sig.to_string()).as_bytes())
        .bytes(&image_url(BASE, "2.6.0", file), IMAGE)
        .health_seq(health)
}

fn layout(sudo: bool) -> Layout {
    Layout {
        dir: "/opt/bookeeper".into(),
        compose_file: "/opt/bookeeper/compose.yaml".into(),
        project: "bookeeper".into(),
        service: "server".into(),
        image_ref: "bookeeper-server:current".into(),
        caddy_service: None,
        env_file: Some("/opt/bookeeper/.env".into()),
        sudo,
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
    pubkey: String,
    id: ServerId,
    layout: Layout,
}

impl Rig {
    fn new(layout: Layout, health: Vec<Result<&str, ErrorCode>>) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("data")).unwrap();
        let id = new_server_id();
        let mut record = ServerRecord::new(
            id.clone(),
            "Libreria",
            Place::Vps,
            Some(Vps {
                host: "203.0.113.24".into(),
                port: 22,
                user: "root".into(),
            }),
        );
        record.address = Some(AddressChoice::Caddy {
            domain: "libri.example.org".into(),
            email: None,
        });
        record.public_url = Some("https://libri.example.org".into());
        record.layout = Some(layout.clone());
        store.insert(record).unwrap();
        let mut pubkey = String::new();
        let net = release_net(&mut pubkey, health);
        Rig {
            _dir: dir,
            store,
            secrets: MemorySecrets::new(),
            sink: VecSink::new(),
            host: FakeHost::new(HostKind::Ssh),
            net,
            pubkey,
            id,
            layout,
        }
    }

    fn ctx(&self) -> UpdateCtx<'_> {
        UpdateCtx {
            host: &self.host,
            net: &self.net,
            sink: &self.sink,
            store: &self.store,
            secrets: &self.secrets,
            base: BASE,
            pubkey: Some(&self.pubkey),
            id: self.id.clone(),
            local_dir: None,
            timeouts: Timeouts {
                cert: Duration::from_millis(40),
                health: Duration::from_millis(40),
                poll: Duration::from_millis(5),
            },
        }
    }

    fn record(&self) -> ServerRecord {
        self.store.get(&self.id).unwrap()
    }

    fn compose(&self) -> String {
        let l = &self.layout;
        let sudo = if l.sudo { "sudo -n " } else { "" };
        format!(
            "{sudo}docker compose -f {} -p {}",
            l.compose_file, l.project
        )
    }

    /// Everything an update needs, answering.
    fn script(&self) {
        let h = &self.host;
        let c = self.compose();
        let sudo = if self.layout.sudo { "sudo -n " } else { "" };
        h.ok("uname -m", "x86_64\n");
        h.ok("sudo -n install -d", "");
        h.ok("sudo -n curl -fL", "");
        h.ok("sudo -n mv ", "");
        h.ok("sudo -n sha256sum ", &format!("{}  file\n", sha()));
        h.ok(
            &format!("{sudo}docker load"),
            "Loaded image: bookeeper-server:2.6.0\n",
        );
        h.ok(
            &format!(
                "{c} exec -T {} bookeeper-server snapshot",
                self.layout.service
            ),
            "",
        );
        h.ok(&format!("{sudo}docker image inspect"), "sha256:oldimage\n");
        h.ok(&format!("{sudo}docker tag"), "");
        h.ok(&format!("{c} up -d"), "");
        h.ok(&format!("{c} stop"), "");
        h.ok(&format!("{c} run --rm --no-deps -T"), "");
    }

    /// The operation an update that was cut at `step` leaves.
    fn leave(&self, op: OpKind, step: StepId) {
        self.store
            .update(&self.id, |r| {
                r.operation = Some(OperationJournal {
                    op,
                    step,
                    from: Some("2.5.0".into()),
                    to: Some("2.6.0".into()),
                    started_at: now_iso(),
                })
            })
            .unwrap();
    }
}

/// The copies the commands asked for, in order; each named `pre-2.6.0-AAAAMMGGThhmmssZ.sqlite`.
fn snaps(cmds: &[String]) -> Vec<String> {
    let names: Vec<String> = cmds
        .iter()
        .filter_map(|c| c.split(" snapshot --to ").nth(1))
        .map(|rest| rest.split(' ').next().unwrap_or_default().to_string())
        .collect();
    for n in &names {
        let stamp = n
            .strip_prefix("/data/snapshots/pre-2.6.0-")
            .and_then(|r| r.strip_suffix(".sqlite"))
            .unwrap_or_else(|| panic!("bad name {n}"));
        let b = stamp.as_bytes();
        assert!(
            b.len() == 16
                && b[8] == b'T'
                && b[15] == b'Z'
                && b.iter()
                    .enumerate()
                    .all(|(i, c)| i == 8 || i == 15 || c.is_ascii_digit()),
            "bad stamp {stamp}"
        );
    }
    names
}

fn steps(sink: &VecSink, op: OpKind) -> Vec<(StepId, StepState)> {
    sink.progress_events()
        .iter()
        .filter(|e| e.op == op)
        .map(|e| (e.step, e.state))
        .collect()
}

#[tokio::test]
async fn update_runs_snapshot_switch_and_health() {
    let rig = Rig::new(layout(false), vec![Ok("2.5.0"), Ok("2.5.0"), Ok("2.6.0")]);
    rig.script();
    let out = run(&rig.ctx(), "2.6.0").await;
    assert!(out.ok, "{out:?}");
    let c = rig.compose();
    let cmds: Vec<String> = rig
        .host
        .commands()
        .into_iter()
        .filter(|c| !c.starts_with("ls ") && !c.contains("image ls"))
        .collect();
    let snap = snaps(&cmds).pop().expect("a snapshot");
    assert_eq!(
        cmds,
        vec![
            "uname -m".to_string(),
            "sudo -n install -d -m 0750 /opt/bookeeper/images".to_string(),
            format!(
                "sudo -n curl -fL --retry 3 '-#' -o {FILE}.part {}",
                image_url(BASE, "2.6.0", "bookeeper-server-2.6.0-linux-amd64.tar.gz")
            ),
            format!("sudo -n mv {FILE}.part {FILE}"),
            format!("sudo -n sha256sum {FILE}"),
            format!("docker load -i {FILE}"),
            format!("{c} exec -T server bookeeper-server snapshot --to {snap} --keep 3"),
            "docker image inspect -f '{{.Id}}' bookeeper-server:current".to_string(),
            "docker tag sha256:oldimage bookeeper-server:previous".to_string(),
            "docker tag bookeeper-server:2.6.0 bookeeper-server:current".to_string(),
            format!("{c} up -d server"),
        ]
    );
    let done: Vec<StepId> = steps(&rig.sink, OpKind::Update)
        .into_iter()
        .filter(|(_, s)| *s == StepState::Done)
        .map(|(s, _)| s)
        .collect();
    assert_eq!(
        done,
        vec![
            StepId::Download,
            StepId::Verify,
            StepId::Load,
            StepId::Snapshot,
            StepId::Switch,
            StepId::Health
        ]
    );
    let rec = rec_after(&rig);
    assert!(rec.operation.is_none());
    assert_eq!(rec.journal[0].kind, JournalKind::Updated);
}

fn rec_after(rig: &Rig) -> ServerRecord {
    rig.record()
}

#[tokio::test]
async fn an_older_version_is_update_older() {
    let rig = Rig::new(layout(false), vec![Ok("2.6.0")]);
    rig.script();
    let out = run(&rig.ctx(), "2.6.0").await;
    assert!(!out.ok);
    assert_eq!(out.error, Some(ErrorCode::UpdateOlder));
    assert!(!out.rolled_back);
    assert!(rig.host.commands().is_empty());
    assert!(rig.record().operation.is_none());
}

#[tokio::test]
async fn a_health_timeout_rolls_back_and_restores_the_snapshot() {
    let rig = Rig::new(layout(false), vec![Ok("2.5.0")]);
    rig.script();
    let out = run(&rig.ctx(), "2.6.0").await;
    assert_eq!(
        out,
        OpOutcome::failed(
            ErrorCode::HealthTimeout,
            Some(StepId::Health),
            true,
            out.detail.clone()
        )
    );
    let c = rig.compose();
    let cmds = rig.host.commands();
    let snap = snaps(&cmds).pop().expect("a snapshot");
    let from = cmds
        .iter()
        .position(|x| x == &format!("{c} stop server"))
        .expect("stopped");
    assert_eq!(
        cmds[from..],
        [
            format!("{c} stop server"),
            "docker tag bookeeper-server:previous bookeeper-server:current".to_string(),
            format!("{c} run --rm --no-deps -T server restore-snapshot --from {snap}"),
            format!("{c} up -d server"),
        ]
    );
    let rec = rig.record();
    assert!(rec.operation.is_none());
    assert_eq!(rec.journal[0].kind, JournalKind::RolledBack);
    let problems = rec.status.unwrap().problems;
    assert!(problems.iter().any(|p| p.id == ProblemId::UpdateRolledBack));
    assert_eq!(
        steps(&rig.sink, OpKind::Rollback).last().copied(),
        Some((StepId::Health, StepState::Done))
    );
}

#[tokio::test]
async fn a_retry_after_a_rollback_uses_a_new_snapshot_name() {
    let rig = Rig::new(layout(false), vec![Ok("2.5.0")]);
    rig.script();
    let first = run(&rig.ctx(), "2.6.0").await;
    assert!(!first.ok && first.rolled_back);
    let _ = run(&rig.ctx(), "2.6.0").await;
    let names = snaps(&rig.host.commands());
    assert_eq!(names.len(), 2, "{names:?}");
    assert_ne!(names[0], names[1]);
}

#[tokio::test]
async fn a_resumed_snapshot_takes_a_fresh_name_and_the_rollback_restores_it() {
    let rig = Rig::new(layout(false), vec![Ok("2.5.0")]);
    let c = rig.compose();
    // The server refuses a name that is there: such a refusal is never taken as done.
    rig.host.fail(
        &format!("{c} exec -T server bookeeper-server snapshot --to /data/snapshots/pre-2.6.0-20261101T100000Z.sqlite"),
        1,
        "esiste già",
    );
    rig.script();
    // An earlier try stopped at the snapshot (a copy may be there, old or half written).
    rig.store
        .update(&rig.id, |r| {
            r.operation = Some(OperationJournal {
                op: OpKind::Update,
                step: StepId::Snapshot,
                from: Some("2.5.0".into()),
                to: Some("2.6.0".into()),
                started_at: "2026-11-01T10:00:00Z".into(),
            })
        })
        .unwrap();
    let out = run(&rig.ctx(), "2.6.0").await;
    assert!(out.rolled_back, "{out:?}");
    let cmds = rig.host.commands();
    let names = snaps(&cmds);
    assert_eq!(names.len(), 1);
    assert!(!names[0].contains("20261101T100000Z"), "{}", names[0]);
    assert!(
        cmds.contains(&format!(
            "{c} run --rm --no-deps -T server restore-snapshot --from {}",
            names[0]
        )),
        "{cmds:?}"
    );
}

#[tokio::test]
async fn a_failed_snapshot_is_not_resumed_as_done() {
    let rig = Rig::new(layout(false), vec![Ok("2.5.0")]);
    let c = rig.compose();
    rig.host.fail(
        &format!("{c} exec -T server bookeeper-server snapshot"),
        1,
        "esiste già",
    );
    rig.script();
    rig.leave(OpKind::Update, StepId::Snapshot);
    let out = run(&rig.ctx(), "2.6.0").await;
    assert!(!out.ok && !out.rolled_back);
    assert_eq!(out.step, Some(StepId::Snapshot));
    assert!(!rig.host.commands().iter().any(|c| c.contains("docker tag")));
    // The record holds the start of that try, which names its copy.
    let op = rig.record().operation.unwrap();
    assert_eq!(op.step, StepId::Snapshot);
    let stamp: String = op
        .started_at
        .chars()
        .filter(|c| *c != '-' && *c != ':')
        .collect();
    assert_eq!(
        snaps(&rig.host.commands()),
        vec![format!("/data/snapshots/pre-2.6.0-{stamp}.sqlite")]
    );
}

#[tokio::test]
async fn a_failed_rollback_is_reported_and_retryable() {
    let rig = Rig::new(layout(false), vec![Ok("2.5.0")]);
    let c = rig.compose();
    rig.host.fail(&format!("{c} run --rm"), 1, "locked");
    rig.script();
    let out = run(&rig.ctx(), "2.6.0").await;
    assert!(!out.ok);
    assert!(!out.rolled_back);
    assert_eq!(out.step, Some(StepId::Restore));
    assert_eq!(out.error, Some(ErrorCode::CommandFailed));
    let rec = rig.record();
    let op = rec.operation.unwrap();
    assert_eq!((op.op, op.step), (OpKind::Rollback, StepId::Restore));
    let problems = rec.status.unwrap().problems;
    assert!(problems.iter().any(|p| p.id == ProblemId::RollbackFailed));
}

#[tokio::test]
async fn retry_rollback_finishes_the_rollback() {
    let rig = Rig::new(layout(false), vec![Ok("2.5.0")]);
    let c = rig.compose();
    rig.host.fail(&format!("{c} run --rm"), 1, "locked");
    rig.host.ok(&format!("{c} run --rm"), "");
    rig.script();
    let first = run(&rig.ctx(), "2.6.0").await;
    assert!(!first.ok && !first.rolled_back);
    let out = retry_rollback(&rig.ctx()).await;
    assert!(out.rolled_back, "{out:?}");
    assert!(!out.ok);
    let rec = rig.record();
    assert!(rec.operation.is_none());
    assert_eq!(rec.history[0].result, HistoryResult::RolledBack);
    // Nothing to retry now.
    let again = retry_rollback(&rig.ctx()).await;
    assert_eq!(again.error, Some(ErrorCode::InvalidInput));
}

#[tokio::test]
async fn resume_after_switch_finishes_when_health_answers() {
    let rig = Rig::new(layout(false), vec![Ok("2.6.0")]);
    rig.script();
    rig.leave(OpKind::Update, StepId::Switch);
    let out = run(&rig.ctx(), "2.6.0").await;
    assert!(out.ok, "{out:?}");
    let cmds = rig.host.commands();
    assert!(!cmds
        .iter()
        .any(|c| c.contains("curl") || c.contains("snapshot") || c.contains("docker tag")));
    let rec = rig.record();
    assert!(rec.operation.is_none());
    assert_eq!(rec.history[0].result, HistoryResult::Ok);
    assert_eq!(rec.history[0].from.as_deref(), Some("2.5.0"));
}

#[tokio::test]
async fn resume_after_switch_rolls_back_when_health_does_not_answer() {
    let rig = Rig::new(layout(false), vec![Ok("2.5.0")]);
    rig.script();
    rig.leave(OpKind::Update, StepId::Switch);
    let out = run(&rig.ctx(), "2.6.0").await;
    assert!(!out.ok);
    assert!(out.rolled_back);
    assert!(rig
        .host
        .commands()
        .iter()
        .any(|c| c.contains("restore-snapshot")));
    assert_eq!(rig.record().history[0].result, HistoryResult::RolledBack);
}

#[tokio::test]
async fn history_records_ok_and_rolled_back() {
    let rig = Rig::new(layout(false), vec![Ok("2.5.0")]);
    rig.script();
    let out = run(&rig.ctx(), "2.6.0").await;
    assert!(out.rolled_back);
    let rec = rig.record();
    let h = &rec.history[0];
    assert_eq!(
        (h.from.as_deref(), h.to.as_str(), h.result),
        (Some("2.5.0"), "2.6.0", HistoryResult::RolledBack)
    );

    // The same rig, now with the server answering the new version.
    let ok = Rig::new(layout(false), vec![Ok("2.5.0"), Ok("2.6.0")]);
    ok.script();
    assert!(run(&ok.ctx(), "2.6.0").await.ok);
    let rec = ok.record();
    assert_eq!(rec.history.len(), 1);
    assert_eq!(rec.history[0].result, HistoryResult::Ok);
    assert!(rec.history[0].seconds.is_some());
    assert_eq!(rec.journal[0].kind, JournalKind::Updated);
}

#[tokio::test]
async fn cleanup_keeps_two_images_and_two_tags() {
    let rig = Rig::new(layout(false), vec![Ok("2.5.0"), Ok("2.6.0")]);
    rig.script();
    rig.host.ok(
        "ls -1t /opt/bookeeper/images",
        "b-2.6.0.tar.gz\nb-2.5.0.tar.gz\nb-2.4.0.tar.gz\nb-2.3.0.tar.gz\nb-2.7.0.tar.gz.part\n",
    );
    rig.host.ok(
        "docker image ls bookeeper-server",
        "bookeeper-server:2.6.0\nbookeeper-server:2.5.0\nbookeeper-server:2.4.0\nbookeeper-server:2.3.0\nbookeeper-server:current\nbookeeper-server:previous\n",
    );
    rig.host.ok("rm -f", "");
    rig.host.ok("docker image rm", "");
    assert!(run(&rig.ctx(), "2.6.0").await.ok);
    let cmds = rig.host.commands();
    let removed: Vec<&String> = cmds
        .iter()
        .filter(|c| c.starts_with("rm ") || c.starts_with("docker image rm"))
        .collect();
    assert_eq!(
        removed,
        vec![
            "rm -f /opt/bookeeper/images/b-2.4.0.tar.gz",
            "rm -f /opt/bookeeper/images/b-2.3.0.tar.gz",
            "docker image rm bookeeper-server:2.4.0",
            "docker image rm bookeeper-server:2.3.0",
        ]
    );
}

#[tokio::test]
async fn an_adopted_layout_retags_its_image_ref() {
    let adopted = Layout {
        dir: "/opt/bookeeper".into(),
        compose_file: "/opt/bookeeper/docker-compose.yml".into(),
        project: "bk".into(),
        service: "bookeeper".into(),
        image_ref: "bookeeper-server:deploy".into(),
        caddy_service: None,
        env_file: None,
        sudo: false,
        marker: false,
    };
    let rig = Rig::new(adopted, vec![Ok("2.5.0"), Ok("2.6.0")]);
    rig.script();
    assert!(run(&rig.ctx(), "2.6.0").await.ok);
    let cmds = rig.host.commands();
    assert!(cmds.contains(&"docker image inspect -f '{{.Id}}' bookeeper-server:deploy".to_string()));
    assert!(cmds.contains(&"docker tag bookeeper-server:2.6.0 bookeeper-server:deploy".to_string()));
    assert!(cmds
        .iter()
        .any(|c| c == "docker compose -f /opt/bookeeper/docker-compose.yml -p bk up -d bookeeper"));
}

#[tokio::test]
async fn sudo_layout_prefixes_every_command() {
    let rig = Rig::new(layout(true), vec![Ok("2.5.0")]);
    rig.script();
    // A rollback too, so that its commands are in the list.
    let out = run(&rig.ctx(), "2.6.0").await;
    assert!(out.rolled_back);
    for c in rig.host.commands() {
        assert!(
            c == "uname -m" || c.starts_with("sudo -n "),
            "not prefixed: {c}"
        );
    }
}
