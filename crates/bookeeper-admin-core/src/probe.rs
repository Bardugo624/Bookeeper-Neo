//! The status probe: gathers the facts, computes, saves and emits.
//!
//! Every step has its own timeout (5 s for the network, 10 s for SSH). A fact that does not
//! arrive stays `None`: the probe never fails because of one fact.

use crate::api::{self, Api, Endpoint, Session};
use crate::docker::{command_failed, health_via, Compose};
use crate::error::ErrorCode;
use crate::host::{Cmd, Host, HostKind};
use crate::install::Timeouts;
use crate::logs;
use crate::model::*;
use crate::net::Net;
use crate::progress::Sink;
use crate::release::{self, is_newer};
use crate::secrets::Secrets;
use crate::status::{compute, Probe, Reach, SshFact};
use crate::store::Store;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

const NET_TIMEOUT: Duration = Duration::from_secs(5);
const SSH_TIMEOUT: Duration = Duration::from_secs(10);
/// The Google key is tested at most this often.
const GOOGLE_EVERY: i64 = 30 * 60;
const LATEST_EVERY: Duration = Duration::from_secs(60 * 60);
/// A failed look at the release waits less before the next one.
const LATEST_RETRY: Duration = Duration::from_secs(5 * 60);
const DAY: i64 = 86_400;

/// (channel, when it was asked, the version, whether the answer came).
type LatestSeen = (Channel, Instant, Option<String>, bool);

/// What the probe remembers between two checks, in memory.
#[derive(Default)]
pub struct ProbeCache {
    latest: Mutex<Vec<LatestSeen>>,
}

impl ProbeCache {
    pub fn new() -> Self {
        Self::default()
    }
}

/// What a check needs: the fields of `InstallCtx`, with a host that may be missing.
pub struct ProbeCtx<'a> {
    /// `None` when the VPS cannot be reached.
    pub host: Option<&'a dyn Host>,
    /// Why there is no host: `ssh_auth_refused` and `ssh_host_key_changed` have their own state.
    pub connect_error: Option<ErrorCode>,
    pub net: &'a dyn Net,
    pub sink: &'a dyn Sink,
    pub store: &'a Store,
    pub secrets: &'a dyn Secrets,
    pub base: &'a str,
    pub pubkey: Option<&'a str>,
    pub id: ServerId,
    /// At home: the folder of the server (`<data>/servers/<id>`).
    pub local_dir: Option<PathBuf>,
    pub timeouts: Timeouts,
    /// The operation that runs now, from the `OpGuard`.
    pub running_op: Option<OpKind>,
    pub cache: &'a ProbeCache,
    /// Called with the snapshot that was saved: the page gets `admin://status`.
    pub on_status: Option<&'a (dyn Fn(&StatusEvent) + Send + Sync)>,
}

async fn within<T>(
    d: Duration,
    f: impl Future<Output = Result<T, crate::error::AdminError>>,
) -> Option<T> {
    tokio::time::timeout(d, f).await.ok()?.ok()
}

fn parse_time(t: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(t, &Rfc3339).ok()
}

fn age_secs(t: &str, now: &str) -> Option<i64> {
    Some((parse_time(now)? - parse_time(t)?).whole_seconds())
}

enum Container {
    Running(Option<String>),
    Stopped,
    DockerOff,
    /// The connection itself failed (a cached SSH session to a machine that went away).
    Down(ErrorCode),
    Unknown,
}

async fn container(host: &dyn Host, layout: &Layout) -> Container {
    let c = Compose { layout };
    let ps = match host
        .run(&c.cmd(&["ps", "-q", &layout.service]).timeout(SSH_TIMEOUT))
        .await
    {
        Ok(o) => o,
        Err(e) => return Container::Down(e.code()),
    };
    if !ps.success() {
        return if command_failed(&ps).code() == ErrorCode::DockerOff {
            Container::DockerOff
        } else {
            Container::Unknown
        };
    }
    let Some(id) = ps.stdout.lines().map(str::trim).find(|l| !l.is_empty()) else {
        return Container::Stopped;
    };
    let inspect = Cmd::new("docker")
        .args(&[
            "inspect",
            "-f",
            "{{.State.Running}} {{.State.StartedAt}}",
            id,
        ])
        .sudo(layout.sudo)
        .timeout(SSH_TIMEOUT);
    let out = match host.run(&inspect).await {
        Ok(o) if o.success() => o,
        _ => return Container::Running(None),
    };
    let text = out.stdout.trim();
    let (running, since) = match text.split_once(' ') {
        Some(("true", rest)) => (true, rest),
        Some(("false", rest)) => (false, rest),
        _ => (true, text),
    };
    if !running {
        return Container::Stopped;
    }
    Container::Running(Some(since.to_string()).filter(|s| !s.is_empty()))
}

/// The host and port to ask for the certificate.
fn cert_target(rec: &ServerRecord) -> Option<(String, u16)> {
    let from_url = |u: &str| {
        let url = url::Url::parse(u).ok()?;
        Some((
            url.host_str()?.to_string(),
            url.port_or_known_default().unwrap_or(443),
        ))
    };
    match &rec.address {
        Some(AddressChoice::Caddy { domain, .. }) => Some((domain.clone(), 443)),
        Some(AddressChoice::External { public_url }) => from_url(public_url),
        Some(AddressChoice::Home { .. }) => None,
        None if rec.place == Place::Vps => rec.public_url.as_deref().and_then(from_url),
        None => None,
    }
}

fn address_of(rec: &ServerRecord) -> Option<String> {
    match &rec.address {
        Some(AddressChoice::Home { lan_ip, port }) => Some(format!("{lan_ip}:{port}")),
        _ => rec.public_url.clone(),
    }
}

/// `df -Pk`: (free, total) in bytes.
fn parse_df(out: &str) -> Option<(u64, u64)> {
    let line = out.lines().rfind(|l| !l.trim().is_empty())?;
    let f: Vec<&str> = line.split_whitespace().collect();
    if f.len() < 4 {
        return None;
    }
    let total: u64 = f[1].parse().ok()?;
    let free: u64 = f[3].parse().ok()?;
    Some((free.checked_mul(1024)?, total.checked_mul(1024)?))
}

fn local_disk(path: &std::path::Path) -> Option<(u64, u64)> {
    let mut at = path.to_path_buf();
    while !at.exists() {
        if !at.pop() {
            return None;
        }
    }
    let at = at.canonicalize().ok()?;
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .filter(|d| at.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| (d.available_space(), d.total_space()))
}

fn google_from_line(out: &str) -> Option<GoogleState> {
    let word = serde_json::from_str::<serde_json::Value>(out.trim())
        .ok()
        .and_then(|v| v.get("status").and_then(|s| s.as_str()).map(str::to_string))
        .unwrap_or_else(|| out.trim().to_string());
    match word.as_str() {
        "ok" => Some(GoogleState::Active),
        "invalid_key" => Some(GoogleState::Invalid),
        "quota" => Some(GoogleState::Quota),
        "not_configured" => Some(GoogleState::None),
        _ => None,
    }
}

async fn latest(ctx: &ProbeCtx<'_>, channel: Channel) -> Option<String> {
    {
        let cache = ctx.cache.latest.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((_, at, v, ok)) = cache.iter().find(|(c, ..)| *c == channel) {
            let ttl = if *ok { LATEST_EVERY } else { LATEST_RETRY };
            if at.elapsed() < ttl {
                return v.clone();
            }
        }
    }
    let got = within(
        NET_TIMEOUT * 2,
        release::fetch_latest(ctx.net, ctx.base, channel, ctx.pubkey),
    )
    .await;
    let (version, ok) = match got {
        Some(m) => (Some(m.version), true),
        None => (None, false),
    };
    let mut cache = ctx.cache.latest.lock().unwrap_or_else(|p| p.into_inner());
    cache.retain(|(c, ..)| *c != channel);
    cache.push((channel, Instant::now(), version.clone(), ok));
    version
}

/// Whether the version changed without Admin having done it: Admin's own updates, its
/// rollbacks and the operation that was cut leave a trace of their own.
fn is_outside_update(
    rec: &ServerRecord,
    prev: Option<&str>,
    prev_check: Option<&str>,
    version: &str,
    running: bool,
) -> bool {
    let Some(prev) = prev else { return false };
    if running || prev == version || rec.operation.is_some() {
        return false;
    }
    // An Admin entry (done, undone or failed) newer than the last check explains the change.
    let parse = |s: &str| OffsetDateTime::parse(s, &Rfc3339).ok();
    match prev_check.and_then(parse) {
        Some(t) => {
            if rec
                .history
                .iter()
                .any(|h| h.result != HistoryResult::External && parse(&h.at).is_none_or(|a| a > t))
            {
                return false;
            }
        }
        None => return false,
    }
    !rec.history.first().is_some_and(|h| {
        h.to == version
            || (h.result == HistoryResult::RolledBack && h.from.as_deref() == Some(version))
    })
}

/// Gathers the facts of a server, computes its state, saves it in the record and emits it.
pub async fn probe(ctx: &ProbeCtx<'_>) -> StatusSnapshot {
    let now = now_iso();
    let Some(rec) = ctx.store.get(&ctx.id) else {
        return compute(&blank(&now, ctx.running_op));
    };
    let prev = rec.status.as_ref().map(|s| s.facts.clone());
    let mut p = blank(&now, ctx.running_op);
    p.install_half = rec.install.is_some();
    p.last_answer = prev.as_ref().and_then(|f| f.last_answer.clone());
    p.address = address_of(&rec);
    let is_vps = rec.place == Place::Vps;

    // ---- Reach ----
    let mut container_state = Container::Unknown;
    match ctx.host {
        None if is_vps => {
            p.reach = match ctx.connect_error {
                Some(ErrorCode::SshAuthRefused) => Reach::KeyRefused,
                Some(ErrorCode::SshHostKeyChanged) => Reach::HostKeyChanged,
                _ => Reach::VpsDown,
            };
            if p.reach == Reach::KeyRefused {
                p.ssh = Some(SshFact::Refused);
            }
        }
        None => p.reach = Reach::VpsDown,
        Some(host) => {
            if is_vps {
                p.ssh = Some(SshFact::ThisKey);
            }
            if host.kind() == HostKind::Local {
                let sudo = rec.layout.as_ref().is_some_and(|l| l.sudo);
                let v = Cmd::new("docker")
                    .args(&["version", "--format", "{{.Server.Version}}"])
                    .sudo(sudo)
                    .timeout(SSH_TIMEOUT);
                match tokio::time::timeout(SSH_TIMEOUT, host.run(&v)).await {
                    Ok(Ok(out)) if !out.success() => p.reach = Reach::DockerOff,
                    _ => {}
                }
            }
            if p.reach == Reach::Ok {
                if let Some(layout) = &rec.layout {
                    container_state = tokio::time::timeout(SSH_TIMEOUT, container(host, layout))
                        .await
                        .unwrap_or(Container::Unknown);
                    match &container_state {
                        Container::DockerOff => p.reach = Reach::DockerOff,
                        Container::Down(code) if is_vps => {
                            p.reach = match code {
                                ErrorCode::SshAuthRefused => Reach::KeyRefused,
                                ErrorCode::SshHostKeyChanged => Reach::HostKeyChanged,
                                _ => Reach::VpsDown,
                            };
                            if p.reach == Reach::KeyRefused {
                                p.ssh = Some(SshFact::Refused);
                            }
                        }
                        Container::Running(since) => p.running_since = since.clone(),
                        _ => {}
                    }
                }
            }
        }
    }

    // ---- Health: from outside, then (on a VPS) from the loopback ----
    let pin = rec.tls_pin.as_deref().and_then(api::parse_pin);
    let mut asked = false;
    let mut version: Option<String> = None;
    if let Some(url) = rec.public_url.as_deref() {
        asked = true;
        version = within(NET_TIMEOUT, ctx.net.health(url, pin)).await;
    }
    if version.is_none() && is_vps {
        if let (Some(host), Some(layout)) = (ctx.host, rec.layout.as_ref()) {
            if p.reach == Reach::Ok {
                asked = true;
                version = within(SSH_TIMEOUT, health_via(host, ctx.net, layout, None, pin)).await;
            }
        }
    }
    if version.is_some() {
        p.last_answer = Some(now.clone());
    } else if p.reach == Reach::Ok
        && (matches!(container_state, Container::Stopped) || asked && ctx.host.is_some())
    {
        p.reach = Reach::ServerStopped;
    }
    p.version = version.clone();

    // ---- The certificate ----
    if let Some((domain, port)) = cert_target(&rec) {
        if let Some(info) = within(NET_TIMEOUT, ctx.net.cert(&domain, port)).await {
            p.cert_not_after = Some(info.not_after);
        }
    }
    if let Some(layout) = &rec.layout {
        p.cert_managed_by_admin = layout.caddy_service.is_some()
            && matches!(rec.address, Some(AddressChoice::Caddy { .. }));
        if let (Some(host), Some(_)) = (ctx.host, &layout.caddy_service) {
            if let Some(raw) = within(SSH_TIMEOUT, logs::fetch_caddy_raw(host, layout)).await {
                let error = logs::last_acme_error(&raw, layout);
                p.cert_renew_error = error.is_some();
                p.cert_reason = error.as_deref().map(cert_reason_of).map(String::from);
            }
        }
    }

    // ---- Google, at most once in 30 minutes ----
    let cached = rec.google.clone();
    p.google = cached.as_ref().map_or(GoogleState::Unknown, |g| g.state);
    let mut google_update: Option<GoogleCache> = None;
    let fresh = cached
        .as_ref()
        .and_then(|g| age_secs(&g.checked_at, &now))
        .is_some_and(|age| (0..GOOGLE_EVERY).contains(&age));
    if !fresh && p.reach == Reach::Ok {
        if let (Some(host), Some(layout)) = (ctx.host, &rec.layout) {
            let cmd = Compose { layout }
                .cmd(&[
                    "exec",
                    "-T",
                    &layout.service,
                    "bookeeper-server",
                    "check-source",
                    "google",
                ])
                .timeout(SSH_TIMEOUT);
            let state = match tokio::time::timeout(SSH_TIMEOUT, host.run(&cmd)).await {
                Ok(Ok(out)) if out.success() => google_from_line(&out.stdout),
                _ => None,
            };
            // A check that gave no answer is remembered too: it is not asked again for 30 minutes.
            p.google = state.unwrap_or(GoogleState::Unknown);
            google_update = Some(GoogleCache {
                state: p.google,
                checked_at: now.clone(),
            });
        }
    }

    // ---- The disk ----
    p.disk = match (ctx.host, &rec.layout) {
        (Some(host), Some(layout)) if is_vps => {
            let cmd = Cmd::new("df")
                .args(&["-Pk", &layout.dir])
                .timeout(SSH_TIMEOUT);
            match tokio::time::timeout(SSH_TIMEOUT, host.run(&cmd)).await {
                Ok(Ok(out)) if out.success() => parse_df(&out.stdout),
                _ => None,
            }
        }
        _ if !is_vps => ctx.local_dir.as_deref().and_then(local_disk),
        _ => None,
    };

    // ---- What happened to the updates ----
    if let Some(v) = &version {
        if let Some(l) = latest(ctx, rec.channel).await {
            if is_newer(&l, v) {
                p.latest = Some(l);
            }
        }
    }
    let day_ago = |at: &str| age_secs(at, &now).is_some_and(|a| a < DAY);
    // The newest first: a later update that worked (or was seen) puts the notice away.
    p.rolled_back = rec
        .history
        .iter()
        .take_while(|h| h.result == HistoryResult::RolledBack || !is_success(h.result))
        .find(|h| h.result == HistoryResult::RolledBack)
        .filter(|h| day_ago(&h.at))
        .filter(|h| version.as_deref() != Some(h.to.as_str()))
        .map(|h| {
            (
                h.from
                    .clone()
                    .or_else(|| version.clone())
                    .unwrap_or_default(),
                h.to.clone(),
                h.at.clone(),
            )
        });
    p.rollback_failed = rec
        .operation
        .as_ref()
        .filter(|o| o.op == OpKind::Rollback)
        .map(|o| o.from.clone().or_else(|| o.to.clone()).unwrap_or_default());

    // ---- The people ----
    if version.is_some() && rec.account.is_some() {
        if let Some(url) = rec.public_url.as_deref() {
            let counts = within(NET_TIMEOUT, async {
                let api = Api::new(Endpoint {
                    base_url: url.to_string(),
                    pin,
                })?;
                let session = Session::new(&api, ctx.secrets, &ctx.id);
                let people = session.users().await?.len() as u32;
                let invites = session.invites().await.map(|i| i.len() as u32).ok();
                Ok((people, invites))
            })
            .await;
            if let Some((people, invites)) = counts {
                p.people = Some(people);
                p.pending_invites = invites;
            }
        }
    }

    // ---- Save and emit ----
    let snapshot = compute(&p);
    let outside = version
        .as_deref()
        .filter(|v| {
            is_outside_update(
                &rec,
                prev.as_ref().and_then(|f| f.version.as_deref()),
                prev.as_ref().and_then(|f| f.last_answer.as_deref()),
                v,
                ctx.running_op.is_some(),
            )
        })
        .map(|v| HistoryEntry {
            at: now.clone(),
            from: prev.as_ref().and_then(|f| f.version.clone()),
            to: v.to_string(),
            result: HistoryResult::External,
            seconds: None,
        });
    if let Some(entry) = outside {
        if let Err(e) = ctx.store.history(&ctx.id, entry) {
            tracing::warn!("the outside update was not saved: {e}");
        }
    }
    let saved = snapshot.clone();
    if let Err(e) = ctx.store.update(&ctx.id, move |r| {
        r.status = Some(saved);
        if let Some(g) = google_update {
            r.google = Some(g);
        }
    }) {
        tracing::warn!("the status was not saved: {e}");
    }
    if let Some(emit) = ctx.on_status {
        emit(&StatusEvent {
            server_id: ctx.id.clone(),
            status: snapshot.clone(),
        });
    }
    snapshot
}

/// `port 80` as a whole number: «port 8080» is another port.
fn port_80(e: &str) -> bool {
    e.match_indices("port 80")
        .any(|(at, m)| !e[at + m.len()..].starts_with(|c: char| c.is_ascii_digit()))
}

/// Why Caddy cannot renew, from the text of its last ACME error.
fn cert_reason_of(error: &str) -> &'static str {
    let e = error.to_ascii_lowercase();
    if ["nxdomain", "no such host", "dns problem"]
        .iter()
        .any(|k| e.contains(k))
    {
        "dns"
    } else if port_80(&e)
        || ["connection refused", "timeout during connect", "http-01"]
            .iter()
            .any(|k| e.contains(k))
    {
        "port80"
    } else {
        "other"
    }
}

fn is_success(r: HistoryResult) -> bool {
    matches!(r, HistoryResult::Ok | HistoryResult::External)
}

fn blank(now: &str, running_op: Option<OpKind>) -> Probe {
    Probe {
        install_half: false,
        running_op,
        reach: Reach::Ok,
        version: None,
        running_since: None,
        last_answer: None,
        rolled_back: None,
        rollback_failed: None,
        cert_not_after: None,
        cert_renew_error: false,
        cert_reason: None,
        cert_managed_by_admin: false,
        google: GoogleState::Unknown,
        disk: None,
        latest: None,
        address: None,
        people: None,
        pending_invites: None,
        ssh: None,
        now: now.to_string(),
    }
}

/// The words that stand for the fingerprint of a home certificate (`tls_pin`, hex).
pub fn pin_phrase(pin: &str) -> Option<String> {
    let bytes = api::parse_pin(pin)?;
    Some(bookeeper_net::phrase::verification_phrase(&bytes))
}

/// What «Dominio e HTTPS» shows: from the record, from the certificate the server shows from
/// outside, and from Caddy's log when there is a host to read it from.
pub async fn tls_info(net: &dyn Net, rec: &ServerRecord, host: Option<&dyn Host>) -> TlsInfo {
    let mut info = TlsInfo {
        kind: TlsKind::None,
        domain: None,
        issuer: None,
        not_after: None,
        fingerprint: None,
        phrase: None,
        managed_by: ManagedBy::External,
        email: None,
        last_renewal_error: None,
    };
    if rec.place == Place::Local || matches!(rec.address, Some(AddressChoice::Home { .. })) {
        info.kind = TlsKind::SelfSigned;
        info.managed_by = ManagedBy::Server;
        info.fingerprint = rec.tls_pin.clone();
        info.phrase = rec.tls_pin.as_deref().and_then(pin_phrase);
        return info;
    }
    if let Some(AddressChoice::Caddy { email, .. }) = &rec.address {
        info.managed_by = ManagedBy::Admin;
        info.email = email.clone().filter(|e| !e.trim().is_empty());
    }
    if let Some((domain, port)) = cert_target(rec) {
        if let Some(cert) = within(NET_TIMEOUT, net.cert(&domain, port)).await {
            info.kind = if cert.webpki_valid {
                TlsKind::Webpki
            } else {
                TlsKind::SelfSigned
            };
            info.issuer = Some(cert.issuer).filter(|i| !i.is_empty());
            info.not_after = Some(cert.not_after);
            info.fingerprint = Some(cert.sha256);
        }
        info.domain = Some(domain);
    }
    if let (Some(host), Some(layout)) = (host, rec.layout.as_ref()) {
        if info.managed_by == ManagedBy::Admin {
            if let Some(raw) = within(SSH_TIMEOUT, logs::fetch_caddy_raw(host, layout)).await {
                info.last_renewal_error = logs::last_acme_error(&raw, layout);
            }
        }
    }
    info
}
