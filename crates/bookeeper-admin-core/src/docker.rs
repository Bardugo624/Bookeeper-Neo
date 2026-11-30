//! Docker and Compose on a host: images, projects, container state.

use crate::error::{AdminError, ErrorCode};
use crate::host::{Cmd, Host, HostKind, Output};
use crate::model::{
    Bytes, Layout, OpKind, ProgressEvent, ServerId, StepId, StepState, TechKind, TechLine,
};
use crate::net::Net;
use crate::progress::{run_logged, Sink};
use crate::redact::redact;
use crate::release::{self, Manifest};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// `on_progress` and the curl fraction reach the page at most four times a second.
const PROGRESS_EVERY: Duration = Duration::from_millis(250);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// `docker compose` on the files of a server.
pub struct Compose<'a> {
    pub layout: &'a Layout,
}

impl Compose<'_> {
    /// `docker compose -f <compose_file> -p <project> <args…>`, with `sudo` as the layout says.
    pub fn cmd(&self, args: &[&str]) -> Cmd {
        Cmd::new("docker")
            .args(&[
                "compose",
                "-f",
                &self.layout.compose_file,
                "-p",
                &self.layout.project,
            ])
            .args(args)
            .sudo(self.layout.sudo)
    }
}

/// The last 20 lines of what a command said on stderr (or stdout when stderr is empty), cleaned.
pub fn tail(out: &Output) -> String {
    let text = if out.stderr.trim().is_empty() {
        &out.stdout
    } else {
        &out.stderr
    };
    let lines: Vec<&str> = text
        .split(['\n', '\r'])
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .collect();
    let skip = lines.len().saturating_sub(20);
    redact(&lines[skip..].join("\n"), &[])
}

/// The error of a command that did not succeed: `docker_off` when the engine is not running,
/// `command_failed` for the rest.
pub fn command_failed(out: &Output) -> AdminError {
    let code = if out.stderr.contains("Cannot connect to the Docker daemon") {
        ErrorCode::DockerOff
    } else {
        ErrorCode::CommandFailed
    };
    AdminError::new(code, Some(tail(out)).filter(|d| !d.is_empty()))
}

/// One event of a step.
pub fn emit(
    sink: &dyn Sink,
    id: &ServerId,
    op: OpKind,
    step: StepId,
    state: StepState,
    fraction: Option<f64>,
    bytes: Option<Bytes>,
) {
    sink.progress(ProgressEvent {
        server_id: id.clone(),
        op,
        step,
        state,
        fraction,
        bytes,
    });
}

fn tech(sink: &dyn Sink, id: &ServerId, op: OpKind, kind: TechKind, text: String) {
    sink.tech(TechLine {
        server_id: id.clone(),
        op,
        kind,
        text,
    });
}

/// The last percentage in what curl wrote: `(\d+(?:[.,]\d+)?)%`.
pub fn parse_percent(text: &str) -> Option<f64> {
    let b = text.as_bytes();
    let mut found = None;
    for (at, c) in b.iter().enumerate() {
        if *c != b'%' {
            continue;
        }
        let mut start = at;
        while start > 0
            && (b[start - 1].is_ascii_digit() || b[start - 1] == b'.' || b[start - 1] == b',')
        {
            start -= 1;
        }
        let number = text[start..at].replace(',', ".");
        if number.starts_with('.') || number.ends_with('.') || number.is_empty() {
            continue;
        }
        if let Ok(v) = number.parse::<f64>() {
            found = Some(v);
        }
    }
    found
}

async fn sha256_file(path: &Path) -> Result<String, AdminError> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || -> std::io::Result<String> {
        use std::io::Read;
        let mut f = std::fs::File::open(path)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 1 << 16];
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(hex::encode(hasher.finalize()))
    })
    .await
    .map_err(AdminError::io)?
    .map_err(AdminError::io)
}

fn download_failed(detail: String) -> AdminError {
    AdminError::new(ErrorCode::DownloadFailed, Some(detail))
}

/// Steps `download` and `verify`: the image of `arch_key` goes to `images_dir` and its SHA-256 is
/// checked against the manifest. A different one deletes the file (`checksum_mismatch`).
/// On a VPS `curl` does it there; at home Admin does, with the same file at the end.
#[allow(clippy::too_many_arguments)]
pub async fn download_image(
    host: &dyn Host,
    net: &dyn Net,
    sink: &dyn Sink,
    id: &ServerId,
    op: OpKind,
    base: &str,
    m: &Manifest,
    arch_key: &str,
    images_dir: &str,
) -> Result<String, AdminError> {
    let image = m.images.get(arch_key).ok_or_else(|| {
        AdminError::new(
            ErrorCode::ReleaseUnavailable,
            Some(format!("no image for {arch_key}")),
        )
    })?;
    let url = release::image_url(base, &m.version, &image.file);
    let dir = images_dir.trim_end_matches('/');
    let dest = format!("{dir}/{}", image.file);
    let part = format!("{dest}.part");
    let size = image.size;
    let step = |step, state, fraction, bytes| emit(sink, id, op, step, state, fraction, bytes);
    let last = Mutex::new(None::<Instant>);
    let throttled = || {
        let mut at = last.lock().unwrap_or_else(|p| p.into_inner());
        if at.is_some_and(|t| t.elapsed() < PROGRESS_EVERY) {
            return false;
        }
        *at = Some(Instant::now());
        true
    };

    step(StepId::Download, StepState::Running, None, None);
    let fetched: Result<(), AdminError> = if host.kind() == HostKind::Ssh {
        // A server Admin connected but did not install has no `images/`, and curl does not make it.
        let mkdir = Cmd::new("install")
            .args(&["-d", "-m", "0750", dir])
            .sudo(true);
        match run_logged(host, sink, id, op, &mkdir).await {
            Ok(out) if out.success() => {}
            other => {
                step(StepId::Download, StepState::Failed, None, None);
                return Err(match other {
                    Ok(out) => command_failed(&out),
                    Err(e) => e,
                });
            }
        }
        let cmd = Cmd::new("curl")
            .args(&["-fL", "--retry", "3", "-#", "-o", &part, &url])
            .sudo(true)
            .timeout(DOWNLOAD_TIMEOUT);
        tech(sink, id, op, TechKind::Cmd, redact(&cmd.display(), &[]));
        let on_err = |chunk: &str| {
            if let Some(p) = parse_percent(chunk) {
                if throttled() {
                    let fraction = (p / 100.0).clamp(0.0, 1.0);
                    let done = (fraction * size as f64) as u64;
                    step(
                        StepId::Download,
                        StepState::Running,
                        Some(fraction),
                        Some(Bytes { done, total: size }),
                    );
                }
            }
        };
        match host.run_streaming(&cmd, &on_err).await {
            Ok(out) if out.success() => {
                tech(sink, id, op, TechKind::Ok, "fatto".into());
                Ok(())
            }
            Ok(out) => {
                // The progress bar is not an error: only the lines without a percentage.
                let said = Output {
                    stderr: out
                        .stderr
                        .split(['\n', '\r'])
                        .filter(|l| !l.contains('%'))
                        .collect::<Vec<_>>()
                        .join("\n"),
                    ..out.clone()
                };
                tech(sink, id, op, TechKind::Err, format!("exit {}", out.status));
                Err(download_failed(tail(&said)))
            }
            Err(e) => {
                tech(sink, id, op, TechKind::Err, redact(&e.to_string(), &[]));
                Err(e)
            }
        }
    } else {
        let on_progress = |done: u64, total: u64| {
            if total > 0 && throttled() {
                step(
                    StepId::Download,
                    StepState::Running,
                    Some((done as f64 / total as f64).clamp(0.0, 1.0)),
                    Some(Bytes { done, total }),
                );
            }
        };
        net.download(&url, Path::new(&dest), &on_progress).await
    };
    if let Err(e) = fetched {
        step(StepId::Download, StepState::Failed, None, None);
        return Err(e);
    }
    if host.kind() == HostKind::Ssh {
        let mv = Cmd::new("mv").args(&[&part, &dest]).sudo(true);
        match run_logged(host, sink, id, op, &mv).await {
            Ok(out) if out.success() => {}
            other => {
                step(StepId::Download, StepState::Failed, None, None);
                return Err(match other {
                    Ok(out) => command_failed(&out),
                    Err(e) => e,
                });
            }
        }
    }
    step(
        StepId::Download,
        StepState::Done,
        Some(1.0),
        Some(Bytes {
            done: size,
            total: size,
        }),
    );

    step(StepId::Verify, StepState::Running, None, None);
    let actual = if host.kind() == HostKind::Ssh {
        let sum = Cmd::new("sha256sum").arg(&dest).sudo(true);
        match run_logged(host, sink, id, op, &sum).await {
            Ok(out) if out.success() => out
                .stdout
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase(),
            other => {
                step(StepId::Verify, StepState::Failed, None, None);
                return Err(match other {
                    Ok(out) => command_failed(&out),
                    Err(e) => e,
                });
            }
        }
    } else {
        match sha256_file(Path::new(&dest)).await {
            Ok(h) => h,
            Err(e) => {
                step(StepId::Verify, StepState::Failed, None, None);
                return Err(e);
            }
        }
    };
    if actual != image.sha256.trim().to_ascii_lowercase() {
        if host.kind() == HostKind::Ssh {
            let _ = run_logged(
                host,
                sink,
                id,
                op,
                &Cmd::new("rm").args(&["-f", &dest]).sudo(true),
            )
            .await;
        } else {
            let _ = tokio::fs::remove_file(&dest).await;
        }
        step(StepId::Verify, StepState::Failed, None, None);
        return Err(AdminError::new(
            ErrorCode::ChecksumMismatch,
            Some(format!("{}: {actual}", image.file)),
        ));
    }
    step(StepId::Verify, StepState::Done, None, None);
    Ok(dest)
}

/// `docker load -i <path>`: the tag it says it loaded, `bookeeper-server:<v>`.
pub async fn load_image(
    host: &dyn Host,
    sink: &dyn Sink,
    id: &ServerId,
    op: OpKind,
    path: &str,
    sudo: bool,
) -> Result<String, AdminError> {
    let cmd = Cmd::new("docker")
        .args(&["load", "-i", path])
        .sudo(sudo)
        .timeout(Duration::from_secs(600));
    let out = run_logged(host, sink, id, op, &cmd).await?;
    if !out.success() {
        let e = command_failed(&out);
        return Err(if e.code() == ErrorCode::DockerOff {
            e
        } else {
            AdminError::new(ErrorCode::ImageLoadFailed, e.detail())
        });
    }
    out.stdout
        .lines()
        .find_map(|l| l.trim().strip_prefix("Loaded image:"))
        .map(|tag| tag.trim().to_string())
        .filter(|tag| !tag.is_empty())
        .ok_or_else(|| {
            AdminError::new(
                ErrorCode::ImageLoadFailed,
                Some("docker did not name the image it loaded".into()),
            )
        })
}

/// When the container of the server last started (ISO, as Docker says it); `None` when there is none.
pub async fn container_started_at(
    host: &dyn Host,
    c: &Compose<'_>,
) -> Result<Option<String>, AdminError> {
    let ps = host.run(&c.cmd(&["ps", "-q", &c.layout.service])).await?;
    if !ps.success() {
        return Err(command_failed(&ps));
    }
    let Some(container) = ps.stdout.lines().map(str::trim).find(|l| !l.is_empty()) else {
        return Ok(None);
    };
    let inspect = Cmd::new("docker")
        .args(&["inspect", "-f", "{{.State.StartedAt}}", container])
        .sudo(c.layout.sudo);
    let out = host.run(&inspect).await?;
    if !out.success() {
        return Err(command_failed(&out));
    }
    Ok(Some(out.stdout.trim().to_string()).filter(|s| !s.is_empty()))
}

/// The version the server answers: through `public_url` when there is one, otherwise (on a VPS)
/// from the VPS itself, on the loopback port.
pub async fn health_via(
    host: &dyn Host,
    net: &dyn Net,
    _layout: &Layout,
    public_url: Option<&str>,
    pin: Option<[u8; 32]>,
) -> Result<String, AdminError> {
    if let Some(url) = public_url {
        return net.health(url, pin).await;
    }
    if host.kind() != HostKind::Ssh {
        return Err(AdminError::new(ErrorCode::ApiUnreachable, None));
    }
    let cmd = Cmd::new("curl").args(&[
        "-fsS",
        "--max-time",
        "5",
        "http://127.0.0.1:7842/api/v1/health",
    ]);
    let out = host.run(&cmd).await?;
    if !out.success() {
        return Err(AdminError::new(
            ErrorCode::ApiUnreachable,
            Some(tail(&out)).filter(|d| !d.is_empty()),
        ));
    }
    serde_json::from_str::<serde_json::Value>(out.stdout.trim())
        .ok()
        .and_then(|v| {
            v.get("version")
                .and_then(|v| v.as_str())
                .map(str::to_string)
        })
        .ok_or_else(|| {
            AdminError::new(
                ErrorCode::ApiUnreachable,
                Some("the health answer has no version".into()),
            )
        })
}
