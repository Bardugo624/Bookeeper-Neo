//! The API client, against the real server running in this process.

use bookeeper_admin_core::api::{
    device_name, forget_tokens, pair_link, save_tokens, Api, AuthOut, Endpoint, Session,
};
use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::model::{InviteRole, OwnerForm, Role};
use bookeeper_admin_core::secrets::{account, MemorySecrets, SecretKind, Secrets};
use bookeeper_server::{build_with_data, issue_setup_code, open_db, Config};
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const ID: &str = "srv000000001";
const PASSWORD: &str = "correct horse battery";

struct Srv {
    base: String,
    code: String,
    _dir: tempfile::TempDir,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Srv {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Srv {
    fn api(&self) -> Api {
        Api::new(Endpoint {
            base_url: self.base.clone(),
            pin: None,
        })
        .unwrap()
    }
}

async fn start() -> Srv {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::for_data_dir(dir.path().join("data"));
    cfg.bind = "127.0.0.1".parse().unwrap();
    cfg.port = Some(0);
    let db = open_db(&cfg.data_dir).unwrap();
    let code = issue_setup_code(&db).unwrap();
    let app = build_with_data(db, &cfg).unwrap();
    let listener = bookeeper_server::bind(&cfg).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        let _ = bookeeper_server::serve(listener, app).await;
    });
    Srv {
        base: format!("http://{addr}"),
        code,
        _dir: dir,
        task,
    }
}

fn form() -> OwnerForm {
    OwnerForm {
        library_name: "Libreria Rossi".into(),
        display_name: "Anna Rossi".into(),
        email: "anna@example.org".into(),
        password: PASSWORD.into(),
    }
}

fn dev() -> String {
    device_name("PC di Anna")
}

/// The server set up, and the owner's tokens in `secrets` under `ID`.
async fn owner(srv: &Srv, secrets: &MemorySecrets) -> AuthOut {
    let auth = srv.api().setup(&form(), &srv.code, &dev()).await.unwrap();
    save_tokens(secrets, &ID.to_string(), &auth.session).unwrap();
    auth
}

#[tokio::test]
async fn health_reads_the_version() {
    let srv = start().await;
    let v = srv.api().health().await.unwrap();
    assert!(v.chars().next().unwrap().is_ascii_digit(), "{v}");
}

#[tokio::test]
async fn setup_status_before_and_after() {
    let srv = start().await;
    assert_eq!(srv.api().setup_status().await.unwrap(), (true, true));
    owner(&srv, &MemorySecrets::new()).await;
    let (needs, _) = srv.api().setup_status().await.unwrap();
    assert!(!needs);
}

#[tokio::test]
async fn setup_with_the_code_stores_tokens_only_in_secrets() {
    let srv = start().await;
    let secrets = MemorySecrets::new();
    let auth = owner(&srv, &secrets).await;
    assert_eq!(auth.library.name, "Libreria Rossi");
    assert_eq!(auth.user.role, Role::Owner);
    assert_eq!(auth.user.display_name, "Anna Rossi");
    let id = ID.to_string();
    assert_eq!(
        secrets.accounts(),
        vec![
            account(&id, SecretKind::Access),
            account(&id, SecretKind::Refresh)
        ]
    );
    let stored = secrets.get(&account(&id, SecretKind::Access)).unwrap();
    assert_eq!(stored.unwrap().as_str(), auth.session.access_token);
    // the Debug of the answer does not show them
    let shown = format!("{auth:?}");
    assert!(!shown.contains(&auth.session.access_token));
    assert!(!shown.contains(&auth.session.refresh_token));
}

#[tokio::test]
async fn wrong_setup_code_is_reported() {
    let srv = start().await;
    let e = srv
        .api()
        .setup(&form(), "ZZZZ-ZZZZ", &dev())
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::SetupCodeInvalid);
    assert!(srv.api().setup_status().await.unwrap().0);
}

#[tokio::test]
async fn login_and_libraries() {
    let srv = start().await;
    owner(&srv, &MemorySecrets::new()).await;
    let api = srv.api();
    let libs = api.libraries("anna@example.org", PASSWORD).await.unwrap();
    assert_eq!(libs.len(), 1);
    assert_eq!(libs[0].name, "Libreria Rossi");
    let auth = api
        .login("anna@example.org", PASSWORD, Some(&libs[0].id), &dev())
        .await
        .unwrap();
    assert_eq!(auth.library.id, libs[0].id);
    assert_eq!(auth.user.role, Role::Owner);
    assert_eq!(auth.user.email.as_deref(), Some("anna@example.org"));
}

#[tokio::test]
async fn wrong_password_is_api_auth() {
    let srv = start().await;
    owner(&srv, &MemorySecrets::new()).await;
    let api = srv.api();
    let e = api
        .login("anna@example.org", "not the password", None, &dev())
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::ApiAuth);
    let e = api
        .libraries("anna@example.org", "not the password")
        .await
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::ApiAuth);
}

#[tokio::test]
async fn an_unreachable_server_is_api_unreachable() {
    let api = Api::new(Endpoint {
        base_url: "http://127.0.0.1:1".into(),
        pin: None,
    })
    .unwrap();
    assert_eq!(
        api.health().await.unwrap_err().code(),
        ErrorCode::ApiUnreachable
    );
}

/// A raw call with a bearer token, for what the client does not offer.
async fn raw(srv: &Srv, path: &str, token: Option<&str>, body: Value) -> Value {
    let mut r = reqwest::Client::new().post(format!("{}/api/v1{path}", srv.base));
    if let Some(t) = token {
        r = r.bearer_auth(t);
    }
    let resp = r.json(&body).send().await.unwrap();
    assert!(resp.status().is_success(), "{path}: {}", resp.status());
    resp.json().await.unwrap_or(Value::Null)
}

#[tokio::test]
async fn redeem_a_device_code() {
    let srv = start().await;
    let secrets = MemorySecrets::new();
    let first = owner(&srv, &secrets).await;
    let code = raw(
        &srv,
        "/pairing/codes",
        Some(&first.session.access_token),
        json!({}),
    )
    .await["code"]
        .as_str()
        .unwrap()
        .to_string();
    let second = srv.api().redeem(&code, &dev()).await.unwrap();
    assert_eq!(second.library.name, "Libreria Rossi");
    assert_eq!(second.user.id, first.user.id);
    assert_ne!(second.session.device_id, first.session.device_id);
    // a code is used once
    let e = srv.api().redeem(&code, &dev()).await.unwrap_err();
    assert!(
        matches!(
            e.code(),
            ErrorCode::ApiAuth | ErrorCode::InvalidInput | ErrorCode::NotFound
        ),
        "{e}"
    );
}

#[tokio::test]
async fn session_refreshes_after_a_bad_access_token() {
    let srv = start().await;
    let secrets = MemorySecrets::new();
    let auth = owner(&srv, &secrets).await;
    let id = ID.to_string();
    let key = account(&id, SecretKind::Access);
    secrets.set(&key, "not-a-token").unwrap();
    let api = srv.api();
    let me = Session::new(&api, &secrets, &id).me().await.unwrap();
    assert_eq!(me.user.id, auth.user.id);
    assert_eq!(me.device.id, auth.session.device_id);
    let now = secrets.get(&key).unwrap().unwrap();
    assert_ne!(now.as_str(), "not-a-token");
    // and the new refresh token was saved too
    let r = secrets.get(&account(&id, SecretKind::Refresh)).unwrap();
    assert_ne!(r.unwrap().as_str(), auth.session.refresh_token);
}

#[tokio::test]
async fn concurrent_calls_renew_the_tokens_once() {
    let srv = start().await;
    let secrets = MemorySecrets::new();
    owner(&srv, &secrets).await;
    let id = ID.to_string();
    secrets
        .set(&account(&id, SecretKind::Access), "not-a-token")
        .unwrap();
    let api = srv.api();
    let s = Session::new(&api, &secrets, &id);
    let (a, b, c) = tokio::join!(s.users(), s.invites(), s.me());
    a.unwrap();
    b.unwrap();
    c.unwrap();
    // the device is still good afterwards
    Session::new(&api, &secrets, &id).me().await.unwrap();
}

#[tokio::test]
async fn failed_refresh_is_session_expired() {
    let srv = start().await;
    let secrets = MemorySecrets::new();
    owner(&srv, &secrets).await;
    let id = ID.to_string();
    secrets
        .set(&account(&id, SecretKind::Access), "bad")
        .unwrap();
    secrets
        .set(&account(&id, SecretKind::Refresh), "bad")
        .unwrap();
    let api = srv.api();
    let e = Session::new(&api, &secrets, &id).me().await.unwrap_err();
    assert_eq!(e.code(), ErrorCode::ApiSessionExpired);
    // no tokens at all is the same
    forget_tokens(&secrets, &id).unwrap();
    let e = Session::new(&api, &secrets, &id).me().await.unwrap_err();
    assert_eq!(e.code(), ErrorCode::ApiSessionExpired);
}

#[tokio::test]
async fn invites_round_trip() {
    let srv = start().await;
    let secrets = MemorySecrets::new();
    owner(&srv, &secrets).await;
    let id = ID.to_string();
    let api = srv.api();
    let s = Session::new(&api, &secrets, &id);
    assert!(s.invites().await.unwrap().is_empty());
    let made = s.create_invite(InviteRole::Member, 3).await.unwrap();
    assert_eq!(made.role, InviteRole::Member);
    assert!(!made.code.is_empty());
    assert_eq!(made.link, pair_link(&srv.base, &made.code));
    assert!(made.link.contains("/#/pair?code="));
    assert!(made.expires_at.ends_with('Z'), "{}", made.expires_at);
    let list = s.invites().await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].role, Role::Member);
    assert_eq!(list[0].created_by, "Anna Rossi");
    s.revoke_invite(&list[0].id).await.unwrap();
    assert!(s.invites().await.unwrap().is_empty());
    let e = s.revoke_invite(&list[0].id).await.unwrap_err();
    assert_eq!(e.code(), ErrorCode::NotFound);
}

/// An admin signed in under another id, made through an invite.
async fn admin(srv: &Srv, owner_secrets: &MemorySecrets, secrets: &MemorySecrets) {
    let api = srv.api();
    let id = ID.to_string();
    let invite = Session::new(&api, owner_secrets, &id)
        .create_invite(InviteRole::Admin, 1)
        .await
        .unwrap();
    let out = raw(
        srv,
        "/pairing/redeem",
        None,
        json!({
            "code": invite.code,
            "device_name": "Telefono",
            "device_kind": "mobile",
            "display_name": "Bruno",
        }),
    )
    .await;
    let tokens = &out["session"];
    secrets
        .set(
            &account(&id, SecretKind::Access),
            tokens["access_token"].as_str().unwrap(),
        )
        .unwrap();
    secrets
        .set(
            &account(&id, SecretKind::Refresh),
            tokens["refresh_token"].as_str().unwrap(),
        )
        .unwrap();
}

#[tokio::test]
async fn an_admin_cannot_invite_an_admin() {
    let srv = start().await;
    let owner_secrets = MemorySecrets::new();
    owner(&srv, &owner_secrets).await;
    let admin_secrets = MemorySecrets::new();
    admin(&srv, &owner_secrets, &admin_secrets).await;
    let id = ID.to_string();
    let api = srv.api();
    let s = Session::new(&api, &admin_secrets, &id);
    let e = s.create_invite(InviteRole::Admin, 1).await.unwrap_err();
    assert_eq!(e.code(), ErrorCode::ApiForbidden);
    assert!(s.create_invite(InviteRole::Guest, 1).await.is_ok());
}

#[tokio::test]
async fn people_list_maps_the_fields() {
    let srv = start().await;
    let owner_secrets = MemorySecrets::new();
    let auth = owner(&srv, &owner_secrets).await;
    let admin_secrets = MemorySecrets::new();
    admin(&srv, &owner_secrets, &admin_secrets).await;
    let id = ID.to_string();
    let api = srv.api();
    let s = Session::new(&api, &owner_secrets, &id);
    let people = s.users().await.unwrap();
    assert_eq!(people.len(), 2);
    let me = people.iter().find(|p| p.is_me).unwrap();
    assert_eq!(me.id, auth.user.id);
    assert_eq!(me.role, Role::Owner);
    assert_eq!(me.email.as_deref(), Some("anna@example.org"));
    assert_eq!(me.devices, 1);
    let bruno = people.iter().find(|p| !p.is_me).unwrap();
    assert_eq!(bruno.display_name, "Bruno");
    assert_eq!(bruno.role, Role::Admin);
    assert_eq!(bruno.email, None);
    assert_eq!(bruno.devices, 1);

    // roles, ownership and removal
    s.update_user(&bruno.id, InviteRole::Member).await.unwrap();
    let after = s.users().await.unwrap();
    assert_eq!(after.iter().find(|p| !p.is_me).unwrap().role, Role::Member);
    s.transfer_owner(&bruno.id).await.unwrap();
    let after = s.users().await.unwrap();
    assert_eq!(after.iter().find(|p| p.is_me).unwrap().role, Role::Admin);
    assert_eq!(after.iter().find(|p| !p.is_me).unwrap().role, Role::Owner);
    // Anna, now an admin, cannot remove the owner
    let e = s.remove_user(&bruno.id).await.unwrap_err();
    assert_eq!(e.code(), ErrorCode::ApiForbidden);
}

#[tokio::test]
async fn removing_a_person() {
    let srv = start().await;
    let owner_secrets = MemorySecrets::new();
    owner(&srv, &owner_secrets).await;
    let admin_secrets = MemorySecrets::new();
    admin(&srv, &owner_secrets, &admin_secrets).await;
    let id = ID.to_string();
    let api = srv.api();
    let s = Session::new(&api, &owner_secrets, &id);
    let bruno = s
        .users()
        .await
        .unwrap()
        .into_iter()
        .find(|p| !p.is_me)
        .unwrap();
    s.remove_user(&bruno.id).await.unwrap();
    assert_eq!(s.users().await.unwrap().len(), 1);
}

#[tokio::test]
async fn lookup_stats_map_to_source_stats() {
    let srv = start().await;
    let secrets = MemorySecrets::new();
    owner(&srv, &secrets).await;
    let id = ID.to_string();
    let api = srv.api();
    let stats = Session::new(&api, &secrets, &id)
        .lookup_stats()
        .await
        .unwrap();
    assert!(!stats.is_empty());
    let mut ids: Vec<&str> = stats.iter().map(|s| s.id.as_str()).collect();
    ids.dedup();
    assert_eq!(ids.len(), stats.len());
    for s in &stats {
        assert_eq!(s.calls, 0);
        assert_eq!(s.avg_ms, None);
        assert_eq!(s.paused_until, None);
    }
}

#[tokio::test]
async fn logout_revokes_the_device_and_forgets_the_tokens() {
    let srv = start().await;
    let secrets = MemorySecrets::new();
    let auth = owner(&srv, &secrets).await;
    let id = ID.to_string();
    let api = srv.api();
    Session::new(&api, &secrets, &id).logout().await.unwrap();
    assert!(secrets.accounts().is_empty());
    // the old token no longer opens anything
    let resp = reqwest::Client::new()
        .get(format!("{}/api/v1/me", srv.base))
        .bearer_auth(&auth.session.access_token)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);
}

// ------------------------------------------------------------ the pinned certificate

/// A TLS server that answers every request with a health body.
async fn tls_server() -> (u16, [u8; 32], tokio::task::JoinHandle<()>) {
    use rustls::pki_types::{CertificateDer, PrivateKeyDer};
    use sha2::{Digest, Sha256};
    let ck = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
    let der = ck.cert.der().to_vec();
    let fingerprint: [u8; 32] = Sha256::digest(&der).into();
    let key = PrivateKeyDer::try_from(ck.key_pair.serialize_der()).unwrap();
    let cfg = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(vec![CertificateDer::from(der)], key)
    .unwrap();
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(cfg));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let task = tokio::spawn(async move {
        loop {
            let Ok((tcp, _)) = listener.accept().await else {
                return;
            };
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                let Ok(mut tls) = acceptor.accept(tcp).await else {
                    return;
                };
                let mut buf = vec![0u8; 4096];
                let _ = tls.read(&mut buf).await;
                let body = r#"{"status":"ok","version":"9.9.9","time":"now"}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = tls.write_all(resp.as_bytes()).await;
                let _ = tls.shutdown().await;
            });
        }
    });
    (port, fingerprint, task)
}

#[tokio::test]
async fn pinned_certificate_is_checked() {
    let (port, fingerprint, task) = tls_server().await;
    let base = format!("https://127.0.0.1:{port}");

    let good = Api::new(Endpoint {
        base_url: base.clone(),
        pin: Some(fingerprint),
    })
    .unwrap();
    assert_eq!(good.health().await.unwrap(), "9.9.9");

    let mut other = fingerprint;
    other[0] ^= 0xff;
    let bad = Api::new(Endpoint {
        base_url: base,
        pin: Some(other),
    })
    .unwrap();
    let e = bad.health().await.unwrap_err();
    assert_eq!(e.code(), ErrorCode::ApiUnreachable);
    assert_eq!(
        e.detail().as_deref(),
        Some("certificato diverso da quello registrato")
    );
    task.abort();
}
