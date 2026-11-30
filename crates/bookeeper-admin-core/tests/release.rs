use base64::Engine;
use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::model::Channel;
use bookeeper_admin_core::net::FakeNet;
use bookeeper_admin_core::release::*;
use std::io::Cursor;

const BASE_URL: &str = "https://u.test/v2";

fn b64(s: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(s)
}

/// (pubkey, secret key) encoded as Tauri does.
fn keys() -> (String, minisign::SecretKey, minisign::PublicKey) {
    let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    (b64(&kp.pk.to_box().unwrap().to_string()), kp.sk, kp.pk)
}

fn sign(sk: &minisign::SecretKey, pk: &minisign::PublicKey, data: &[u8]) -> String {
    let sig = minisign::sign(Some(pk), sk, Cursor::new(data), None, None).unwrap();
    b64(&sig.to_string())
}

const MANIFEST: &str = r#"{"version":"2.6.0","pub_date":"2026-12-01T10:00:00Z","notes":"n","caddy_image":"caddy:2-alpine","images":{"linux-amd64":{"file":"a.tar.gz","size":3,"sha256":"ab"}}}"#;

fn net_with(pointer: &str, sig: Option<&str>) -> FakeNet {
    let mut n = FakeNet::new()
        .bytes(
            &format!("{BASE_URL}/server/stable.json"),
            pointer.as_bytes(),
        )
        .bytes(
            &format!("{BASE_URL}/server/2.6.0/server-manifest.json"),
            MANIFEST.as_bytes(),
        );
    if let Some(s) = sig {
        n = n.bytes(
            &format!("{BASE_URL}/server/2.6.0/server-manifest.json.sig"),
            s.as_bytes(),
        );
    }
    n
}

const POINTER: &str =
    r#"{"version":"2.6.0","manifest":"https://u.test/v2/server/2.6.0/server-manifest.json"}"#;

#[test]
fn verify_accepts_a_tauri_style_signature() {
    let (pubkey, sk, pk) = keys();
    let sig = sign(&sk, &pk, b"hello");
    verify(&pubkey, &sig, b"hello").unwrap();
}

#[test]
fn verify_rejects_a_changed_byte() {
    let (pubkey, sk, pk) = keys();
    let sig = sign(&sk, &pk, b"hello");
    let e = verify(&pubkey, &sig, b"hellp").unwrap_err();
    assert_eq!(e.code(), ErrorCode::SignatureInvalid);
    let e = verify(&pubkey, "not base64!", b"hello").unwrap_err();
    assert_eq!(e.code(), ErrorCode::SignatureInvalid);
}

#[tokio::test]
async fn fetch_latest_reads_pointer_manifest_and_signature() {
    let (pubkey, sk, pk) = keys();
    let sig = sign(&sk, &pk, MANIFEST.as_bytes());
    let net = net_with(POINTER, Some(&sig));
    let m = fetch_latest(&net, BASE_URL, Channel::Stable, Some(&pubkey))
        .await
        .unwrap();
    assert_eq!(m.version, "2.6.0");
    assert_eq!(m.images["linux-amd64"].file, "a.tar.gz");
    assert_eq!(
        net.calls(),
        vec![
            "get https://u.test/v2/server/stable.json",
            "get https://u.test/v2/server/2.6.0/server-manifest.json",
            "get https://u.test/v2/server/2.6.0/server-manifest.json.sig",
        ]
    );
}

#[tokio::test]
async fn fetch_latest_without_signature_is_signature_invalid() {
    let (pubkey, _, _) = keys();
    let net = net_with(POINTER, None);
    let e = fetch_latest(&net, BASE_URL, Channel::Stable, Some(&pubkey))
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::SignatureInvalid);
}

#[tokio::test]
async fn fetch_latest_without_pubkey_is_signature_invalid() {
    let (_, sk, pk) = keys();
    let sig = sign(&sk, &pk, MANIFEST.as_bytes());
    let net = net_with(POINTER, Some(&sig));
    let e = fetch_latest(&net, BASE_URL, Channel::Stable, None)
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::SignatureInvalid);
}

#[tokio::test]
async fn a_pointer_outside_the_server_folder_is_refused() {
    let (pubkey, _, _) = keys();
    let net = FakeNet::new().bytes(
        &format!("{BASE_URL}/server/stable.json"),
        br#"{"version":"1","manifest":"https://evil.test/server/x.json"}"#,
    );
    let e = fetch_latest(&net, BASE_URL, Channel::Stable, Some(&pubkey))
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::ReleaseUnavailable);
    assert_eq!(net.calls().len(), 1);
}

#[test]
fn arch_keys() {
    assert_eq!(arch_key("x86_64"), Some("linux-amd64"));
    assert_eq!(arch_key("amd64"), Some("linux-amd64"));
    assert_eq!(arch_key("aarch64"), Some("linux-arm64"));
    assert_eq!(arch_key("arm64"), Some("linux-arm64"));
    assert_eq!(arch_key("armv7l"), None);
    assert_eq!(
        image_url("https://u.test/v2/", "2.6.0", "f.tar.gz"),
        "https://u.test/v2/server/2.6.0/f.tar.gz"
    );
}

#[test]
fn is_newer_respects_prerelease_on_stable() {
    assert!(is_newer("2.6.0", "2.5.9"));
    assert!(!is_newer("2.6.0", "2.6.0"));
    assert!(!is_newer("2.6.0-beta.1", "2.6.0"));
    assert!(is_newer("2.6.0", "2.6.0-beta.1"));
    assert!(is_newer("2.6.0-beta.2", "2.6.0-beta.1"));
    assert!(!is_newer("garbage", "2.6.0"));
}

#[tokio::test]
async fn an_encoded_dot_dot_pointer_is_refused() {
    let (pubkey, _, _) = keys();
    for manifest in [
        "https://u.test/v2/server/%2e%2e/%2e%2e/x/m.json",
        "https://u.test/v2/server/%2E%2E/x/m.json",
        "https://u.test/v2/server/../x/m.json",
        "http://u.test/v2/server/2.6.0/m.json",
        "https://u.test:8443/v2/server/2.6.0/m.json",
        "https://u.test/v2/serverx/2.6.0/m.json",
    ] {
        let pointer = format!(r#"{{"version":"1","manifest":"{manifest}"}}"#);
        let net = FakeNet::new().bytes(
            &format!("{BASE_URL}/server/stable.json"),
            pointer.as_bytes(),
        );
        let e = fetch_latest(&net, BASE_URL, Channel::Stable, Some(&pubkey))
            .await
            .unwrap_err();
        assert_eq!(e.code(), ErrorCode::ReleaseUnavailable, "{manifest}");
        assert_eq!(net.calls().len(), 1, "{manifest}");
    }
}

#[tokio::test]
async fn without_pubkey_nothing_is_downloaded() {
    let net = net_with(POINTER, None);
    for key in [None, Some("  ")] {
        let e = fetch_latest(&net, BASE_URL, Channel::Stable, key)
            .await
            .unwrap_err();
        assert_eq!(e.code(), ErrorCode::SignatureInvalid);
    }
    assert!(net.calls().is_empty());
}
