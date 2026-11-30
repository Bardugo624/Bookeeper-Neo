use bookeeper_admin_core::host::{FakeHost, HostKind};
use bookeeper_admin_core::model::*;

fn layout(caddy: bool) -> Layout {
    Layout {
        dir: "/opt/bookeeper".into(),
        compose_file: "/opt/bookeeper/compose.yaml".into(),
        project: "bookeeper".into(),
        service: "bookeeper".into(),
        image_ref: "bookeeper-server:2.5.0".into(),
        caddy_service: caddy.then(|| "caddy".to_string()),
        env_file: None,
        sudo: false,
        marker: true,
    }
}

const COMPOSE: &str = "docker compose -f /opt/bookeeper/compose.yaml -p bookeeper logs";

async fn fetch(raw: &str) -> Vec<LogLine> {
    let host = FakeHost::new(HostKind::Ssh);
    host.ok(COMPOSE, raw);
    bookeeper_admin_core::logs::fetch(&host, &layout(true))
        .await
        .unwrap()
}

#[tokio::test]
async fn parses_server_tracing_lines() {
    let lines = fetch(
        "bookeeper-1  | 2026-11-30T10:00:00.123456789Z 2026-11-30T10:00:00.123456Z  INFO bookeeper_server: listening on 0.0.0.0:7842\n\
         bookeeper-1  | 2026-11-30T10:00:05.000000000Z 2026-11-30T10:00:05.000000Z  WARN bookeeper_core::lookup: google slow\n",
    )
    .await;
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].service, LogService::Server);
    assert_eq!(lines[0].level, LogLevel::Info);
    assert_eq!(
        lines[0].at.as_deref(),
        Some("2026-11-30T10:00:00.123456789Z")
    );
    assert_eq!(lines[0].text, "bookeeper_server: listening on 0.0.0.0:7842");
    assert_eq!(lines[1].level, LogLevel::Warn);
    assert_eq!(lines[1].text, "bookeeper_core::lookup: google slow");
}

#[tokio::test]
async fn parses_caddy_json_lines() {
    let lines = fetch(
        "caddy-1  | 2026-11-30T10:00:00.000000000Z {\"level\":\"info\",\"ts\":1.7e9,\"msg\":\"serving initial configuration\"}\n\
         caddy-1  | 2026-11-30T10:00:01.000000000Z {\"level\":\"error\",\"ts\":1.7e9,\"msg\":\"challenge failed\",\"error\":\"acme: no route\",\"host\":\"libri.example.org\"}\n\
         caddy-1  | 2026-11-30T10:00:02.000000000Z {\"level\":\"info\",\"msg\":\"obtaining certificate\",\"host\":\"libri.example.org\"}\n",
    )
    .await;
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().all(|l| l.service == LogService::Caddy));
    assert_eq!(lines[0].text, "serving initial configuration");
    assert_eq!(lines[1].level, LogLevel::Error);
    assert_eq!(lines[1].text, "challenge failed: acme: no route");
    assert_eq!(lines[2].text, "obtaining certificate (libri.example.org)");
}

#[tokio::test]
async fn maps_levels() {
    let lines = fetch(
        "bookeeper-1  | 2026-11-30T10:00:00Z 2026-11-30T10:00:00Z ERROR x: a\n\
         bookeeper-1  | 2026-11-30T10:00:00Z 2026-11-30T10:00:00Z DEBUG x: b\n\
         caddy-1  | 2026-11-30T10:00:00Z {\"level\":\"warn\",\"msg\":\"c\"}\n\
         caddy-1  | 2026-11-30T10:00:00Z {\"level\":\"debug\",\"msg\":\"d\"}\n\
         caddy-1  | 2026-11-30T10:00:00Z {\"level\":\"fatal\",\"msg\":\"e\"}\n",
    )
    .await;
    let levels: Vec<LogLevel> = lines.iter().map(|l| l.level).collect();
    assert_eq!(
        levels,
        [
            LogLevel::Error,
            LogLevel::Info,
            LogLevel::Warn,
            LogLevel::Info,
            LogLevel::Error
        ]
    );
}

#[tokio::test]
async fn redacts_setup_codes() {
    let lines = fetch(
        "bookeeper-1  | 2026-11-30T10:00:00Z 2026-11-30T10:00:00Z  INFO x: setup code ABCD-EFGH-JKMN\n",
    )
    .await;
    assert_eq!(lines[0].text, "x: setup code ‹codice›");
}

#[tokio::test]
async fn keeps_the_last_2000_lines() {
    let raw: String = (0..2500)
        .map(|i| {
            format!("bookeeper-1  | 2026-11-30T10:00:00Z 2026-11-30T10:00:00Z  INFO x: line {i}\n")
        })
        .collect();
    let lines = fetch(&raw).await;
    assert_eq!(lines.len(), 2000);
    assert_eq!(lines[0].text, "x: line 500");
    assert_eq!(lines[1999].text, "x: line 2499");
}

#[tokio::test]
async fn an_adopted_layout_without_caddy_asks_only_the_server() {
    let host = FakeHost::new(HostKind::Ssh);
    host.ok(COMPOSE, "");
    bookeeper_admin_core::logs::fetch(&host, &layout(false))
        .await
        .unwrap();
    let cmd = host.commands().pop().unwrap();
    assert!(cmd.ends_with("--tail 2000 bookeeper"), "{cmd}");
    assert!(!cmd.contains("caddy"));

    let host = FakeHost::new(HostKind::Ssh);
    host.ok(COMPOSE, "");
    bookeeper_admin_core::logs::fetch(&host, &layout(true))
        .await
        .unwrap();
    let cmd = host.commands().pop().unwrap();
    assert!(cmd.ends_with("--tail 2000 bookeeper caddy"), "{cmd}");
    assert!(cmd.contains("--since 24h --timestamps --no-color"));
}
