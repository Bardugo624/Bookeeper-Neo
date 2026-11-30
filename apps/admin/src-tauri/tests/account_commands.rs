//! The account commands, against a small stand-in for the server's API.

use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::model::*;
use bookeeper_admin_core::progress::NullSink;
use bookeeper_admin_core::secrets::{account, MemorySecrets, SecretKind, Secrets};
use bookeeper_admin_lib::cmd::account as cmd;
use bookeeper_admin_lib::state::AppState;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

type Seen = Arc<Mutex<Vec<(String, Value)>>>;

/// Answers `METHOD /path` with a status and a JSON body; keeps what it was asked.
async fn mock(routes: Vec<(&'static str, u16, Value)>) -> (String, Seen) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen: Seen = Arc::default();
    let log = seen.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut tcp, _)) = listener.accept().await else {
                return;
            };
            let (routes, log) = (routes.clone(), log.clone());
            tokio::spawn(async move {
                let mut data = Vec::new();
                let mut buf = [0u8; 4096];
                let (head, body) = loop {
                    let n = tcp.read(&mut buf).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    data.extend_from_slice(&buf[..n]);
                    let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") else {
                        continue;
                    };
                    let head = String::from_utf8_lossy(&data[..at]).to_string();
                    let len = head
                        .lines()
                        .find_map(|l| {
                            l.to_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                        })
                        .unwrap_or(0);
                    if data.len() >= at + 4 + len {
                        break (head, data[at + 4..at + 4 + len].to_vec());
                    }
                };
                let line = head.lines().next().unwrap_or("");
                let mut parts = line.split(' ');
                let key = format!(
                    "{} {}",
                    parts.next().unwrap_or(""),
                    parts.next().unwrap_or("")
                );
                log.lock().unwrap().push((
                    key.clone(),
                    serde_json::from_slice(&body).unwrap_or(Value::Null),
                ));
                let (status, out) = routes
                    .iter()
                    .find(|(k, _, _)| *k == key)
                    .map(|(_, s, b)| (*s, b.to_string()))
                    .unwrap_or((404, r#"{"error_code":"not_found","message":"no"}"#.into()));
                let resp = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{out}",
                    out.len()
                );
                let _ = tcp.write_all(resp.as_bytes()).await;
                let _ = tcp.shutdown().await;
            });
        }
    });
    (base, seen)
}

fn state(dir: &tempfile::TempDir) -> (AppState, Arc<MemorySecrets>) {
    let secrets = Arc::new(MemorySecrets::new());
    let mut s = AppState::new(
        dir.path().to_path_buf(),
        secrets.clone(),
        Arc::new(NullSink),
    )
    .unwrap();
    s.computer_name = "PC di Anna".into();
    (s, secrets)
}

fn server(s: &AppState, url: Option<&str>) -> ServerId {
    let id = new_server_id();
    let mut r = ServerRecord::new(id.clone(), "Casa", Place::Local, None);
    r.public_url = url.map(str::to_string);
    s.store.insert(r).unwrap();
    id
}

fn auth(role: &str, name: &str) -> Value {
    json!({
        "library": {"id": "lib1", "name": "Libreria Rossi"},
        "user": {"id": "u1", "display_name": name, "role": role, "email": "anna@example.org"},
        "session": {"device_id": "dev1", "access_token": "ACCESS-1", "refresh_token": "REFRESH-1", "expires_in": 900}
    })
}

fn owner_form() -> OwnerForm {
    OwnerForm {
        library_name: "Libreria Rossi".into(),
        display_name: "Anna Rossi".into(),
        email: "anna@example.org".into(),
        password: "correct horse battery".into(),
    }
}

#[tokio::test]
async fn create_owner_saves_the_account_and_forgets_the_code() {
    let (base, seen) = mock(vec![(
        "POST /api/v1/setup",
        201,
        auth("owner", "Anna Rossi"),
    )])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (s, secrets) = state(&dir);
    let id = server(&s, Some(&base));
    let code_key = account(&id, SecretKind::SetupCode);
    secrets
        .set(
            &code_key,
            r#"{"code":"AB12-CD34","startedAt":"2026-11-30T10:00:00Z"}"#,
        )
        .unwrap();

    let acct = cmd::create_owner_impl(&s, id.clone(), owner_form())
        .await
        .unwrap();
    assert_eq!(
        acct,
        ApiAccount {
            display_name: "Anna Rossi".into(),
            role: Role::Owner,
            library_name: "Libreria Rossi".into(),
        }
    );
    let r = s.store.get(&id).unwrap();
    assert_eq!(r.account, Some(acct));
    assert_eq!(
        r.account_meta,
        Some(AccountMeta {
            library_id: "lib1".into(),
            user_id: "u1".into(),
            device_id: "dev1".into()
        })
    );
    // tokens in the keychain, not in the record; the code is gone
    assert_eq!(
        secrets.accounts(),
        vec![
            account(&id, SecretKind::Access),
            account(&id, SecretKind::Refresh)
        ]
    );
    let on_disk = std::fs::read_to_string(dir.path().join("servers.json")).unwrap();
    assert!(!on_disk.contains("ACCESS-1") && !on_disk.contains("REFRESH-1"));
    // the request carried the code, the device and the kind
    let seen = seen.lock().unwrap();
    let body = &seen[0].1;
    assert_eq!(body["setup_code"], "AB12-CD34");
    assert_eq!(body["device_kind"], "desktop");
    assert_eq!(body["device_name"], "Bookeeper Admin su PC di Anna");
    assert_eq!(body["email"], "anna@example.org");
}

#[tokio::test]
async fn create_owner_without_a_code_or_a_keychain_is_refused() {
    let (base, _) = mock(vec![("POST /api/v1/setup", 201, auth("owner", "Anna"))]).await;
    let dir = tempfile::tempdir().unwrap();
    let (mut s, _) = state(&dir);
    let id = server(&s, Some(&base));
    let e = cmd::create_owner_impl(&s, id.clone(), owner_form())
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::SetupCodeInvalid);
    s.keychain_ok = false;
    let e = cmd::create_owner_impl(&s, id, owner_form())
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::KeychainUnavailable);
}

#[tokio::test]
async fn api_login_then_logout() {
    let (base, seen) = mock(vec![
        (
            "POST /api/v1/auth/libraries",
            200,
            json!({"libraries": [{"id": "lib1", "name": "Libreria Rossi"}]}),
        ),
        ("POST /api/v1/auth/login", 200, auth("admin", "Bruno")),
        ("POST /api/v1/auth/logout", 204, Value::Null),
    ])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (s, secrets) = state(&dir);
    let id = server(&s, Some(&base));

    let libs =
        cmd::api_libraries_impl(&s, id.clone(), "b@example.org".into(), "pw-pw-pw-pw".into())
            .await
            .unwrap();
    assert_eq!(libs.len(), 1);
    assert!(secrets.accounts().is_empty());

    let acct = cmd::api_login_impl(
        &s,
        id.clone(),
        "b@example.org".into(),
        "pw-pw-pw-pw".into(),
        Some("lib1".into()),
    )
    .await
    .unwrap();
    assert_eq!(acct.role, Role::Admin);
    assert_eq!(acct.library_name, "Libreria Rossi");
    assert_eq!(secrets.accounts().len(), 2);
    assert!(s.store.get(&id).unwrap().account_meta.is_some());

    cmd::api_logout_impl(&s, id.clone()).await.unwrap();
    assert!(secrets.accounts().is_empty());
    let r = s.store.get(&id).unwrap();
    assert!(r.account.is_none() && r.account_meta.is_none());
    assert!(seen
        .lock()
        .unwrap()
        .iter()
        .any(|(k, _)| k == "POST /api/v1/auth/logout"));
}

#[tokio::test]
async fn api_pair_saves_the_account() {
    let (base, seen) = mock(vec![(
        "POST /api/v1/pairing/redeem",
        200,
        auth("owner", "Anna"),
    )])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (s, secrets) = state(&dir);
    let id = server(&s, Some(&base));
    let acct = cmd::api_pair_impl(&s, id.clone(), "ABCD2345".into())
        .await
        .unwrap();
    assert_eq!(acct.display_name, "Anna");
    assert_eq!(secrets.accounts().len(), 2);
    assert_eq!(seen.lock().unwrap()[0].1["code"], "ABCD2345");
}

#[tokio::test]
async fn invite_create_builds_the_pair_link() {
    let (base, seen) = mock(vec![
        ("POST /api/v1/auth/login", 200, auth("owner", "Anna")),
        (
            "POST /api/v1/invites",
            201,
            json!({"id": "i1", "code": "QWER5678", "role": "member", "expires_at": 1_800_000_000}),
        ),
        (
            "GET /api/v1/invites",
            200,
            json!({"items": [{"id": "i1", "role": "member", "created_by": {"id": "u1", "display_name": "Anna"}, "created_at": 1_799_000_000, "expires_at": 1_800_000_000}]}),
        ),
        ("DELETE /api/v1/invites/i1", 204, Value::Null),
    ])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = state(&dir);
    let id = server(&s, Some(&format!("{base}/")));
    cmd::api_login_impl(
        &s,
        id.clone(),
        "a@example.org".into(),
        "pw-pw-pw-pw".into(),
        None,
    )
    .await
    .unwrap();

    let made = cmd::invite_create_impl(&s, id.clone(), InviteRole::Member, 5)
        .await
        .unwrap();
    assert_eq!(made.link, format!("{base}/#/pair?code=QWER5678"));
    assert_eq!(made.code, "QWER5678");
    assert_eq!(made.role, InviteRole::Member);
    assert_eq!(made.expires_at, "2027-01-15T08:00:00Z");
    let sent = seen
        .lock()
        .unwrap()
        .iter()
        .find(|(k, _)| k == "POST /api/v1/invites")
        .unwrap()
        .1
        .clone();
    assert_eq!(sent, json!({"role": "member", "expires_in_days": 5}));

    let list = cmd::invites_list_impl(&s, id.clone()).await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].created_by, "Anna");
    cmd::invite_revoke_impl(&s, id.clone(), "i1".into())
        .await
        .unwrap();

    let kinds: Vec<JournalKind> = s
        .store
        .get(&id)
        .unwrap()
        .journal
        .iter()
        .map(|j| j.kind)
        .collect();
    assert_eq!(
        kinds,
        vec![JournalKind::InviteRevoked, JournalKind::InviteCreated]
    );

    for days in [0, 31] {
        let e = cmd::invite_create_impl(&s, id.clone(), InviteRole::Guest, days)
            .await
            .unwrap_err();
        assert_eq!(e.code(), ErrorCode::InvalidInput);
    }
}

#[tokio::test]
async fn people_commands_need_an_account() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = state(&dir);
    let id = server(&s, Some("http://127.0.0.1:1"));
    let expired = ErrorCode::ApiSessionExpired;
    assert_eq!(
        cmd::people_list_impl(&s, id.clone())
            .await
            .unwrap_err()
            .code(),
        expired
    );
    assert_eq!(
        cmd::invites_list_impl(&s, id.clone())
            .await
            .unwrap_err()
            .code(),
        expired
    );
    assert_eq!(
        cmd::invite_create_impl(&s, id.clone(), InviteRole::Guest, 7)
            .await
            .unwrap_err()
            .code(),
        expired
    );
    assert_eq!(
        cmd::invite_revoke_impl(&s, id.clone(), "x".into())
            .await
            .unwrap_err()
            .code(),
        expired
    );
    assert_eq!(
        cmd::person_set_role_impl(&s, id.clone(), "u".into(), InviteRole::Guest)
            .await
            .unwrap_err()
            .code(),
        expired
    );
    assert_eq!(
        cmd::person_remove_impl(&s, id.clone(), "u".into())
            .await
            .unwrap_err()
            .code(),
        expired
    );
    assert_eq!(
        cmd::person_make_owner_impl(&s, id.clone(), "u".into())
            .await
            .unwrap_err()
            .code(),
        expired
    );
    // the statistics are simply absent
    assert_eq!(cmd::source_stats_impl(&s, id).await.unwrap(), None);
    let e = cmd::people_list_impl(&s, "nope".into()).await.unwrap_err();
    assert_eq!(e.code(), ErrorCode::NotFound);
}

#[tokio::test]
async fn people_and_stats_map_what_the_server_answers() {
    let (base, _) = mock(vec![
        ("POST /api/v1/auth/login", 200, auth("owner", "Anna")),
        (
            "GET /api/v1/users",
            200,
            json!({"items": [
                {"id": "u1", "display_name": "Anna", "role": "owner", "is_me": true, "created_at": 1, "devices": 2, "email": "anna@example.org", "last_seen": 1_800_000_000},
                {"id": "u2", "display_name": "Bruno", "role": "guest", "is_me": false, "created_at": 2, "devices": 0, "email": null, "last_seen": null}
            ]}),
        ),
        (
            "GET /api/v1/lookup/stats",
            200,
            json!({"since": 1, "providers": [
                {"id": "google", "configured": true, "calls": 4, "found": 3, "empty": 0, "failed": 1, "avg_ms": 120, "paused_until": null}
            ]}),
        ),
    ])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = state(&dir);
    let id = server(&s, Some(&base));
    cmd::api_login_impl(
        &s,
        id.clone(),
        "a@example.org".into(),
        "pw-pw-pw-pw".into(),
        None,
    )
    .await
    .unwrap();
    let people = cmd::people_list_impl(&s, id.clone()).await.unwrap();
    assert_eq!(people[0].devices, 2);
    assert_eq!(people[0].email.as_deref(), Some("anna@example.org"));
    assert_eq!(people[0].last_seen.as_deref(), Some("2027-01-15T08:00:00Z"));
    assert_eq!(people[1].email, None);
    assert_eq!(people[1].role, Role::Guest);
    let stats = cmd::source_stats_impl(&s, id).await.unwrap().unwrap();
    assert_eq!(
        stats,
        vec![SourceStat {
            id: "google".into(),
            configured: true,
            calls: 4,
            found: 3,
            failed: 1,
            avg_ms: Some(120),
            paused_until: None,
        }]
    );
}
