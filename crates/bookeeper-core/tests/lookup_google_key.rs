//! `check_key` against a local HTTP server.

use std::io::{Read, Write};
use std::net::TcpListener;

use bookeeper_core::lookup::google::{check_key, KeyCheck};

fn serve(status: &str, body: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    std::thread::spawn(move || {
        if let Ok((mut s, _)) = listener.accept() {
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            let _ = s.write_all(response.as_bytes());
        }
    });
    base
}

async fn check(status: &str, body: &str) -> KeyCheck {
    let base = serve(status, body);
    check_key(&reqwest::Client::new(), &base, "k").await
}

#[tokio::test]
async fn ok_on_200() {
    assert_eq!(check("200 OK", r#"{"totalItems":0}"#).await, KeyCheck::Ok);
}

#[tokio::test]
async fn invalid_key_on_api_key_invalid() {
    let body = r#"{"error":{"code":400,"errors":[{"reason":"badRequest"}],"status":"INVALID_ARGUMENT","message":"API key not valid"}}"#;
    assert_eq!(check("400 Bad Request", body).await, KeyCheck::InvalidKey);
}

#[tokio::test]
async fn quota_on_daily_limit() {
    let body = r#"{"error":{"code":403,"errors":[{"reason":"dailyLimitExceeded"}]}}"#;
    assert_eq!(check("403 Forbidden", body).await, KeyCheck::Quota);
}

#[tokio::test]
async fn quota_on_429() {
    assert_eq!(check("429 Too Many Requests", "{}").await, KeyCheck::Quota);
}

#[tokio::test]
async fn invalid_key_on_access_not_configured() {
    let body = r#"{"error":{"code":403,"errors":[{"reason":"accessNotConfigured"}]}}"#;
    assert_eq!(check("403 Forbidden", body).await, KeyCheck::InvalidKey);
}

#[tokio::test]
async fn unreachable_on_500() {
    assert_eq!(
        check("500 Internal Server Error", "{}").await,
        KeyCheck::Unreachable
    );
}

#[tokio::test]
async fn unreachable_on_a_closed_port() {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let got = check_key(
        &reqwest::Client::new(),
        &format!("http://127.0.0.1:{port}"),
        "k",
    )
    .await;
    assert_eq!(got, KeyCheck::Unreachable);
}
