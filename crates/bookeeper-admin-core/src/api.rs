//! The server's HTTP API: sessions, people, invites and source statistics.
//!
//! The paths are always under `/api/v1`; the bodies are those of `packages/api/openapi.json`.
//! Without a session ([`Api`]) the calls are health, setup, libraries, login and redeem.
//! With one ([`Session`]) the tokens live in the keychain: at the first 401 the session
//! renews them with `/auth/refresh`, saves the new ones and tries once more.

use crate::error::{AdminError, ErrorCode};
use crate::model::{
    CreatedInvite, Invite, InviteRole, LibraryRef, OwnerForm, Person, Role, ServerId, SourceStat,
};
use crate::secrets::{account, SecretKind, Secrets};
use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex, OnceLock};
use std::time::Duration;
use time::format_description::well_known::Rfc3339;

const TIMEOUT: Duration = Duration::from_secs(20);
const PIN_DETAIL: &str = "certificato diverso da quello registrato";

/// Where the server answers. `pin` is the SHA-256 of the home certificate.
#[derive(Debug, Clone)]
pub struct Endpoint {
    pub base_url: String,
    pub pin: Option<[u8; 32]>,
}

/// The name this computer gives to the device it registers on the server.
pub fn device_name(computer: &str) -> String {
    format!("Bookeeper Admin su {}", computer.trim())
}

/// The hex fingerprint kept in the record, as 32 bytes.
pub fn parse_pin(hex_pin: &str) -> Option<[u8; 32]> {
    let bytes = hex::decode(hex_pin.trim().replace(':', "")).ok()?;
    bytes.try_into().ok()
}

/// A Unix time in seconds as ISO 8601 UTC.
pub fn iso_from_unix(secs: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(secs)
        .ok()
        .and_then(|t| t.format(&Rfc3339).ok())
        .unwrap_or_default()
}

// ---------------------------------------------------------------- the answers

/// The tokens of a session. The `Debug` never shows them.
#[derive(Clone, Deserialize)]
pub struct Tokens {
    pub device_id: String,
    pub access_token: String,
    pub refresh_token: String,
    #[serde(default)]
    pub expires_in: i64,
}

impl std::fmt::Debug for Tokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tokens")
            .field("device_id", &self.device_id)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct UserOut {
    pub id: String,
    pub display_name: String,
    pub role: Role,
    #[serde(default)]
    pub email: Option<String>,
}

/// `AuthOut`: what setup, login and redeem answer.
#[derive(Debug, Clone, Deserialize)]
pub struct AuthOut {
    pub library: LibraryRef,
    pub user: UserOut,
    pub session: Tokens,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceOut {
    pub id: String,
    pub name: String,
}

/// `MeOut`.
#[derive(Debug, Clone, Deserialize)]
pub struct Me {
    pub library: LibraryRef,
    pub user: UserOut,
    pub device: DeviceOut,
}

#[derive(Deserialize)]
struct Items<T> {
    items: Vec<T>,
}

#[derive(Deserialize)]
struct PersonOut {
    id: String,
    display_name: String,
    role: Role,
    is_me: bool,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    devices: u32,
    #[serde(default)]
    last_seen: Option<i64>,
}

#[derive(Deserialize)]
struct Creator {
    display_name: String,
}

#[derive(Deserialize)]
struct InviteOut {
    id: String,
    role: Role,
    created_by: Creator,
    created_at: i64,
    expires_at: i64,
}

#[derive(Deserialize)]
struct InviteCreatedOut {
    code: String,
    role: InviteRole,
    expires_at: i64,
}

#[derive(Deserialize)]
struct ProviderStats {
    id: String,
    configured: bool,
    calls: u64,
    found: u64,
    failed: u64,
    #[serde(default)]
    avg_ms: u64,
    #[serde(default)]
    paused_until: Option<i64>,
}

#[derive(Deserialize)]
struct LookupStats {
    providers: Vec<ProviderStats>,
}

#[derive(Deserialize)]
struct HealthOut {
    version: String,
}

#[derive(Deserialize)]
struct SetupStatus {
    needs_setup: bool,
    code_required: bool,
}

#[derive(Deserialize)]
struct LibrariesOut {
    libraries: Vec<LibraryRef>,
}

#[derive(Deserialize)]
struct RefreshOut {
    session: Tokens,
}

#[derive(Deserialize)]
struct ErrorBody {
    #[serde(default)]
    error_code: String,
    #[serde(default)]
    message: String,
}

// ---------------------------------------------------------------- the errors

fn unreachable(detail: impl Into<String>) -> AdminError {
    AdminError::new(ErrorCode::ApiUnreachable, Some(detail.into()))
}

fn transport_error(e: reqwest::Error, pinned: bool) -> AdminError {
    // A different certificate fails the handshake: look for it down the chain.
    if pinned {
        let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(&e);
        while let Some(c) = cause {
            if c.to_string().to_lowercase().contains("certificate") {
                return unreachable(PIN_DETAIL);
            }
            cause = c.source();
        }
    }
    if e.is_timeout() {
        return unreachable("timeout");
    }
    // The URL can carry nothing secret, but keep the text short and clean.
    unreachable(e.without_url().to_string())
}

/// How a refused answer is told to the page.
fn status_error(status: StatusCode, body: &[u8]) -> AdminError {
    let parsed: ErrorBody = serde_json::from_slice(body).unwrap_or(ErrorBody {
        error_code: String::new(),
        message: String::new(),
    });
    let detail = if parsed.message.is_empty() {
        None
    } else {
        Some(parsed.message.clone())
    };
    let code = parsed.error_code.as_str();
    match status {
        StatusCode::UNAUTHORIZED => AdminError::new(ErrorCode::ApiAuth, detail),
        StatusCode::FORBIDDEN if code == "setup_code_invalid" => {
            AdminError::new(ErrorCode::SetupCodeInvalid, detail)
        }
        StatusCode::FORBIDDEN => AdminError::new(ErrorCode::ApiForbidden, detail),
        StatusCode::CONFLICT if code == "setup_closed" => {
            AdminError::new(ErrorCode::SetupClosed, detail)
        }
        StatusCode::TOO_MANY_REQUESTS => AdminError::new(ErrorCode::RateLimited, detail),
        StatusCode::NOT_FOUND => AdminError::new(ErrorCode::NotFound, detail),
        s if s.is_server_error() => {
            unreachable(detail.unwrap_or_else(|| format!("{}", s.as_u16())))
        }
        _ => AdminError::new(
            ErrorCode::InvalidInput,
            Some(detail.unwrap_or_else(|| code.to_string())).filter(|d| !d.is_empty()),
        ),
    }
}

// ---------------------------------------------------------------- without a session

/// The server's API, without a session.
#[derive(Debug, Clone)]
pub struct Api {
    client: reqwest::Client,
    base: String,
    pinned: bool,
}

impl Api {
    pub fn new(ep: Endpoint) -> Result<Api, AdminError> {
        let mut b = reqwest::Client::builder().timeout(TIMEOUT);
        if let Some(pin) = ep.pin {
            b = b.use_preconfigured_tls((*bookeeper_net::tls::pinned_client_config(pin)).clone());
        }
        let client = b
            .build()
            .map_err(|e| AdminError::io(format!("http client: {e}")))?;
        Ok(Api {
            client,
            base: ep.base_url.trim_end_matches('/').to_string(),
            pinned: ep.pin.is_some(),
        })
    }

    /// The address the API was built on, without a trailing slash.
    pub fn base_url(&self) -> &str {
        &self.base
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/v1{path}", self.base)
    }

    /// Sends one request; the body of a successful answer, or the error it maps to.
    async fn send(
        &self,
        method: Method,
        path: &str,
        bearer: Option<&str>,
        body: Option<&Value>,
    ) -> Result<(StatusCode, Vec<u8>), AdminError> {
        let mut req = self.client.request(method, self.url(path));
        if let Some(t) = bearer {
            req = req.bearer_auth(t);
        }
        if let Some(b) = body {
            req = req.json(b);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| transport_error(e, self.pinned))?;
        let status = resp.status();
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| transport_error(e, self.pinned))?;
        Ok((status, bytes.to_vec()))
    }

    async fn call<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<T, AdminError> {
        let (status, bytes) = self.send(method, path, None, body.as_ref()).await?;
        if !status.is_success() {
            return Err(status_error(status, &bytes));
        }
        serde_json::from_slice(&bytes).map_err(|e| unreachable(format!("unexpected answer: {e}")))
    }

    /// The server's version.
    pub async fn health(&self) -> Result<String, AdminError> {
        let h: HealthOut = self.call(Method::GET, "/health", None).await?;
        Ok(h.version)
    }

    /// `(needs_setup, code_required)`.
    pub async fn setup_status(&self) -> Result<(bool, bool), AdminError> {
        let s: SetupStatus = self.call(Method::GET, "/setup", None).await?;
        Ok((s.needs_setup, s.code_required))
    }

    /// Creates the library and its owner.
    pub async fn setup(
        &self,
        form: &OwnerForm,
        setup_code: &str,
        device_name: &str,
    ) -> Result<AuthOut, AdminError> {
        self.call(
            Method::POST,
            "/setup",
            Some(json!({
                "library_name": form.library_name,
                "display_name": form.display_name,
                "email": form.email,
                "password": form.password,
                "setup_code": setup_code,
                "device_name": device_name,
                "device_kind": "desktop",
            })),
        )
        .await
    }

    /// The libraries this email and password can open.
    pub async fn libraries(
        &self,
        email: &str,
        password: &str,
    ) -> Result<Vec<LibraryRef>, AdminError> {
        let out: LibrariesOut = self
            .call(
                Method::POST,
                "/auth/libraries",
                Some(json!({ "email": email, "password": password })),
            )
            .await?;
        Ok(out.libraries)
    }

    pub async fn login(
        &self,
        email: &str,
        password: &str,
        library_id: Option<&str>,
        device_name: &str,
    ) -> Result<AuthOut, AdminError> {
        self.call(
            Method::POST,
            "/auth/login",
            Some(json!({
                "email": email,
                "password": password,
                "library_id": library_id,
                "device_name": device_name,
                "device_kind": "desktop",
            })),
        )
        .await
    }

    /// Trades a device code for a session.
    pub async fn redeem(&self, code: &str, device_name: &str) -> Result<AuthOut, AdminError> {
        self.call(
            Method::POST,
            "/pairing/redeem",
            Some(json!({
                "code": code.trim(),
                "device_name": device_name,
                "device_kind": "desktop",
            })),
        )
        .await
    }
}

// ---------------------------------------------------------------- with a session

/// Saves the two tokens of a session in the keychain of the server.
pub fn save_tokens(s: &dyn Secrets, id: &ServerId, t: &Tokens) -> Result<(), AdminError> {
    s.set(&account(id, SecretKind::Access), &t.access_token)?;
    s.set(&account(id, SecretKind::Refresh), &t.refresh_token)
}

/// Removes the two tokens of a server.
pub fn forget_tokens(s: &dyn Secrets, id: &ServerId) -> Result<(), AdminError> {
    let a = s.delete(&account(id, SecretKind::Access));
    let r = s.delete(&account(id, SecretKind::Refresh));
    a.and(r)
}

/// One renewal at a time per server: the refresh token rotates, and showing
/// the old one again would get the device revoked.
fn refresh_lock(id: &str) -> Arc<tokio::sync::Mutex<()>> {
    static LOCKS: OnceLock<StdMutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> =
        OnceLock::new();
    let mut map = LOCKS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    map.entry(id.to_string()).or_default().clone()
}

/// The calls that need a signed-in person.
pub struct Session<'a> {
    api: &'a Api,
    secrets: &'a dyn Secrets,
    id: &'a ServerId,
}

fn expired() -> AdminError {
    AdminError::new(ErrorCode::ApiSessionExpired, None)
}

impl<'a> Session<'a> {
    pub fn new(api: &'a Api, secrets: &'a dyn Secrets, id: &'a ServerId) -> Self {
        Session { api, secrets, id }
    }

    fn token(&self, kind: SecretKind) -> Result<Option<String>, AdminError> {
        Ok(self
            .secrets
            .get(&account(self.id, kind))?
            .map(|v| v.to_string()))
    }

    /// Asks `/auth/refresh` for new tokens and saves them.
    /// `stale` is the access token that was just refused: if another call has
    /// already renewed the tokens, the new access token is used as it is.
    async fn refresh(&self, stale: Option<&str>) -> Result<String, AdminError> {
        let lock = refresh_lock(self.id);
        let _guard = lock.lock().await;
        if let (Some(stale), Some(now)) = (stale, self.token(SecretKind::Access)?) {
            if now != stale {
                return Ok(now);
            }
        }
        let Some(refresh) = self.token(SecretKind::Refresh)? else {
            return Err(expired());
        };
        let out: Result<RefreshOut, AdminError> = self
            .api
            .call(
                Method::POST,
                "/auth/refresh",
                Some(json!({ "refresh_token": refresh })),
            )
            .await;
        match out {
            Ok(r) => {
                save_tokens(self.secrets, self.id, &r.session)?;
                Ok(r.session.access_token)
            }
            Err(e) if matches!(e.code(), ErrorCode::ApiAuth | ErrorCode::ApiForbidden) => {
                Err(expired())
            }
            Err(e) => Err(e),
        }
    }

    async fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Vec<u8>, AdminError> {
        let access = match self.token(SecretKind::Access)? {
            Some(t) => t,
            None => self.refresh(None).await?,
        };
        let (mut status, mut bytes) = self
            .api
            .send(method.clone(), path, Some(&access), body.as_ref())
            .await?;
        if status == StatusCode::UNAUTHORIZED {
            let fresh = self.refresh(Some(&access)).await?;
            (status, bytes) = self
                .api
                .send(method, path, Some(&fresh), body.as_ref())
                .await?;
            if status == StatusCode::UNAUTHORIZED {
                return Err(expired());
            }
        }
        if !status.is_success() {
            return Err(status_error(status, &bytes));
        }
        Ok(bytes)
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, AdminError> {
        let bytes = self.request(Method::GET, path, None).await?;
        serde_json::from_slice(&bytes).map_err(|e| unreachable(format!("unexpected answer: {e}")))
    }

    pub async fn me(&self) -> Result<Me, AdminError> {
        self.get("/me").await
    }

    pub async fn users(&self) -> Result<Vec<Person>, AdminError> {
        let list: Items<PersonOut> = self.get("/users").await?;
        Ok(list
            .items
            .into_iter()
            .map(|p| Person {
                id: p.id,
                display_name: p.display_name,
                role: p.role,
                is_me: p.is_me,
                email: p.email.filter(|e| !e.is_empty()),
                devices: p.devices,
                last_seen: p.last_seen.map(iso_from_unix),
            })
            .collect())
    }

    /// Changes the role of a person.
    pub async fn update_user(&self, user_id: &str, role: InviteRole) -> Result<(), AdminError> {
        self.request(
            Method::PATCH,
            &format!("/users/{}", enc(user_id)),
            Some(json!({ "role": role })),
        )
        .await
        .map(|_| ())
    }

    pub async fn remove_user(&self, user_id: &str) -> Result<(), AdminError> {
        self.request(Method::DELETE, &format!("/users/{}", enc(user_id)), None)
            .await
            .map(|_| ())
    }

    /// Hands the library over to another person.
    pub async fn transfer_owner(&self, user_id: &str) -> Result<(), AdminError> {
        self.request(
            Method::POST,
            &format!("/users/{}/owner", enc(user_id)),
            None,
        )
        .await
        .map(|_| ())
    }

    pub async fn invites(&self) -> Result<Vec<Invite>, AdminError> {
        let list: Items<InviteOut> = self.get("/invites").await?;
        Ok(list
            .items
            .into_iter()
            .map(|i| Invite {
                id: i.id,
                role: i.role,
                created_by: i.created_by.display_name,
                created_at: iso_from_unix(i.created_at),
                expires_at: iso_from_unix(i.expires_at),
            })
            .collect())
    }

    /// A new invite; the link opens the pairing page of the library at `<base>`.
    pub async fn create_invite(
        &self,
        role: InviteRole,
        expires_in_days: u32,
    ) -> Result<CreatedInvite, AdminError> {
        let bytes = self
            .request(
                Method::POST,
                "/invites",
                Some(json!({ "role": role, "expires_in_days": expires_in_days })),
            )
            .await?;
        let out: InviteCreatedOut = serde_json::from_slice(&bytes)
            .map_err(|e| unreachable(format!("unexpected answer: {e}")))?;
        Ok(CreatedInvite {
            link: pair_link(self.api.base_url(), &out.code),
            code: out.code,
            role: out.role,
            expires_at: iso_from_unix(out.expires_at),
        })
    }

    pub async fn revoke_invite(&self, invite_id: &str) -> Result<(), AdminError> {
        self.request(
            Method::DELETE,
            &format!("/invites/{}", enc(invite_id)),
            None,
        )
        .await
        .map(|_| ())
    }

    pub async fn lookup_stats(&self) -> Result<Vec<SourceStat>, AdminError> {
        let s: LookupStats = self.get("/lookup/stats").await?;
        Ok(s.providers
            .into_iter()
            .map(|p| SourceStat {
                id: p.id,
                configured: p.configured,
                calls: p.calls,
                found: p.found,
                failed: p.failed,
                avg_ms: (p.calls > 0).then_some(p.avg_ms),
                paused_until: p.paused_until.map(iso_from_unix),
            })
            .collect())
    }

    /// Signs out: the device of Admin is revoked when the server lets it, then the
    /// tokens are deleted whatever the server said.
    pub async fn logout(&self) -> Result<(), AdminError> {
        let _ = self.request(Method::POST, "/auth/logout", None).await;
        forget_tokens(self.secrets, self.id)
    }
}

/// `<public_url>/#/pair?code=<code>`, as the desktop app spells it.
pub fn pair_link(public_url: &str, code: &str) -> String {
    format!(
        "{}/#/pair?code={}",
        public_url.trim_end_matches('/'),
        url::form_urlencoded::byte_serialize(code.as_bytes()).collect::<String>()
    )
}

/// An id as one path segment.
fn enc(segment: &str) -> String {
    url::form_urlencoded::byte_serialize(segment.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}
