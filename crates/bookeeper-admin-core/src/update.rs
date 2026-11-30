//! The update machine: snapshot, switch, health check and rollback.
//!
//! Every step is written in the record (`operation`) before it is done, so that a closed Admin
//! picks up where it was. When the new server does not answer, the old image and the copy of the
//! database come back (`CONTRATTO.md` §6.6, §7).

use crate::api;
use crate::docker::{command_failed, download_image, emit, health_via, load_image, Compose};
use crate::error::{AdminError, ErrorCode};
use crate::host::{Cmd, Host, HostKind};
use crate::install::Timeouts;
use crate::model::*;
use crate::net::Net;
use crate::progress::{run_logged, Sink};
use crate::release::{self, arch_key};
use crate::secrets::Secrets;
use crate::status::{self, Probe, Reach};
use crate::store::Store;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const LONG: Duration = Duration::from_secs(600);
/// The images kept in `images/` and the version labels kept in Docker.
const KEEP_IMAGES: usize = 2;
const PREVIOUS: &str = "bookeeper-server:previous";

/// Same fields as `InstallCtx`.
pub struct UpdateCtx<'a> {
    pub host: &'a dyn Host,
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
}

struct Fail {
    error: AdminError,
    step: Option<StepId>,
    /// The server was switched and has to go back.
    rollback: bool,
}

impl Fail {
    fn plain(error: AdminError, step: StepId) -> Self {
        Fail {
            error,
            step: Some(step),
            rollback: false,
        }
    }
    fn none(error: AdminError) -> Self {
        Fail {
            error,
            step: None,
            rollback: false,
        }
    }
}

/// What the machine keeps while it runs.
struct Job {
    from: Option<String>,
    to: String,
    started_at: String,
}

const UPDATE_ORDER: [StepId; 6] = [
    StepId::Download,
    StepId::Verify,
    StepId::Load,
    StepId::Snapshot,
    StepId::Switch,
    StepId::Health,
];
const ROLLBACK_ORDER: [StepId; 4] = [
    StepId::Stop,
    StepId::Restore,
    StepId::Restart,
    StepId::Health,
];

fn rank(order: &[StepId], step: StepId) -> usize {
    order.iter().position(|s| *s == step).unwrap_or(0)
}

fn join(dir: &str, name: &str) -> String {
    let sep = if dir.contains('\\') { '\\' } else { '/' };
    format!("{}{sep}{name}", dir.trim_end_matches(['/', '\\']))
}

fn record(ctx: &UpdateCtx<'_>) -> Result<ServerRecord, AdminError> {
    ctx.store
        .get(&ctx.id)
        .ok_or_else(|| AdminError::new(ErrorCode::NotFound, None))
}

fn layout_of(rec: &ServerRecord) -> Result<Layout, AdminError> {
    rec.layout
        .clone()
        .ok_or_else(|| AdminError::invalid("layout"))
}

fn same_version(a: &str, b: &str) -> bool {
    a.trim().trim_start_matches('v') == b.trim().trim_start_matches('v')
}

/// The copy of this attempt, named after the `started_at` the snapshot step wrote:
/// `pre-<v>-AAAAMMGGThhmmssZ.sqlite`. Each start of the step gets a new `started_at`, so an
/// old or half-written copy is never taken for this one; the way back reads the same name.
fn snapshot_path(version: &str, started_at: &str) -> String {
    let stamp: String = started_at
        .chars()
        .filter(|c| *c != '-' && *c != ':')
        .collect();
    format!("/data/snapshots/pre-{version}-{stamp}.sqlite")
}

/// A new start for the snapshot step: now, or a second after `prev` when now is not later
/// (the stamp has whole seconds, and two tries must not share a name). An empty `prev` is now.
fn fresh_start(prev: &str) -> String {
    use time::format_description::well_known::Rfc3339;
    let now = now_iso();
    let (Ok(n), Ok(p)) = (
        time::OffsetDateTime::parse(&now, &Rfc3339),
        time::OffsetDateTime::parse(prev, &Rfc3339),
    ) else {
        return now;
    };
    if n > p {
        return now;
    }
    let next = p.replace_nanosecond(0).unwrap_or(p) + time::Duration::seconds(1);
    next.to_offset(time::UtcOffset::UTC)
        .format(&Rfc3339)
        .unwrap_or(now)
}

fn version_tag(version: &str) -> String {
    format!("bookeeper-server:{version}")
}

fn seconds_since(started_at: &str) -> Option<u64> {
    use time::format_description::well_known::Rfc3339;
    let start = time::OffsetDateTime::parse(started_at, &Rfc3339).ok()?;
    let secs = (time::OffsetDateTime::now_utc() - start).whole_seconds();
    Some(secs.max(0) as u64)
}

impl UpdateCtx<'_> {
    fn event(&self, op: OpKind, step: StepId, state: StepState) {
        emit(self.sink, &self.id, op, step, state, None, None);
    }

    /// Writes «this step is being done» in the record.
    fn save(&self, op: OpKind, step: StepId, job: &Job) -> Result<(), AdminError> {
        self.store
            .update(&self.id, |r| {
                r.operation = Some(OperationJournal {
                    op,
                    step,
                    from: job.from.clone(),
                    to: Some(job.to.clone()),
                    started_at: job.started_at.clone(),
                });
            })
            .map(|_| ())
    }

    /// The command, logged; a non-zero exit is `command_failed`.
    async fn logged(&self, op: OpKind, cmd: &Cmd) -> Result<crate::host::Output, AdminError> {
        let out = run_logged(self.host, self.sink, &self.id, op, cmd).await?;
        if out.success() {
            Ok(out)
        } else {
            Err(command_failed(&out))
        }
    }

    /// Waits for `expected` (or any answer when there is none) up to `timeouts.health`.
    async fn wait_for_health(
        &self,
        layout: &Layout,
        expected: Option<&str>,
    ) -> Result<(), AdminError> {
        let (through, pin) = self.reach(layout)?;
        let deadline = Instant::now() + self.timeouts.health;
        let mut last = String::new();
        loop {
            match health_via(self.host, self.net, layout, through.as_deref(), pin).await {
                Ok(v) => match expected {
                    Some(e) if !same_version(&v, e) => {
                        last = format!("version {v}, expected {e}");
                    }
                    _ => return Ok(()),
                },
                Err(e) => {
                    if let Some(d) = e.detail() {
                        last = d;
                    }
                }
            }
            if Instant::now() >= deadline {
                return Err(AdminError::new(
                    ErrorCode::HealthTimeout,
                    Some(last).filter(|d| !d.is_empty()),
                ));
            }
            tokio::time::sleep(self.timeouts.poll).await;
        }
    }

    /// The address to ask and the pin: an external web server is asked from the VPS itself.
    fn reach(&self, _layout: &Layout) -> Result<(Option<String>, Option<[u8; 32]>), AdminError> {
        let rec = record(self)?;
        let pin = rec.tls_pin.as_deref().and_then(api::parse_pin);
        let through = match rec.address {
            Some(AddressChoice::External { .. }) => None,
            _ => rec.public_url.clone(),
        };
        Ok((through, pin))
    }

    async fn current_version(&self, layout: &Layout) -> Result<String, AdminError> {
        let (through, pin) = self.reach(layout)?;
        health_via(self.host, self.net, layout, through.as_deref(), pin).await
    }

    /// Recomputes the state of the server from the record and saves it.
    fn refresh_status(
        &self,
        version: Option<String>,
        latest: Option<String>,
        rolled_back: Option<(String, String, String)>,
        rollback_failed: Option<String>,
    ) {
        let Some(rec) = self.store.get(&self.id) else {
            return;
        };
        let old = rec.status.as_ref().map(|s| s.facts.clone());
        let probe = Probe {
            install_half: false,
            running_op: None,
            reach: Reach::Ok,
            version,
            running_since: None,
            last_answer: None,
            rolled_back,
            rollback_failed,
            cert_not_after: old.as_ref().and_then(|f| f.https_until.clone()),
            cert_renew_error: false,
            cert_reason: None,
            cert_managed_by_admin: matches!(rec.address, Some(AddressChoice::Caddy { .. })),
            google: old.as_ref().map_or(GoogleState::Unknown, |f| f.google),
            disk: old
                .as_ref()
                .and_then(|f| f.disk_free_bytes.zip(f.disk_total_bytes)),
            latest,
            address: rec.public_url.clone(),
            people: old.as_ref().and_then(|f| f.people),
            pending_invites: old.as_ref().and_then(|f| f.pending_invites),
            ssh: old.as_ref().and_then(|f| f.ssh),
            now: now_iso(),
        };
        let snapshot = status::compute(&probe);
        if let Err(e) = self.store.update(&self.id, |r| r.status = Some(snapshot)) {
            tracing::warn!(error = %e, "could not save the status");
        }
    }
}

fn outcome(f: Fail) -> OpOutcome {
    tracing::warn!(code = ?f.error.code(), step = ?f.step, "update stopped");
    OpOutcome::from_error(&f.error, f.step)
}

/// The update to `version`, from the step after the last one saved. `{ ok: true }` at the end;
/// when the new server does not answer, the way back, with `rolled_back` telling how it went.
pub async fn run(ctx: &UpdateCtx<'_>, version: &str) -> OpOutcome {
    match run_inner(ctx, version).await {
        Ok(o) => o,
        Err(f) => outcome(f),
    }
}

async fn run_inner(ctx: &UpdateCtx<'_>, version: &str) -> Result<OpOutcome, Fail> {
    let rec = record(ctx).map_err(Fail::none)?;
    let layout = layout_of(&rec).map_err(Fail::none)?;
    let version = version.trim().trim_start_matches('v');

    let resume = rec
        .operation
        .clone()
        .filter(|o| matches!(o.op, OpKind::Update | OpKind::Rollback))
        .filter(|o| o.to.as_deref().is_some_and(|t| same_version(t, version)));

    // A rollback that did not finish goes on.
    if let Some(op) = resume.as_ref().filter(|o| o.op == OpKind::Rollback) {
        let job = Job {
            from: op.from.clone(),
            to: version.to_string(),
            started_at: op.started_at.clone(),
        };
        return Ok(rollback(ctx, &layout, &job, op.step, None).await);
    }

    let mut job = match &resume {
        Some(op) => Job {
            from: op.from.clone(),
            to: version.to_string(),
            started_at: op.started_at.clone(),
        },
        None => {
            let current = ctx.current_version(&layout).await.map_err(Fail::none)?;
            if !release::is_newer(version, &current) {
                return Err(Fail::none(AdminError::new(
                    ErrorCode::UpdateOlder,
                    Some(format!("{current} runs, {version} asked")),
                )));
            }
            ctx.store
                .update(&ctx.id, |r| r.operation = None)
                .map_err(Fail::none)?;
            Job {
                from: Some(current),
                to: version.to_string(),
                started_at: now_iso(),
            }
        }
    };
    let start = resume
        .as_ref()
        .map(|o| rank(&UPDATE_ORDER, o.step))
        .unwrap_or(0);
    let op = OpKind::Update;

    macro_rules! step {
        ($step:expr, $body:expr) => {{
            ctx.save(op, $step, &job)
                .map_err(|e| Fail::plain(e, $step))?;
            ctx.event(op, $step, StepState::Running);
            let result: Result<(), Fail> = $body;
            match result {
                Ok(()) => ctx.event(op, $step, StepState::Done),
                Err(f) => {
                    ctx.event(op, $step, StepState::Failed);
                    if f.rollback {
                        let cause = (f.error, f.step.unwrap_or($step));
                        return Ok(rollback(ctx, &layout, &job, StepId::Stop, Some(cause)).await);
                    }
                    return Err(f);
                }
            }
        }};
    }

    let sudo = layout.sudo;
    let compose = Compose { layout: &layout };
    let tag = version_tag(version);

    // After the switch only the health tells where things are.
    let after_switch = start >= rank(&UPDATE_ORDER, StepId::Switch);
    if !after_switch {
        if start <= rank(&UPDATE_ORDER, StepId::Load) {
            let manifest = release::fetch_latest(ctx.net, ctx.base, rec.channel, ctx.pubkey)
                .await
                .map_err(|e| Fail::plain(e, StepId::Download))?;
            if !same_version(&manifest.version, version) {
                return Err(Fail::plain(
                    AdminError::new(
                        ErrorCode::ReleaseUnavailable,
                        Some(format!(
                            "the channel has {}, not {version}",
                            manifest.version
                        )),
                    ),
                    StepId::Download,
                ));
            }
            let raw_arch = if ctx.host.kind() == HostKind::Ssh {
                let out = ctx
                    .logged(op, &Cmd::new("uname").arg("-m"))
                    .await
                    .map_err(|e| Fail::plain(e, StepId::Download))?;
                out.stdout.trim().to_string()
            } else {
                std::env::consts::ARCH.to_string()
            };
            let key = arch_key(&raw_arch).ok_or_else(|| {
                Fail::plain(
                    AdminError::new(ErrorCode::UnsupportedArch, Some(raw_arch.clone())),
                    StepId::Download,
                )
            })?;
            let images_dir = join(&layout.dir, "images");
            let file = manifest
                .images
                .get(key)
                .map(|i| i.file.clone())
                .unwrap_or_default();
            let path = join(&images_dir, &file);

            if start <= rank(&UPDATE_ORDER, StepId::Verify) {
                ctx.save(op, StepId::Download, &job)
                    .map_err(|e| Fail::plain(e, StepId::Download))?;
                download_image(
                    ctx.host,
                    ctx.net,
                    ctx.sink,
                    &ctx.id,
                    op,
                    ctx.base,
                    &manifest,
                    key,
                    &images_dir,
                )
                .await
                .map_err(|e| {
                    let at = if e.code() == ErrorCode::ChecksumMismatch {
                        StepId::Verify
                    } else {
                        StepId::Download
                    };
                    Fail::plain(e, at)
                })?;
            } else {
                ctx.event(op, StepId::Download, StepState::Done);
                ctx.event(op, StepId::Verify, StepState::Done);
            }

            step!(StepId::Load, {
                load_image(ctx.host, ctx.sink, &ctx.id, op, &path, sudo)
                    .await
                    .map(|_| ())
                    .map_err(|e| Fail::plain(e, StepId::Load))
            });
        } else {
            for s in [StepId::Download, StepId::Verify, StepId::Load] {
                ctx.event(op, s, StepState::Done);
            }
        }

        // A new name for every start of the step, written down before the command. It is later
        // than the try being resumed and than the last one in the history (a way back is
        // written after the snapshot it restored), so no try finds a copy under its name.
        let floor = record(ctx)
            .map(|r| r.history.iter().map(|h| h.at.clone()).max())
            .ok()
            .flatten()
            .into_iter()
            .chain(resume.as_ref().map(|o| o.started_at.clone()))
            .max()
            .unwrap_or_default();
        job.started_at = fresh_start(&floor);
        let snapshot = snapshot_path(version, &job.started_at);
        step!(StepId::Snapshot, {
            let cmd = compose.cmd(&[
                "exec",
                "-T",
                &layout.service,
                "bookeeper-server",
                "snapshot",
                "--to",
                &snapshot,
                "--keep",
                "3",
            ]);
            ctx.logged(op, &cmd.timeout(LONG))
                .await
                .map(|_| ())
                .map_err(|e| Fail::plain(e, StepId::Snapshot))
        });

        // The old image gets its label before the switch is written down: a failure here
        // leaves the step at the snapshot, so a retry does it again instead of going back.
        {
            let inspect = Cmd::new("docker")
                .args(&["image", "inspect", "-f", "{{.Id}}", &layout.image_ref])
                .sudo(sudo);
            let prepared: Result<(), AdminError> = async {
                let out = ctx.logged(op, &inspect).await?;
                let image_id = out.stdout.trim().to_string();
                if image_id.is_empty() {
                    return Err(AdminError::new(
                        ErrorCode::CommandFailed,
                        Some("docker did not say the id of the image".into()),
                    ));
                }
                let keep = Cmd::new("docker")
                    .args(&["tag", &image_id, PREVIOUS])
                    .sudo(sudo);
                ctx.logged(op, &keep).await.map(|_| ())
            }
            .await;
            if let Err(e) = prepared {
                ctx.event(op, StepId::Switch, StepState::Failed);
                return Err(Fail::plain(e, StepId::Switch));
            }
        }

        step!(StepId::Switch, {
            async {
                // From here on the old image is safe: a failure goes back.
                let to_fail = |e| Fail {
                    error: e,
                    step: Some(StepId::Switch),
                    rollback: true,
                };
                let retag = Cmd::new("docker")
                    .args(&["tag", &tag, &layout.image_ref])
                    .sudo(sudo);
                ctx.logged(op, &retag).await.map_err(to_fail)?;
                let up = compose.cmd(&["up", "-d", &layout.service]).timeout(LONG);
                ctx.logged(op, &up)
                    .await
                    .map_err(|e| to_fail(AdminError::new(ErrorCode::StartFailed, e.detail())))?;
                Ok(())
            }
            .await
        });
    } else {
        for s in [
            StepId::Download,
            StepId::Verify,
            StepId::Load,
            StepId::Snapshot,
        ] {
            ctx.event(op, s, StepState::Done);
        }
        ctx.event(op, StepId::Switch, StepState::Done);
    }

    // The switch may have failed before this point, or the health may not answer.
    let health = {
        ctx.save(op, StepId::Health, &job)
            .map_err(|e| Fail::plain(e, StepId::Health))?;
        ctx.event(op, StepId::Health, StepState::Running);
        ctx.wait_for_health(&layout, Some(version)).await
    };
    match health {
        Ok(()) => {
            ctx.event(op, StepId::Health, StepState::Done);
            finish(ctx, &layout, &job).await.map_err(Fail::none)?;
            Ok(OpOutcome::done())
        }
        Err(e) => {
            ctx.event(op, StepId::Health, StepState::Failed);
            Ok(rollback(ctx, &layout, &job, StepId::Stop, Some((e, StepId::Health))).await)
        }
    }
}

/// Success: the history, the journal, the state and the clean-up.
async fn finish(ctx: &UpdateCtx<'_>, layout: &Layout, job: &Job) -> Result<(), AdminError> {
    let entry = HistoryEntry {
        at: now_iso(),
        from: job.from.clone(),
        to: job.to.clone(),
        result: HistoryResult::Ok,
        seconds: seconds_since(&job.started_at),
    };
    ctx.store.history(&ctx.id, entry)?;
    ctx.store.update(&ctx.id, |r| r.operation = None)?;
    ctx.store.journal(
        &ctx.id,
        JournalKind::Updated,
        vec![
            ("from", job.from.clone().unwrap_or_default()),
            ("to", job.to.clone()),
        ],
    )?;
    ctx.refresh_status(Some(job.to.clone()), None, None, None);
    cleanup(ctx, layout, job).await;
    Ok(())
}

/// The last two images in `images/`, and of the version labels the new one and the one before.
/// Best effort: a failure here does not undo an update.
async fn cleanup(ctx: &UpdateCtx<'_>, layout: &Layout, job: &Job) {
    let op = OpKind::Update;
    let sudo = layout.sudo;
    let dir = join(&layout.dir, "images");
    if ctx.host.kind() == HostKind::Ssh {
        let ls = Cmd::new("ls").args(&["-1t", &dir]).sudo(sudo);
        if let Ok(out) = ctx.host.run(&ls).await {
            if out.success() {
                let names: Vec<&str> = out
                    .stdout
                    .lines()
                    .map(str::trim)
                    .filter(|n| !n.is_empty() && !n.ends_with(".part"))
                    .collect();
                for old in names.iter().skip(KEEP_IMAGES) {
                    let rm = Cmd::new("rm").args(&["-f", &join(&dir, old)]).sudo(sudo);
                    let _ = run_logged(ctx.host, ctx.sink, &ctx.id, op, &rm).await;
                }
            }
        }
    } else if let Ok(mut read) = tokio::fs::read_dir(&dir).await {
        let mut files = Vec::new();
        while let Ok(Some(e)) = read.next_entry().await {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.ends_with(".part") {
                continue;
            }
            let modified = e.metadata().await.and_then(|m| m.modified()).ok();
            files.push((modified, e.path()));
        }
        files.sort_by_key(|f| std::cmp::Reverse(f.0));
        for (_, path) in files.into_iter().skip(KEEP_IMAGES) {
            let _ = tokio::fs::remove_file(path).await;
        }
    }

    let list = Cmd::new("docker")
        .args(&[
            "image",
            "ls",
            "bookeeper-server",
            "--format",
            "{{.Repository}}:{{.Tag}}",
        ])
        .sudo(sudo);
    let Ok(out) = ctx.host.run(&list).await else {
        return;
    };
    if !out.success() {
        return;
    }
    let keep: Vec<String> = [Some(job.to.as_str()), job.from.as_deref()]
        .into_iter()
        .flatten()
        .map(version_tag)
        .collect();
    for line in out.stdout.lines().map(str::trim) {
        let Some(tag) = line.strip_prefix("bookeeper-server:") else {
            continue;
        };
        if semver::Version::parse(tag.trim_start_matches('v')).is_err()
            || keep.iter().any(|k| k == line)
        {
            continue;
        }
        let rm = Cmd::new("docker").args(&["image", "rm", line]).sudo(sudo);
        let _ = run_logged(ctx.host, ctx.sink, &ctx.id, op, &rm).await;
    }
}

/// Takes up a rollback that stopped (a failed way back, or Admin closed in the middle).
pub async fn retry_rollback(ctx: &UpdateCtx<'_>) -> OpOutcome {
    let go = async {
        let rec = record(ctx).map_err(Fail::none)?;
        let layout = layout_of(&rec).map_err(Fail::none)?;
        let op = rec
            .operation
            .filter(|o| o.op == OpKind::Rollback)
            .ok_or_else(|| Fail::none(AdminError::invalid("no rollback to retry")))?;
        let job = Job {
            from: op.from,
            to: op.to.unwrap_or_default(),
            started_at: op.started_at,
        };
        Ok::<_, Fail>(rollback(ctx, &layout, &job, op.step, None).await)
    };
    match go.await {
        Ok(o) => o,
        Err(f) => outcome(f),
    }
}

/// The way back, from `first`. `cause` is why the update failed; without it (a retry) the
/// outcome says `health_timeout`.
async fn rollback(
    ctx: &UpdateCtx<'_>,
    layout: &Layout,
    job: &Job,
    first: StepId,
    cause: Option<(AdminError, StepId)>,
) -> OpOutcome {
    let op = OpKind::Rollback;
    let compose = Compose { layout };
    let sudo = layout.sudo;
    let start = rank(&ROLLBACK_ORDER, first);
    let snapshot = snapshot_path(&job.to, &job.started_at);

    for (i, step) in ROLLBACK_ORDER.iter().copied().enumerate() {
        if i < start {
            ctx.event(op, step, StepState::Done);
            continue;
        }
        let result: Result<(), AdminError> = async {
            ctx.save(op, step, job)?;
            ctx.event(op, step, StepState::Running);
            match step {
                StepId::Stop => ctx
                    .logged(op, &compose.cmd(&["stop", &layout.service]).timeout(LONG))
                    .await
                    .map(|_| ()),
                StepId::Restore => {
                    let tag = Cmd::new("docker")
                        .args(&["tag", PREVIOUS, &layout.image_ref])
                        .sudo(sudo);
                    ctx.logged(op, &tag).await?;
                    let restore = compose.cmd(&[
                        "run",
                        "--rm",
                        "--no-deps",
                        "-T",
                        &layout.service,
                        "restore-snapshot",
                        "--from",
                        &snapshot,
                    ]);
                    ctx.logged(op, &restore.timeout(LONG)).await.map(|_| ())
                }
                StepId::Restart => {
                    let up = compose.cmd(&["up", "-d", &layout.service]).timeout(LONG);
                    ctx.logged(op, &up)
                        .await
                        .map(|_| ())
                        .map_err(|e| AdminError::new(ErrorCode::StartFailed, e.detail()))
                }
                _ => ctx.wait_for_health(layout, job.from.as_deref()).await,
            }
        }
        .await;
        match result {
            Ok(()) => ctx.event(op, step, StepState::Done),
            Err(e) => {
                ctx.event(op, step, StepState::Failed);
                tracing::warn!(code = ?e.code(), ?step, "rollback stopped");
                ctx.refresh_status(None, None, None, job.from.clone());
                return OpOutcome::failed(e.code(), Some(step), false, e.detail());
            }
        }
    }

    // Back on the old version.
    let now = now_iso();
    let done = (|| -> Result<(), AdminError> {
        ctx.store.history(
            &ctx.id,
            HistoryEntry {
                at: now.clone(),
                from: job.from.clone(),
                to: job.to.clone(),
                result: HistoryResult::RolledBack,
                seconds: seconds_since(&job.started_at),
            },
        )?;
        ctx.store.update(&ctx.id, |r| r.operation = None)?;
        ctx.store.journal(
            &ctx.id,
            JournalKind::RolledBack,
            vec![
                ("from", job.from.clone().unwrap_or_default()),
                ("to", job.to.clone()),
            ],
        )
    })();
    if let Err(e) = done {
        return OpOutcome::from_error(&e, None);
    }
    ctx.refresh_status(
        job.from.clone(),
        Some(job.to.clone()),
        Some((job.from.clone().unwrap_or_default(), job.to.clone(), now)),
        None,
    );
    let (error, step, detail) = match cause {
        Some((e, step)) => (e.code(), step, e.detail()),
        None => (ErrorCode::HealthTimeout, StepId::Health, None),
    };
    OpOutcome::failed(error, Some(step), true, detail)
}
