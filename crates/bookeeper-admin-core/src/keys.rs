//! The Google Books key, and the other operations on a server that Admin owns: restart, Caddy,
//! the domain and uninstall (`CONTRATTO.md` §7, §8, §9).
//!
//! The key goes to the server only through standard input (`write_file`), never in an argument,
//! a technical line or a log.

use crate::docker::{command_failed, emit, health_via, Compose};
use crate::error::{AdminError, ErrorCode};
use crate::host::{Cmd, Host, Output};
use crate::install::{
    check_domain, public_url_of, valid_domain, validate_address, InstallCtx, VPS_DIR,
};
use crate::model::*;
use crate::progress::{run_logged, Sink};
use crate::release;
use crate::secrets::{account, forget_all, SecretKind};
use crate::templates;
use std::future::Future;
use std::time::{Duration, Instant};

const LONG: Duration = Duration::from_secs(600);
const CANDIDATE: &str = ".env.candidate";

fn not_admin_managed() -> AdminError {
    AdminError::new(ErrorCode::NotAdminManaged, None)
}

fn join(dir: &str, name: &str) -> String {
    let sep = if dir.contains('\\') { '\\' } else { '/' };
    format!("{}{sep}{name}", dir.trim_end_matches(['/', '\\']))
}

fn parent(path: &str) -> &str {
    path.rfind(['/', '\\']).map_or(".", |i| &path[..i])
}

fn record(ctx: &InstallCtx<'_>) -> Result<ServerRecord, AdminError> {
    ctx.store
        .get(&ctx.id)
        .ok_or_else(|| AdminError::new(ErrorCode::NotFound, None))
}

fn layout_of(rec: &ServerRecord) -> Result<Layout, AdminError> {
    rec.layout
        .clone()
        .ok_or_else(|| AdminError::invalid("the server is not installed"))
}

// ---------------------------------------------------------------- the key of Google

type Log<'a> = Option<(&'a dyn Sink, &'a ServerId)>;

async fn exec(host: &dyn Host, log: Log<'_>, cmd: &Cmd) -> Result<Output, AdminError> {
    match log {
        Some((sink, id)) => run_logged(host, sink, id, OpKind::GoogleKey, cmd).await,
        None => host.run(cmd).await,
    }
}

fn valid_key(key: &str) -> Result<&str, AdminError> {
    let key = key.trim();
    if key.is_empty() || key.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(AdminError::invalid("key"));
    }
    Ok(key)
}

async fn check(
    host: &dyn Host,
    layout: &Layout,
    key: &str,
    log: Log<'_>,
) -> Result<KeyStatus, AdminError> {
    let key = valid_key(key)?;
    let env = layout.env_file.as_deref().ok_or_else(not_admin_managed)?;
    let candidate = join(parent(env), CANDIDATE);

    let written = host
        .write_file(&candidate, templates::env_line(key).as_bytes(), 0o600)
        .await;
    let ran = match written {
        Ok(()) => {
            let run = Cmd::new("docker")
                .args(&["run", "--rm", "--env-file", &candidate])
                .arg(&layout.image_ref)
                .args(&["check-source", "google"])
                .sudo(layout.sudo)
                .timeout(Duration::from_secs(90));
            exec(host, log, &run).await.map(Some)
        }
        Err(e) => Err(e),
    };
    // The file goes away whatever happened.
    let rm = Cmd::new("rm").args(&["-f", &candidate]).sudo(layout.sudo);
    let removed = exec(host, log, &rm).await;

    let out = ran?.ok_or_else(|| AdminError::io("the candidate was not written"))?;
    match removed {
        Ok(o) if o.success() => {}
        Ok(o) => return Err(command_failed(&o)),
        Err(e) => return Err(e),
    }
    let parsed = out.stdout.lines().find_map(|l| {
        let v: serde_json::Value = serde_json::from_str(l.trim()).ok()?;
        serde_json::from_value::<KeyStatus>(v.get("status")?.clone()).ok()
    });
    parsed.ok_or_else(|| command_failed(&out))
}

/// Tries `key` on the server without keeping it: the candidate file is removed in any case.
pub async fn google_check_candidate(
    host: &dyn Host,
    layout: &Layout,
    key: &str,
) -> Result<KeyStatus, AdminError> {
    check(host, layout, key, None).await
}

/// Writes the key (or an empty one) in `.env`, keeping the other lines, and starts the server again.
async fn write_env(ctx: &InstallCtx<'_>, layout: &Layout, key: &str) -> Result<(), AdminError> {
    let env = layout.env_file.as_deref().ok_or_else(not_admin_managed)?;
    let existing = ctx.host.read_file(env).await?.unwrap_or_default();
    let merged = templates::merge_env(&String::from_utf8_lossy(&existing), key);
    ctx.host.write_file(env, merged.as_bytes(), 0o600).await?;
    let compose = Compose { layout };
    let up = run_logged(
        ctx.host,
        ctx.sink,
        &ctx.id,
        OpKind::GoogleKey,
        &compose.cmd(&["up", "-d", &layout.service]).timeout(LONG),
    )
    .await?;
    if up.success() {
        Ok(())
    } else {
        Err(command_failed(&up))
    }
}

fn remember_google(ctx: &InstallCtx<'_>, state: GoogleState) -> Result<(), AdminError> {
    ctx.store
        .update(&ctx.id, |r| {
            r.google = Some(GoogleCache {
                state,
                checked_at: now_iso(),
            })
        })
        .map(|_| ())
}

/// Tries the key and, when it is good enough, keeps it: `.env`, the server, the keychain and the
/// journal. `ok` and `quota` are kept; `unreachable` only with `force`; `invalid_key` never.
pub async fn google_save(
    ctx: &InstallCtx<'_>,
    key: &str,
    force: bool,
) -> Result<GoogleKeySave, AdminError> {
    let key = valid_key(key)?;
    let rec = record(ctx)?;
    let layout = layout_of(&rec)?;
    let status = check(ctx.host, &layout, key, Some((ctx.sink, &ctx.id))).await?;
    let keep = match status {
        KeyStatus::Ok | KeyStatus::Quota => true,
        KeyStatus::Unreachable => force,
        KeyStatus::InvalidKey | KeyStatus::NotConfigured => false,
    };
    if !keep {
        return Ok(GoogleKeySave {
            status,
            saved: false,
        });
    }
    write_env(ctx, &layout, key).await?;
    ctx.secrets
        .set(&account(&ctx.id, SecretKind::GoogleKey), key)?;
    remember_google(
        ctx,
        match status {
            KeyStatus::Ok => GoogleState::Active,
            KeyStatus::Quota => GoogleState::Quota,
            _ => GoogleState::Unknown,
        },
    )?;
    ctx.store.journal(&ctx.id, JournalKind::KeySaved, vec![])?;
    Ok(GoogleKeySave {
        status,
        saved: true,
    })
}

/// Takes the key away: empty in `.env`, the server again, the keychain, the journal.
pub async fn google_remove(ctx: &InstallCtx<'_>) -> Result<(), AdminError> {
    let rec = record(ctx)?;
    let layout = layout_of(&rec)?;
    write_env(ctx, &layout, "").await?;
    ctx.secrets
        .delete(&account(&ctx.id, SecretKind::GoogleKey))?;
    remember_google(ctx, GoogleState::None)?;
    ctx.store
        .journal(&ctx.id, JournalKind::KeyRemoved, vec![])?;
    Ok(())
}

// ---------------------------------------------------------------- the steps of an operation

struct Fail {
    error: AdminError,
    step: Option<StepId>,
    rolled_back: bool,
}

impl Fail {
    fn new(error: AdminError, step: Option<StepId>) -> Self {
        Fail {
            error,
            step,
            rolled_back: false,
        }
    }
}

fn outcome(result: Result<(), Fail>, op: &str) -> OpOutcome {
    match result {
        Ok(()) => OpOutcome::done(),
        Err(f) => {
            tracing::warn!(code = ?f.error.code(), step = ?f.step, op, "operation stopped");
            OpOutcome::failed(f.error.code(), f.step, f.rolled_back, f.error.detail())
        }
    }
}

/// One step, shown running and then done or failed.
async fn step<T>(
    ctx: &InstallCtx<'_>,
    op: OpKind,
    id: StepId,
    work: impl Future<Output = Result<T, AdminError>>,
) -> Result<T, Fail> {
    emit(ctx.sink, &ctx.id, op, id, StepState::Running, None, None);
    match work.await {
        Ok(v) => {
            emit(ctx.sink, &ctx.id, op, id, StepState::Done, None, None);
            Ok(v)
        }
        Err(error) => {
            emit(ctx.sink, &ctx.id, op, id, StepState::Failed, None, None);
            Err(Fail::new(error, Some(id)))
        }
    }
}

async fn run_ok(ctx: &InstallCtx<'_>, op: OpKind, cmd: &Cmd) -> Result<Output, AdminError> {
    let out = run_logged(ctx.host, ctx.sink, &ctx.id, op, cmd).await?;
    if out.success() {
        Ok(out)
    } else {
        Err(command_failed(&out))
    }
}

async fn wait_for_certificate(ctx: &InstallCtx<'_>, domain: &str) -> Result<(), AdminError> {
    let deadline = Instant::now() + ctx.timeouts.cert;
    loop {
        if let Ok(cert) = ctx.net.cert(domain, 443).await {
            if cert.webpki_valid {
                return Ok(());
            }
        }
        if Instant::now() >= deadline {
            return Err(AdminError::new(
                ErrorCode::CertificateTimeout,
                Some(domain.to_string()),
            ));
        }
        tokio::time::sleep(ctx.timeouts.poll).await;
    }
}

async fn wait_for_health(
    ctx: &InstallCtx<'_>,
    rec: &ServerRecord,
    layout: &Layout,
) -> Result<(), AdminError> {
    let pin = rec.tls_pin.as_deref().and_then(parse_pin);
    let deadline = Instant::now() + ctx.timeouts.health;
    let mut last = None;
    loop {
        match health_via(ctx.host, ctx.net, layout, rec.public_url.as_deref(), pin).await {
            Ok(_) => return Ok(()),
            Err(e) => last = e.detail().or(last),
        }
        if Instant::now() >= deadline {
            return Err(AdminError::new(ErrorCode::HealthTimeout, last));
        }
        tokio::time::sleep(ctx.timeouts.poll).await;
    }
}

fn parse_pin(hex_text: &str) -> Option<[u8; 32]> {
    let bytes = hex::decode(hex_text.trim().replace(':', "")).ok()?;
    bytes.try_into().ok()
}

fn up_error(out: &Output) -> AdminError {
    let e = command_failed(out);
    if e.code() == ErrorCode::DockerOff {
        return e;
    }
    let said = out.stderr.to_lowercase();
    let code =
        if said.contains("port is already allocated") || said.contains("address already in use") {
            ErrorCode::PortBusy
        } else {
            ErrorCode::StartFailed
        };
    AdminError::new(code, e.detail())
}

// ---------------------------------------------------------------- restart

/// `restart S`, then the health of the server.
pub async fn restart(ctx: &InstallCtx<'_>) -> OpOutcome {
    outcome(restart_steps(ctx).await, "restart")
}

async fn restart_steps(ctx: &InstallCtx<'_>) -> Result<(), Fail> {
    let op = OpKind::Restart;
    let rec = record(ctx).map_err(|e| Fail::new(e, None))?;
    let layout = layout_of(&rec).map_err(|e| Fail::new(e, None))?;
    let compose = Compose { layout: &layout };
    step(ctx, op, StepId::Restart, async {
        run_ok(
            ctx,
            op,
            &compose.cmd(&["restart", &layout.service]).timeout(LONG),
        )
        .await
        .map(|_| ())
    })
    .await?;
    step(ctx, op, StepId::Health, wait_for_health(ctx, &rec, &layout)).await?;
    ctx.store
        .journal(&ctx.id, JournalKind::Restarted, vec![])
        .map_err(|e| Fail::new(e, None))?;
    Ok(())
}

// ---------------------------------------------------------------- Caddy

fn admin_caddy(rec: &ServerRecord) -> Result<(Layout, String), AdminError> {
    let layout = layout_of(rec)?;
    if !layout.marker || layout.caddy_service.is_none() {
        return Err(not_admin_managed());
    }
    let domain = match &rec.address {
        Some(AddressChoice::Caddy { domain, .. }) => domain.trim().to_string(),
        _ => return Err(not_admin_managed()),
    };
    Ok((layout, domain))
}

/// `restart caddy`, then the wait for its certificate. Only with the Caddy of Admin.
pub async fn caddy_restart(ctx: &InstallCtx<'_>) -> OpOutcome {
    let result = async {
        let op = OpKind::Caddy;
        let rec = record(ctx).map_err(|e| Fail::new(e, None))?;
        let (layout, domain) = admin_caddy(&rec).map_err(|e| Fail::new(e, None))?;
        let service = layout.caddy_service.clone().unwrap_or_default();
        let compose = Compose { layout: &layout };
        step(ctx, op, StepId::Restart, async {
            run_ok(ctx, op, &compose.cmd(&["restart", &service]).timeout(LONG))
                .await
                .map(|_| ())
        })
        .await?;
        step(
            ctx,
            op,
            StepId::Certificate,
            wait_for_certificate(ctx, &domain),
        )
        .await
    }
    .await;
    outcome(result, "caddy")
}

// ---------------------------------------------------------------- the domain

/// The image of Caddy the compose file already uses.
fn caddy_image_in(compose: &str) -> Option<String> {
    let mut in_caddy = false;
    for line in compose.lines() {
        let indent = line.len() - line.trim_start().len();
        let t = line.trim();
        if indent == 2 && t.ends_with(':') {
            in_caddy = t == "caddy:";
        } else if in_caddy && indent == 4 {
            if let Some(image) = t.strip_prefix("image:") {
                return Some(image.trim().to_string()).filter(|i| !i.is_empty());
            }
        }
    }
    None
}

/// Changes the domain of a VPS with the Caddy of Admin: DNS first, then both files, the start
/// and the certificate. A failure after the files are written puts the old ones back.
pub async fn domain_change(ctx: &InstallCtx<'_>, domain: &str, email: Option<&str>) -> OpOutcome {
    outcome(domain_steps(ctx, domain.trim(), email).await, "domain")
}

async fn domain_steps(ctx: &InstallCtx<'_>, domain: &str, email: Option<&str>) -> Result<(), Fail> {
    let op = OpKind::Domain;
    let plain = |e: AdminError| Fail::new(e, None);
    if !valid_domain(domain) {
        return Err(plain(AdminError::invalid("domain")));
    }
    let email = email
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .map(str::to_string);
    validate_address(
        &AddressChoice::Caddy {
            domain: domain.to_string(),
            email: email.clone(),
        },
        Place::Vps,
    )
    .map_err(plain)?;
    let rec = record(ctx).map_err(plain)?;
    let (layout, old_domain) = admin_caddy(&rec).map_err(plain)?;

    let check = check_domain(ctx, domain).await.map_err(plain)?;
    if !check.points_here {
        return Err(plain(AdminError::new(
            ErrorCode::DnsMismatch,
            Some(domain.to_string()),
        )));
    }

    let compose_path = layout.compose_file.clone();
    let caddyfile_path = join(&layout.dir, "Caddyfile");
    let old_compose = ctx
        .host
        .read_file(&compose_path)
        .await
        .map_err(plain)?
        .map(|b| String::from_utf8_lossy(&b).into_owned());
    let old_caddyfile = ctx
        .host
        .read_file(&caddyfile_path)
        .await
        .map_err(plain)?
        .map(|b| String::from_utf8_lossy(&b).into_owned());
    let caddy_image = match old_compose.as_deref().and_then(caddy_image_in) {
        Some(image) => image,
        None => {
            release::fetch_latest(ctx.net, ctx.base, rec.channel, ctx.pubkey)
                .await
                .map_err(plain)?
                .caddy_image
        }
    };

    step(ctx, op, StepId::Write, async {
        let compose = templates::compose_caddy(domain, &caddy_image);
        ctx.host
            .write_file(&compose_path, compose.as_bytes(), 0o644)
            .await?;
        let caddyfile = templates::caddyfile(domain, email.as_deref());
        ctx.host
            .write_file(&caddyfile_path, caddyfile.as_bytes(), 0o644)
            .await
    })
    .await?;

    let compose = Compose { layout: &layout };
    let started = async {
        step(ctx, op, StepId::Start, async {
            let up = run_logged(
                ctx.host,
                ctx.sink,
                &ctx.id,
                op,
                &compose.cmd(&["up", "-d"]).timeout(LONG),
            )
            .await?;
            if up.success() {
                Ok(())
            } else {
                Err(up_error(&up))
            }
        })
        .await?;
        step(
            ctx,
            op,
            StepId::Certificate,
            wait_for_certificate(ctx, domain),
        )
        .await
    }
    .await;
    if let Err(mut fail) = started {
        // The old files back, so the server keeps answering where it did.
        let mut back = true;
        if let Some(old) = &old_compose {
            back &= ctx
                .host
                .write_file(&compose_path, old.as_bytes(), 0o644)
                .await
                .is_ok();
        }
        if let Some(old) = &old_caddyfile {
            back &= ctx
                .host
                .write_file(&caddyfile_path, old.as_bytes(), 0o644)
                .await
                .is_ok();
        }
        if back {
            let again = run_logged(
                ctx.host,
                ctx.sink,
                &ctx.id,
                op,
                &compose.cmd(&["up", "-d"]).timeout(LONG),
            )
            .await;
            fail.rolled_back = again.is_ok_and(|o| o.success());
        }
        tracing::warn!(old = %old_domain, "the domain change was undone: {}", fail.rolled_back);
        return Err(fail);
    }

    let address = AddressChoice::Caddy {
        domain: domain.to_string(),
        email,
    };
    let url = public_url_of(&address);
    ctx.store
        .update(&ctx.id, |r| {
            r.address = Some(address);
            r.public_url = Some(url);
        })
        .map_err(plain)?;
    ctx.store
        .journal(
            &ctx.id,
            JournalKind::DomainChanged,
            vec![("domain", domain.to_string())],
        )
        .map_err(plain)?;
    Ok(())
}

// ---------------------------------------------------------------- uninstall

/// Takes a server that Admin installed away: the containers (and the volumes at home when the
/// data goes), the images and, on a VPS with `delete_data`, the folder. Then forgets it.
pub async fn uninstall(ctx: &InstallCtx<'_>, delete_data: bool) -> OpOutcome {
    outcome(uninstall_steps(ctx, delete_data).await, "uninstall")
}

async fn uninstall_steps(ctx: &InstallCtx<'_>, delete_data: bool) -> Result<(), Fail> {
    let op = OpKind::Uninstall;
    let plain = |e: AdminError| Fail::new(e, None);
    let rec = record(ctx).map_err(plain)?;
    let layout = layout_of(&rec).map_err(plain)?;
    if !layout.marker {
        return Err(plain(not_admin_managed()));
    }
    let home = rec.place == Place::Local;
    let compose = Compose { layout: &layout };

    step(ctx, op, StepId::Stop, async {
        let args: &[&str] = if home && delete_data {
            &["down", "-v"]
        } else {
            &["down"]
        };
        run_ok(ctx, op, &compose.cmd(args).timeout(LONG))
            .await
            .map(|_| ())
    })
    .await?;

    step(ctx, op, StepId::Remove, async {
        let list = Cmd::new("docker")
            .args(&[
                "image",
                "ls",
                "--format",
                "{{.Repository}}:{{.Tag}}",
                "bookeeper-server",
            ])
            .sudo(layout.sudo);
        let out = run_ok(ctx, op, &list).await?;
        for image in out
            .stdout
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("bookeeper-server:") && !l.ends_with(":<none>"))
        {
            // An image that is still in use stays; the rest goes.
            let rm = Cmd::new("docker")
                .args(&["image", "rm", image])
                .sudo(layout.sudo);
            run_logged(ctx.host, ctx.sink, &ctx.id, op, &rm).await?;
        }
        Ok(())
    })
    .await?;

    if delete_data && !home {
        step(ctx, op, StepId::DeleteData, async {
            // Read now, not before: only a folder that is still Admin's, and is the one of the
            // record, is deleted.
            if layout.dir.trim_end_matches('/') != VPS_DIR {
                return Err(not_admin_managed());
            }
            let marker = ctx
                .host
                .read_file(&join(&layout.dir, templates::MARKER_FILE))
                .await?
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
            let ours = marker
                .as_ref()
                .and_then(|m| m.get("serverId"))
                .and_then(|v| v.as_str())
                == Some(ctx.id.as_str());
            if !ours {
                return Err(not_admin_managed());
            }
            let rm = Cmd::new("rm")
                .args(&["-rf", "--", &layout.dir])
                .sudo(layout.sudo)
                .timeout(LONG);
            run_ok(ctx, op, &rm).await.map(|_| ())
        })
        .await?;
    }

    forget_all(ctx.secrets, &ctx.id).map_err(plain)?;
    ctx.store.remove(&ctx.id).map_err(plain)?;
    Ok(())
}
