use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::model::CertInfo;
use bookeeper_admin_core::net::{FakeNet, Net};

fn cert() -> CertInfo {
    CertInfo {
        not_after: "2026-12-24T10:00:00Z".into(),
        issuer: "Let’s Encrypt".into(),
        sha256: "AB:CD".into(),
        webpki_valid: true,
    }
}

#[tokio::test]
async fn the_fake_answers_as_prepared() {
    let net = FakeNet::new()
        .resolve_to("libri.example.org", &["203.0.113.24"])
        .cert_for("libri.example.org", cert())
        .health_seq(vec![Err(ErrorCode::ApiUnreachable), Ok("2.5.0")])
        .setup_seq(vec![true, false])
        .bytes("https://x/y", b"abc");

    let ips = net.resolve("libri.example.org").await.unwrap();
    assert_eq!(
        ips,
        vec!["203.0.113.24".parse::<std::net::IpAddr>().unwrap()]
    );
    assert!(net.resolve("other.example.org").await.unwrap().is_empty());
    assert_eq!(net.cert("libri.example.org", 443).await.unwrap(), cert());
    assert!(net.cert("other.example.org", 443).await.is_err());

    assert_eq!(
        net.health("https://h", None).await.unwrap_err().code(),
        ErrorCode::ApiUnreachable
    );
    assert_eq!(net.health("https://h", None).await.unwrap(), "2.5.0");
    assert_eq!(net.health("https://h", None).await.unwrap(), "2.5.0");
    assert!(net.setup_status("https://h", None).await.unwrap());
    assert!(!net.setup_status("https://h", None).await.unwrap());

    assert_eq!(net.get_bytes("https://x/y").await.unwrap(), b"abc");
    assert_eq!(
        net.get_bytes("https://x/z").await.unwrap_err().code(),
        ErrorCode::DownloadFailed
    );

    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("a/b.bin");
    let seen = std::sync::Mutex::new(Vec::new());
    net.download("https://x/y", &dest, &|d, t| {
        seen.lock().unwrap().push((d, t))
    })
    .await
    .unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), b"abc");
    assert_eq!(*seen.lock().unwrap(), vec![(3, 3)]);
    assert!(net
        .calls()
        .contains(&"resolve libri.example.org".to_string()));
}
