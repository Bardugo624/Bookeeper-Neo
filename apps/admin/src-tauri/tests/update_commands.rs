//! The update commands that need no Docker: what is newer, and the one-operation rule.

use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::host::{FakeHost, HostKind};
use bookeeper_admin_core::model::*;
use bookeeper_admin_core::net::FakeNet;
use bookeeper_admin_core::progress::NullSink;
use bookeeper_admin_core::secrets::MemorySecrets;
use bookeeper_admin_lib::cmd::{servers, update};
use bookeeper_admin_lib::state::AppState;
use std::sync::Arc;

const BASE: &str = "https://u.test/v2";
/// A manifest of 2.6.0 signed with a key made for this test.
const MANIFEST: &str = r#"{"version":"2.6.0","pub_date":"2026-12-01T10:00:00Z","notes":"Novità","caddy_image":"caddy:2-alpine","images":{}}"#;
const PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEJERTBDNkIwNEM3NUI4QzQKUldURXVIVk1zTWJndmJHMlRuVktmWjByVnFRWk5BNjUrbXVKSTlCbFF1OWRYRzNnNk9CTXBaQncK";
const SIG: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHJzaWduIHNlY3JldCBrZXkKUlVURXVIVk1zTWJndlR1MnQ1UFBXa3p5aXdLbUdwa3F1U1l4RG1UcW9FbXBscjFSelVGejNDcmI5UDFoY0ZVcmVoaVVZK3VsVm5aKzdvVW5DbnFxSG5kOXY1djlqNkRmd0FnPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk2MDEyNTI1CnpEb3psVi9la3VSUGFSSnpHcTFqSEhZUmlUR1hic1VWZU1VWGxBbzVMaVlxa2RJSlFVMmJsc054bnk5YTE2UmQrbW5McXRIR1dDN3I1TFdkNW9zS0FRPT0K";

fn state(dir: &tempfile::TempDir) -> AppState {
    let mut s = AppState::new(
        dir.path().to_path_buf(),
        Arc::new(MemorySecrets::new()),
        Arc::new(NullSink),
    )
    .unwrap();
    s.base = BASE.to_string();
    s.pubkey = Some(PUBKEY);
    s
}

fn server(s: &AppState) -> ServerId {
    let id = servers::install_start_impl(
        s,
        Place::Vps,
        "VPS",
        Some(Vps {
            host: "203.0.113.24".into(),
            port: 22,
            user: "root".into(),
        }),
    )
    .unwrap();
    s.store
        .update(&id, |r| {
            r.public_url = Some("https://libri.example.org".into());
            r.layout = Some(Layout {
                dir: "/opt/bookeeper".into(),
                compose_file: "/opt/bookeeper/compose.yaml".into(),
                project: "bookeeper".into(),
                service: "server".into(),
                image_ref: "bookeeper-server:current".into(),
                caddy_service: None,
                env_file: None,
                sudo: false,
                marker: true,
            });
        })
        .unwrap();
    id
}

fn net(running: &str) -> FakeNet {
    let url = format!("{BASE}/server/2.6.0/server-manifest.json");
    FakeNet::new()
        .bytes(
            &format!("{BASE}/server/stable.json"),
            format!(r#"{{"version":"2.6.0","manifest":"{url}"}}"#).as_bytes(),
        )
        .bytes(&url, MANIFEST.as_bytes())
        .bytes(&format!("{url}.sig"), SIG.as_bytes())
        .health_seq(vec![Ok(running)])
}

#[tokio::test]
async fn release_info_reports_a_newer_version_only() {
    let dir = tempfile::tempdir().unwrap();
    let s = state(&dir);
    let id = server(&s);
    let host = FakeHost::new(HostKind::Ssh);

    let info = update::release_info_with(&s, id.clone(), Some(&host), &net("2.5.0"))
        .await
        .unwrap();
    assert_eq!(info.current.as_deref(), Some("2.5.0"));
    assert_eq!(info.channel, Channel::Stable);
    let latest = info.latest.unwrap();
    assert_eq!(latest.version, "2.6.0");
    assert_eq!(latest.pub_date, "2026-12-01T10:00:00Z");
    assert_eq!(latest.notes, "Novità");

    // The same version, or a newer one that runs: nothing to offer.
    for running in ["2.6.0", "2.7.0"] {
        let info = update::release_info_with(&s, id.clone(), Some(&host), &net(running))
            .await
            .unwrap();
        assert_eq!(info.current.as_deref(), Some(running));
        assert!(info.latest.is_none());
    }
}

#[tokio::test]
async fn update_run_is_busy_while_running() {
    let dir = tempfile::tempdir().unwrap();
    let s = state(&dir);
    let id = server(&s);
    let _ticket = s.ops.begin(&id, OpKind::Update).unwrap();
    let e = update::update_run_impl(&s, id.clone(), "2.6.0".into())
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::Busy);
    let e = update::rollback_retry_impl(&s, id).await.unwrap_err();
    assert_eq!(e.code(), ErrorCode::Busy);
}

#[tokio::test]
async fn history_is_the_record_s_own() {
    let dir = tempfile::tempdir().unwrap();
    let s = state(&dir);
    let id = server(&s);
    for to in ["2.5.0", "2.6.0"] {
        s.store
            .history(
                &id,
                HistoryEntry {
                    at: now_iso(),
                    from: None,
                    to: to.into(),
                    result: HistoryResult::Ok,
                    seconds: Some(30),
                },
            )
            .unwrap();
    }
    let h = update::update_history_impl(&s, id).await.unwrap();
    assert_eq!(h[0].to, "2.6.0");
    assert_eq!(h.len(), 2);
}
