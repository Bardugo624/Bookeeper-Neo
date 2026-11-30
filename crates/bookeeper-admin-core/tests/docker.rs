use bookeeper_admin_core::docker::{download_image, load_image, parse_percent, Compose};
use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::host::{FakeHost, HostKind};
use bookeeper_admin_core::model::*;
use bookeeper_admin_core::net::FakeNet;
use bookeeper_admin_core::progress::{NullSink, VecSink};
use bookeeper_admin_core::release::{image_url, ImageFile, Manifest};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

fn layout(sudo: bool) -> Layout {
    Layout {
        dir: "/opt/bookeeper".into(),
        compose_file: "/opt/bookeeper/compose.yaml".into(),
        project: "bookeeper".into(),
        service: "server".into(),
        image_ref: "bookeeper-server:current".into(),
        caddy_service: Some("caddy".into()),
        env_file: Some("/opt/bookeeper/.env".into()),
        sudo,
        marker: true,
    }
}

fn manifest(data: &[u8]) -> Manifest {
    let mut images = BTreeMap::new();
    images.insert(
        "linux-amd64".to_string(),
        ImageFile {
            file: "bookeeper-server-2.6.0-linux-amd64.tar.gz".into(),
            size: 1000,
            sha256: hex::encode(Sha256::digest(data)),
        },
    );
    Manifest {
        version: "2.6.0".into(),
        pub_date: "2026-12-01T10:00:00Z".into(),
        notes: String::new(),
        caddy_image: "caddy:2-alpine".into(),
        images,
    }
}

#[test]
fn compose_cmd_uses_file_and_project() {
    let l = layout(false);
    let cmd = Compose { layout: &l }.cmd(&["up", "-d"]);
    assert_eq!(
        cmd.display(),
        "docker compose -f /opt/bookeeper/compose.yaml -p bookeeper up -d"
    );
}

#[test]
fn sudo_layout_prefixes_compose() {
    let l = layout(true);
    let cmd = Compose { layout: &l }.cmd(&["ps", "-q", "server"]);
    assert_eq!(
        cmd.display(),
        "sudo -n docker compose -f /opt/bookeeper/compose.yaml -p bookeeper ps -q server"
    );
}

#[tokio::test]
async fn download_reports_fraction_from_curl() {
    let data = b"image bytes";
    let m = manifest(data);
    let file = "/opt/bookeeper/images/bookeeper-server-2.6.0-linux-amd64.tar.gz";
    let host = FakeHost::new(HostKind::Ssh);
    host.ok("sudo -n install -d ", "");
    host.on(
        "sudo -n curl -fL --retry 3",
        bookeeper_admin_core::host::Output {
            status: 0,
            stdout: String::new(),
            stderr: "\r#####   50,5%\r################ 100.0%".into(),
        },
    );
    host.ok("sudo -n mv ", "");
    host.ok(
        "sudo -n sha256sum ",
        &format!("{}  {file}\n", hex::encode(Sha256::digest(data))),
    );
    let sink = VecSink::new();
    let id = "srv".to_string();
    let path = download_image(
        &host,
        &FakeNet::new(),
        &sink,
        &id,
        OpKind::Install,
        "https://u.test/v2",
        &m,
        "linux-amd64",
        "/opt/bookeeper/images",
    )
    .await
    .unwrap();
    assert_eq!(path, file);

    let url = image_url(
        "https://u.test/v2",
        "2.6.0",
        "bookeeper-server-2.6.0-linux-amd64.tar.gz",
    );
    assert_eq!(
        host.commands(),
        vec![
            "sudo -n install -d -m 0750 /opt/bookeeper/images".to_string(),
            format!("sudo -n curl -fL --retry 3 '-#' -o {file}.part {url}"),
            format!("sudo -n mv {file}.part {file}"),
            format!("sudo -n sha256sum {file}"),
        ]
    );
    // The two percentages came in one piece: the last one is what the page sees.
    let events = sink.progress_events();
    let fractions: Vec<f64> = events.iter().filter_map(|e| e.fraction).collect();
    assert_eq!(fractions.first().copied(), Some(1.0));
    let steps: Vec<(StepId, StepState)> = events.iter().map(|e| (e.step, e.state)).collect();
    assert_eq!(
        steps.last().copied(),
        Some((StepId::Verify, StepState::Done))
    );
    assert!(steps.contains(&(StepId::Download, StepState::Done)));
    assert!(sink
        .tech_lines()
        .iter()
        .any(|l| l.kind == TechKind::Cmd && l.text.starts_with("sudo -n curl -fL")));
}

/// A server Admin connected but did not install has no `images/`: curl cannot make it.
#[tokio::test]
async fn a_vps_download_makes_the_images_folder_first() {
    let data = b"image bytes";
    let m = manifest(data);
    let file = "/opt/bookeeper/images/bookeeper-server-2.6.0-linux-amd64.tar.gz";
    let host = FakeHost::new(HostKind::Ssh);
    host.ok("sudo -n install -d -m 0750 /opt/bookeeper/images", "");
    host.ok("sudo -n curl -fL --retry 3", "");
    host.ok("sudo -n mv ", "");
    host.ok(
        "sudo -n sha256sum ",
        &format!("{}  {file}\n", hex::encode(Sha256::digest(data))),
    );
    download_image(
        &host,
        &FakeNet::new(),
        &NullSink,
        &"srv".to_string(),
        OpKind::Update,
        "https://u.test/v2",
        &m,
        "linux-amd64",
        "/opt/bookeeper/images/",
    )
    .await
    .unwrap();
    let commands = host.commands();
    assert_eq!(
        commands.first().map(String::as_str),
        Some("sudo -n install -d -m 0750 /opt/bookeeper/images")
    );
    assert!(commands[1].starts_with("sudo -n curl -fL"));
}

#[tokio::test]
async fn a_folder_that_cannot_be_made_stops_the_download() {
    let m = manifest(b"image bytes");
    let host = FakeHost::new(HostKind::Ssh);
    host.fail(
        "sudo -n install -d",
        1,
        "install: cannot create directory: Read-only file system",
    );
    let err = download_image(
        &host,
        &FakeNet::new(),
        &NullSink,
        &"srv".to_string(),
        OpKind::Update,
        "https://u.test/v2",
        &m,
        "linux-amd64",
        "/opt/bookeeper/images",
    )
    .await
    .unwrap_err();
    assert!(err.to_string().contains("Read-only file system"), "{err}");
    assert!(!host.commands().iter().any(|c| c.contains("curl")));
}

#[test]
fn the_percentage_is_read_from_curl_text() {
    assert_eq!(parse_percent("###   12.5%"), Some(12.5));
    assert_eq!(parse_percent("\r  3,2%\r 40.0%"), Some(40.0));
    assert_eq!(parse_percent("100%"), Some(100.0));
    assert_eq!(parse_percent("no number here %"), None);
    assert_eq!(parse_percent("curl: (22) error"), None);
}

#[tokio::test]
async fn checksum_mismatch_removes_the_file() {
    let m = manifest(b"the right bytes");
    let file = "/opt/bookeeper/images/bookeeper-server-2.6.0-linux-amd64.tar.gz";
    let host = FakeHost::new(HostKind::Ssh);
    host.ok("sudo -n install -d ", "");
    host.ok("sudo -n curl ", "");
    host.ok("sudo -n mv ", "");
    host.ok(
        "sudo -n sha256sum ",
        &format!("{}  {file}\n", "0".repeat(64)),
    );
    host.ok("sudo -n rm ", "");
    let sink = VecSink::new();
    let err = download_image(
        &host,
        &FakeNet::new(),
        &sink,
        &"srv".to_string(),
        OpKind::Install,
        "https://u.test/v2",
        &m,
        "linux-amd64",
        "/opt/bookeeper/images",
    )
    .await
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::ChecksumMismatch);
    assert_eq!(
        host.commands().last().unwrap(),
        &format!("sudo -n rm -f {file}")
    );
    assert!(sink
        .progress_events()
        .iter()
        .any(|e| e.step == StepId::Verify && e.state == StepState::Failed));
}

#[tokio::test]
async fn at_home_the_download_is_checked_in_rust() {
    let data = b"home image";
    let m = manifest(data);
    let url = image_url(
        "https://u.test/v2",
        "2.6.0",
        "bookeeper-server-2.6.0-linux-amd64.tar.gz",
    );
    let dir = tempfile::tempdir().unwrap();
    let images = dir.path().join("images");
    let host = FakeHost::new(HostKind::Local);
    let net = FakeNet::new().bytes(&url, data);
    let path = download_image(
        &host,
        &net,
        &NullSink,
        &"srv".to_string(),
        OpKind::Install,
        "https://u.test/v2",
        &m,
        "linux-amd64",
        images.to_str().unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), data);
    assert!(host.commands().is_empty());

    // Other bytes on the site: the file goes away.
    let bad = FakeNet::new().bytes(&url, b"tampered");
    let err = download_image(
        &host,
        &bad,
        &NullSink,
        &"srv".to_string(),
        OpKind::Install,
        "https://u.test/v2",
        &m,
        "linux-amd64",
        images.to_str().unwrap(),
    )
    .await
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::ChecksumMismatch);
    assert!(!std::path::Path::new(&path).exists());
}

#[tokio::test]
async fn load_image_reads_the_tag() {
    let host = FakeHost::new(HostKind::Ssh);
    host.ok(
        "sudo -n docker load -i /opt/bookeeper/images/x.tar.gz",
        "Loaded image: bookeeper-server:2.6.0\n",
    );
    let tag = load_image(
        &host,
        &NullSink,
        &"srv".to_string(),
        OpKind::Install,
        "/opt/bookeeper/images/x.tar.gz",
        true,
    )
    .await
    .unwrap();
    assert_eq!(tag, "bookeeper-server:2.6.0");

    let silent = FakeHost::new(HostKind::Ssh);
    silent.ok("docker load", "something else\n");
    let err = load_image(
        &silent,
        &NullSink,
        &"srv".to_string(),
        OpKind::Install,
        "/x",
        false,
    )
    .await
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::ImageLoadFailed);
}

/// Answers every request with `body` and `status`.
async fn http_once(status: u16, body: Vec<u8>) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/image.tar.gz", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut tcp, _)) = listener.accept().await {
            let body = body.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let _ = tcp.read(&mut buf).await;
                let head = format!(
                    "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = tcp.write_all(head.as_bytes()).await;
                for piece in body.chunks(1024) {
                    let _ = tcp.write_all(piece).await;
                }
                let _ = tcp.shutdown().await;
            });
        }
    });
    url
}

#[tokio::test]
async fn real_net_downloads_into_a_part_file_then_renames() {
    use bookeeper_admin_core::net::{Net, RealNet};
    let data: Vec<u8> = (0..50_000u32).map(|n| (n % 251) as u8).collect();
    let url = http_once(200, data.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("images/x.tar.gz");
    let seen = std::sync::Mutex::new(Vec::new());
    RealNet::new()
        .download(&url, &dest, &|d, t| seen.lock().unwrap().push((d, t)))
        .await
        .unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), data);
    assert!(!dir.path().join("images/x.tar.gz.part").exists());
    let seen = seen.lock().unwrap().clone();
    // At most four a second, and the end always arrives.
    assert!(seen.len() <= 4, "{seen:?}");
    assert_eq!(seen.last().copied(), Some((50_000, 50_000)));

    let missing = http_once(404, b"no".to_vec()).await;
    let other = dir.path().join("y.tar.gz");
    let err = RealNet::new()
        .download(&missing, &other, &|_, _| {})
        .await
        .unwrap_err();
    assert_eq!(err.code(), ErrorCode::DownloadFailed);
    assert!(!other.exists());
    assert!(!dir.path().join("y.tar.gz.part").exists());

    assert_eq!(RealNet::new().get_bytes(&url).await.unwrap(), data);
    let ips = RealNet::new().resolve("localhost").await.unwrap();
    assert!(ips.iter().any(|ip| ip.is_loopback()));
    assert!(RealNet::new()
        .resolve("no-such-host.invalid")
        .await
        .unwrap()
        .is_empty());
}
