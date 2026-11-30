//! The install machine: checks, Docker, the run and the owner invite.

use crate::adopt;
use crate::api;
use crate::docker::{
    command_failed, container_started_at, download_image, emit, health_via, load_image, Compose,
};
use crate::error::{AdminError, ErrorCode};
use crate::host::{Cmd, Host, HostKind, Output};
use crate::model::*;
use crate::net::Net;
use crate::progress::{run_logged, Sink};
use crate::release::{self, arch_key};
use crate::secrets::{account, SecretKind, Secrets};
use crate::store::Store;
use crate::templates;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Where a server lives on a VPS.
pub const VPS_DIR: &str = "/opt/bookeeper";
/// The port of the server, on the VPS loopback and at home unless the person changes it.
pub const SERVER_PORT: u16 = 7842;
const MIN_DISK: u64 = 2 * 1024 * 1024 * 1024;
const LONG: Duration = Duration::from_secs(600);

/// How long the waits last: the certificate, the first answer and the pause between tries.
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    pub cert: Duration,
    pub health: Duration,
    pub poll: Duration,
}

impl Timeouts {
    /// The real ones: 180 s, 90 s and 2 s.
    pub fn real() -> Self {
        Timeouts {
            cert: Duration::from_secs(180),
            health: Duration::from_secs(90),
            poll: Duration::from_secs(2),
        }
    }
}

pub struct InstallCtx<'a> {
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

fn not_found() -> AdminError {
    AdminError::new(ErrorCode::NotFound, None)
}

fn record(ctx: &InstallCtx<'_>) -> Result<ServerRecord, AdminError> {
    ctx.store.get(&ctx.id).ok_or_else(not_found)
}

// ---------------------------------------------------------------- what the person typed

/// A host name: letters, digits, dots and dashes, at least one dot.
pub fn valid_domain(domain: &str) -> bool {
    let d = domain.trim();
    d.len() <= 253
        && d.contains('.')
        && d.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

fn valid_email(email: &str) -> bool {
    let e = email.trim();
    e.contains('@')
        && !e
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "{}\"'\\#".contains(c))
}

fn valid_public_url(url: &str) -> bool {
    let u = url.trim();
    match url::Url::parse(u) {
        Ok(p) => {
            p.scheme() == "https"
                && p.host_str().is_some()
                && !u
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control() || "\"'#\\".contains(c))
        }
        Err(_) => false,
    }
}

/// An address the install can use, or `invalid_input`.
pub fn validate_address(a: &AddressChoice, place: Place) -> Result<(), AdminError> {
    let ok = match (a, place) {
        (AddressChoice::Caddy { domain, email }, Place::Vps) => {
            valid_domain(domain)
                && email
                    .as_deref()
                    .is_none_or(|e| e.trim().is_empty() || valid_email(e))
        }
        (AddressChoice::External { public_url }, Place::Vps) => valid_public_url(public_url),
        (AddressChoice::Home { lan_ip, port }, Place::Local) => {
            lan_ip.parse::<std::net::Ipv4Addr>().is_ok() && *port > 0
        }
        _ => false,
    };
    if ok {
        Ok(())
    } else {
        Err(AdminError::invalid("address"))
    }
}

/// The address the apps use: `https://<domain>`, the one written, or `https://<ip>:<port>`.
pub fn public_url_of(a: &AddressChoice) -> String {
    match a {
        AddressChoice::Caddy { domain, .. } => format!("https://{}", domain.trim()),
        AddressChoice::External { public_url } => {
            public_url.trim().trim_end_matches('/').to_string()
        }
        AddressChoice::Home { lan_ip, port } => format!("https://{lan_ip}:{port}"),
    }
}

// ---------------------------------------------------------------- reading a machine

fn join(dir: &str, name: &str) -> String {
    let sep = if dir.contains('\\') { '\\' } else { '/' };
    format!("{}{sep}{name}", dir.trim_end_matches(['/', '\\']))
}

/// Whether the commands on this host need `sudo -n`: no at home and for root.
async fn needs_sudo(ctx: &InstallCtx<'_>) -> Result<bool, AdminError> {
    if ctx.host.kind() == HostKind::Local {
        return Ok(false);
    }
    let id = ctx.host.run(&Cmd::new("id").arg("-u")).await?;
    Ok(!(id.success() && id.stdout.trim() == "0"))
}

struct OsRelease {
    id: String,
    version: String,
    codename: String,
    name: String,
}

impl OsRelease {
    fn parse(text: &str) -> Self {
        let get = |key: &str| {
            text.lines()
                .filter_map(|l| l.split_once('='))
                .find(|(k, _)| k.trim() == key)
                .map(|(_, v)| v.trim().trim_matches('"').trim_matches('\'').to_string())
                .unwrap_or_default()
        };
        let codename = match get("UBUNTU_CODENAME") {
            c if !c.is_empty() => c,
            _ => get("VERSION_CODENAME"),
        };
        OsRelease {
            id: get("ID").to_ascii_lowercase(),
            version: get("VERSION_ID"),
            codename,
            name: get("NAME"),
        }
    }

    /// Debian 12 or 13, Ubuntu 22.04 or 24.04.
    fn supported(&self) -> bool {
        matches!(
            (self.id.as_str(), self.version.as_str()),
            ("debian", "12" | "13") | ("ubuntu", "22.04" | "24.04")
        ) && !self.codename.is_empty()
    }

    fn display(&self) -> String {
        let name = match self.id.as_str() {
            "ubuntu" => "Ubuntu".to_string(),
            "debian" => "Debian".to_string(),
            _ if !self.name.is_empty() => self.name.clone(),
            _ => self.id.clone(),
        };
        format!("{name} {}", self.version).trim().to_string()
    }
}

async fn os_release(host: &dyn Host) -> Result<Option<OsRelease>, AdminError> {
    let out = host.run(&Cmd::new("cat").arg("/etc/os-release")).await?;
    Ok(out.success().then(|| OsRelease::parse(&out.stdout)))
}

fn item(
    id: CheckId,
    state: CheckState,
    params: &[(&str, Param)],
    fix: Option<CheckFix>,
) -> CheckItem {
    CheckItem {
        id,
        state,
        params: params
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
        fix,
    }
}

fn is_missing(out: &Output) -> bool {
    out.status == 127
        || out.stderr.contains("not found")
        || out.stderr.contains("not recognized")
        || out.stderr.contains("No such file")
}

/// One listener of `ss -H -ltnp`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Listener {
    port: u16,
    process: Option<String>,
}

fn parse_ss(text: &str) -> Vec<Listener> {
    text.lines()
        .filter_map(|line| {
            let cols: Vec<&str> = line.split_whitespace().collect();
            let local = cols.get(3)?;
            let port = local.rsplit(':').next()?.parse().ok()?;
            let process = line
                .split_once("users:((\"")
                .and_then(|(_, rest)| rest.split('"').next().map(str::to_string));
            Some(Listener { port, process })
        })
        .collect()
}

async fn listeners(ctx: &InstallCtx<'_>, sudo: bool) -> Result<Option<Vec<Listener>>, AdminError> {
    let out = ctx
        .host
        .run(&Cmd::new("ss").args(&["-H", "-ltnp"]).sudo(sudo))
        .await?;
    Ok(out.success().then(|| parse_ss(&out.stdout)))
}

fn busy_by(found: &[Listener], ports: &[u16]) -> Option<String> {
    found
        .iter()
        .filter(|l| ports.contains(&l.port))
        .find_map(|l| l.process.clone())
}

fn p<T: Into<Param>>(v: T) -> Param {
    v.into()
}

// ---------------------------------------------------------------- the checks

pub async fn checks(ctx: &InstallCtx<'_>) -> Result<Checks, AdminError> {
    match record(ctx)?.place {
        Place::Local => local_checks(ctx).await,
        Place::Vps => vps_checks(ctx).await,
    }
}

/// `docker` and `docker compose`, as two items.
async fn docker_items(
    ctx: &InstallCtx<'_>,
    sudo: bool,
    missing_fix: Option<CheckFix>,
) -> Result<[CheckItem; 2], AdminError> {
    let version = ctx
        .host
        .run(
            &Cmd::new("docker")
                .args(&["version", "--format", "{{.Server.Version}}"])
                .sudo(sudo),
        )
        .await?;
    if !version.success() {
        let docker = if is_missing(&version) {
            item(CheckId::Docker, CheckState::Problem, &[], missing_fix)
        } else {
            item(
                CheckId::Docker,
                CheckState::Problem,
                &[("reason", p("off"))],
                None,
            )
        };
        return Ok([
            docker,
            item(CheckId::Compose, CheckState::Unknown, &[], None),
        ]);
    }
    let docker = item(
        CheckId::Docker,
        CheckState::Ok,
        &[("version", p(version.stdout.trim()))],
        None,
    );
    let compose = ctx
        .host
        .run(
            &Cmd::new("docker")
                .args(&["compose", "version", "--short"])
                .sudo(sudo),
        )
        .await?;
    let compose = if compose.success() {
        item(
            CheckId::Compose,
            CheckState::Ok,
            &[("version", p(compose.stdout.trim()))],
            None,
        )
    } else {
        item(CheckId::Compose, CheckState::Problem, &[], None)
    };
    Ok([docker, compose])
}

fn arch_of(raw: &str) -> Option<Arch> {
    match arch_key(raw)? {
        "linux-amd64" => Some(Arch::Amd64),
        _ => Some(Arch::Arm64),
    }
}

/// The first free port from 7843.
fn first_free_port() -> u16 {
    (SERVER_PORT + 1..SERVER_PORT + 200)
        .find(|port| std::net::TcpListener::bind(("0.0.0.0", *port)).is_ok())
        .unwrap_or(SERVER_PORT + 1)
}

fn free_space(path: &std::path::Path) -> Option<u64> {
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
        .map(|d| d.available_space())
}

/// Whether the app for computers already shares the library on 7842 with its own certificate.
async fn app_is_sharing() -> bool {
    let Ok(client) = reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_millis(1500))
        .build()
    else {
        return false;
    };
    let url = format!("https://127.0.0.1:{SERVER_PORT}/api/v1/server");
    let Ok(resp) = client.get(url).send().await else {
        return false;
    };
    resp.json::<serde_json::Value>()
        .await
        .ok()
        .and_then(|v| v.get("tls").and_then(|t| t.as_str().map(|t| t == "self")))
        .unwrap_or(false)
}

async fn local_checks(ctx: &InstallCtx<'_>) -> Result<Checks, AdminError> {
    let mut items = Vec::new();
    items.extend(docker_items(ctx, false, Some(CheckFix::DownloadDocker)).await?);

    items.push(
        if std::net::TcpListener::bind(("0.0.0.0", SERVER_PORT)).is_ok() {
            item(
                CheckId::Port,
                CheckState::Ok,
                &[("port", p(SERVER_PORT))],
                None,
            )
        } else {
            item(
                CheckId::Port,
                CheckState::Problem,
                &[
                    ("port", p(SERVER_PORT)),
                    ("suggested", p(first_free_port())),
                ],
                Some(CheckFix::ChangePort),
            )
        },
    );

    items.push(match ctx.local_dir.as_deref().and_then(free_space) {
        Some(free) if free >= MIN_DISK => {
            item(CheckId::Disk, CheckState::Ok, &[("free", p(free))], None)
        }
        Some(free) => item(
            CheckId::Disk,
            CheckState::Problem,
            &[("free", p(free))],
            None,
        ),
        None => item(CheckId::Disk, CheckState::Unknown, &[], None),
    });

    let os = match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    };
    items.push(item(
        CheckId::System,
        CheckState::Ok,
        &[("os", p(os))],
        None,
    ));
    let arch = arch_of(std::env::consts::ARCH);
    items.push(match arch {
        Some(_) => item(CheckId::Arch, CheckState::Ok, &[], None),
        None => item(
            CheckId::Arch,
            CheckState::Problem,
            &[("arch", p(std::env::consts::ARCH))],
            None,
        ),
    });

    items.push(if app_is_sharing().await {
        item(
            CheckId::Sharing,
            CheckState::Problem,
            &[("port", p(SERVER_PORT))],
            None,
        )
    } else {
        item(CheckId::Sharing, CheckState::Ok, &[], None)
    });

    Ok(Checks {
        place: Place::Local,
        items,
        os: Some(os.to_string()),
        arch,
        can_install_docker: false,
    })
}

async fn vps_checks(ctx: &InstallCtx<'_>) -> Result<Checks, AdminError> {
    let mut items = Vec::new();

    let release = os_release(ctx.host).await?;
    let can_install_docker = release.as_ref().is_some_and(OsRelease::supported);
    let os = release.as_ref().map(OsRelease::display);
    items.push(match &release {
        Some(r) if r.supported() => item(
            CheckId::System,
            CheckState::Ok,
            &[("os", p(r.display()))],
            None,
        ),
        Some(r) => item(
            CheckId::System,
            CheckState::Unknown,
            &[("os", p(r.display()))],
            None,
        ),
        None => item(CheckId::System, CheckState::Unknown, &[], None),
    });

    let uname = ctx.host.run(&Cmd::new("uname").arg("-m")).await?;
    let raw_arch = uname.stdout.trim().to_string();
    let arch = if uname.success() {
        arch_of(&raw_arch)
    } else {
        None
    };
    items.push(match arch {
        Some(_) => item(
            CheckId::Arch,
            CheckState::Ok,
            &[("arch", p(raw_arch.as_str()))],
            None,
        ),
        None if uname.success() => item(
            CheckId::Arch,
            CheckState::Problem,
            &[
                ("arch", p(raw_arch.as_str())),
                ("code", p("unsupported_arch")),
            ],
            None,
        ),
        None => item(CheckId::Arch, CheckState::Unknown, &[], None),
    });

    let id = ctx.host.run(&Cmd::new("id").arg("-u")).await?;
    let root = id.success() && id.stdout.trim() == "0";
    let sudo = !root;
    items.push(if root {
        item(CheckId::Root, CheckState::Ok, &[("user", p("root"))], None)
    } else {
        let can = ctx
            .host
            .run(&Cmd::new("sudo").args(&["-n", "true"]))
            .await?;
        if can.success() {
            item(CheckId::Root, CheckState::Ok, &[("sudo", p(1u16))], None)
        } else {
            item(CheckId::Root, CheckState::Problem, &[], None)
        }
    });

    let fix = can_install_docker.then_some(CheckFix::InstallDocker);
    items.extend(docker_items(ctx, sudo, fix).await?);

    let found = listeners(ctx, sudo).await?;
    items.push(match &found {
        Some(found) => {
            let busy: Vec<u16> = [80u16, 443]
                .into_iter()
                .filter(|port| found.iter().any(|l| l.port == *port))
                .collect();
            if busy.is_empty() {
                item(CheckId::Ports, CheckState::Ok, &[], None)
            } else {
                let by = busy_by(found, &[80, 443]).unwrap_or_default();
                item(
                    CheckId::Ports,
                    CheckState::Problem,
                    &[
                        (
                            "ports",
                            p(busy
                                .iter()
                                .map(u16::to_string)
                                .collect::<Vec<_>>()
                                .join(", ")),
                        ),
                        ("by", p(by.as_str())),
                        ("busyBy", p(by.as_str())),
                    ],
                    Some(CheckFix::UseExternal),
                )
            }
        }
        None => item(CheckId::Ports, CheckState::Unknown, &[], None),
    });
    items.push(match &found {
        Some(found) if found.iter().any(|l| l.port == SERVER_PORT) => {
            let by = busy_by(found, &[SERVER_PORT]).unwrap_or_default();
            item(
                CheckId::Port,
                CheckState::Problem,
                &[
                    ("port", p(SERVER_PORT)),
                    ("by", p(by.as_str())),
                    ("busyBy", p(by.as_str())),
                ],
                None,
            )
        }
        Some(_) => item(
            CheckId::Port,
            CheckState::Ok,
            &[("port", p(SERVER_PORT))],
            None,
        ),
        None => item(CheckId::Port, CheckState::Unknown, &[], None),
    });

    let df = ctx.host.run(&Cmd::new("df").args(&["-Pk", "/opt"])).await?;
    let free = df
        .success()
        .then(|| {
            df.stdout
                .lines()
                .nth(1)
                .and_then(|l| l.split_whitespace().nth(3))
                .and_then(|kib| kib.parse::<u64>().ok())
                .map(|kib| kib * 1024)
        })
        .flatten();
    items.push(match free {
        Some(free) if free >= MIN_DISK => {
            item(CheckId::Disk, CheckState::Ok, &[("free", p(free))], None)
        }
        Some(free) => item(
            CheckId::Disk,
            CheckState::Problem,
            &[("free", p(free))],
            None,
        ),
        None => item(CheckId::Disk, CheckState::Unknown, &[], None),
    });

    items.push(existing_item(ctx, sudo).await?);

    Ok(Checks {
        place: Place::Vps,
        items,
        os,
        arch,
        can_install_docker,
    })
}

/// A Bookeeper that is already there: a container, or the folder without Admin's mark.
async fn existing_item(ctx: &InstallCtx<'_>, sudo: bool) -> Result<CheckItem, AdminError> {
    let ours = ctx
        .host
        .read_file(&join(VPS_DIR, templates::MARKER_FILE))
        .await?
        .is_some();
    if ours {
        return Ok(item(CheckId::Existing, CheckState::Ok, &[], None));
    }
    if let Some((found, _)) = adopt::scan(ctx.host, sudo).await? {
        let mut params = vec![("dir", p(found.dir.as_str()))];
        if let Some(v) = &found.version {
            params.push(("version", p(v.as_str())));
        }
        return Ok(item(
            CheckId::Existing,
            CheckState::Problem,
            &params,
            Some(CheckFix::Adopt),
        ));
    }
    if foreign_entries(ctx, VPS_DIR, sudo).await? {
        return Ok(item(
            CheckId::Existing,
            CheckState::Problem,
            &[("dir", p(VPS_DIR))],
            Some(CheckFix::Adopt),
        ));
    }
    Ok(item(CheckId::Existing, CheckState::Ok, &[], None))
}

/// Whether `dir` holds anything that is not the `data` and `images` folders Admin makes first.
async fn foreign_entries(ctx: &InstallCtx<'_>, dir: &str, sudo: bool) -> Result<bool, AdminError> {
    let names: Vec<String> = if ctx.host.kind() == HostKind::Local {
        match std::fs::read_dir(dir) {
            Ok(rd) => rd
                .filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect(),
            Err(_) => Vec::new(),
        }
    } else {
        let ls = ctx
            .host
            .run(&Cmd::new("ls").args(&["-A", dir]).sudo(sudo))
            .await?;
        if !ls.success() {
            return Ok(false);
        }
        ls.stdout.lines().map(|l| l.trim().to_string()).collect()
    };
    Ok(names
        .iter()
        .any(|n| !n.is_empty() && n != "data" && n != "images"))
}

// ---------------------------------------------------------------- Docker on a VPS

async fn logged(ctx: &InstallCtx<'_>, op: OpKind, cmd: &Cmd) -> Result<Output, AdminError> {
    let out = run_logged(ctx.host, ctx.sink, &ctx.id, op, cmd).await?;
    if out.success() {
        Ok(out)
    } else {
        Err(command_failed(&out))
    }
}

fn apt(sudo: bool, args: &[&str]) -> Cmd {
    Cmd::new("env")
        .args(&["DEBIAN_FRONTEND=noninteractive", "apt-get"])
        .args(args)
        .sudo(sudo)
        .timeout(LONG)
}

/// Docker from the official apt repository, in three steps. Only on the systems the page lists.
pub async fn install_docker(ctx: &InstallCtx<'_>) -> OpOutcome {
    let op = OpKind::Docker;
    let release = match (ctx.host.kind(), os_release(ctx.host).await) {
        (HostKind::Ssh, Ok(Some(r))) if r.supported() => r,
        (HostKind::Ssh, Ok(_)) => {
            return OpOutcome::failed(ErrorCode::UnsupportedOs, None, false, None);
        }
        (HostKind::Local, _) => {
            return OpOutcome::failed(ErrorCode::InvalidInput, None, false, None)
        }
        (_, Err(e)) => return OpOutcome::from_error(&e, None),
    };
    let sudo = match needs_sudo(ctx).await {
        Ok(s) => s,
        Err(e) => return OpOutcome::from_error(&e, None),
    };
    let flavor = if release.id == "ubuntu" {
        "ubuntu"
    } else {
        "debian"
    };
    let id = &ctx.id;
    let step = |step, state| emit(ctx.sink, id, op, step, state, None, None);

    step(StepId::DockerRepo, StepState::Running);
    let repo = async {
        logged(ctx, op, &apt(sudo, &["update"])).await?;
        logged(ctx, op, &apt(sudo, &["install", "-y", "ca-certificates", "curl"])).await?;
        logged(ctx, op, &Cmd::new("install").args(&["-m", "0755", "-d", "/etc/apt/keyrings"]).sudo(sudo)).await?;
        let key = format!("https://download.docker.com/linux/{flavor}/gpg");
        logged(
            ctx,
            op,
            &Cmd::new("curl")
                .args(&["-fsSL", &key, "-o", "/etc/apt/keyrings/docker.asc"])
                .sudo(sudo),
        )
        .await?;
        logged(ctx, op, &Cmd::new("chmod").args(&["a+r", "/etc/apt/keyrings/docker.asc"]).sudo(sudo)).await?;
        let sources = format!(
            "Types: deb\nURIs: https://download.docker.com/linux/{flavor}\nSuites: {}\nComponents: stable\nSigned-By: /etc/apt/keyrings/docker.asc\n",
            release.codename
        );
        ctx.host
            .write_file("/etc/apt/sources.list.d/docker.sources", sources.as_bytes(), 0o644)
            .await?;
        logged(ctx, op, &apt(sudo, &["update"])).await?;
        Ok::<(), AdminError>(())
    }
    .await;
    if let Err(e) = repo {
        step(StepId::DockerRepo, StepState::Failed);
        return OpOutcome::from_error(&e, Some(StepId::DockerRepo));
    }
    step(StepId::DockerRepo, StepState::Done);

    step(StepId::DockerPackages, StepState::Running);
    let packages = logged(
        ctx,
        op,
        &apt(
            sudo,
            &[
                "install",
                "-y",
                "docker-ce",
                "docker-ce-cli",
                "containerd.io",
                "docker-compose-plugin",
            ],
        ),
    )
    .await;
    if let Err(e) = packages {
        step(StepId::DockerPackages, StepState::Failed);
        return OpOutcome::from_error(&e, Some(StepId::DockerPackages));
    }
    step(StepId::DockerPackages, StepState::Done);

    step(StepId::DockerService, StepState::Running);
    let service = logged(
        ctx,
        op,
        &Cmd::new("systemctl")
            .args(&["enable", "--now", "docker"])
            .sudo(sudo),
    )
    .await;
    if let Err(e) = service {
        step(StepId::DockerService, StepState::Failed);
        return OpOutcome::from_error(&e, Some(StepId::DockerService));
    }
    step(StepId::DockerService, StepState::Done);
    OpOutcome::done()
}

// ---------------------------------------------------------------- the domain

pub async fn check_domain(ctx: &InstallCtx<'_>, domain: &str) -> Result<DomainCheck, AdminError> {
    let domain = domain.trim();
    if !valid_domain(domain) {
        return Err(AdminError::invalid("domain"));
    }
    let rec = record(ctx)?;
    let vps_host = rec
        .vps
        .as_ref()
        .map(|v| v.host.trim().to_string())
        .ok_or_else(|| AdminError::invalid("vps"))?;
    let addresses = ctx.net.resolve(domain).await?;
    let vps_ips = match vps_host.parse::<std::net::IpAddr>() {
        Ok(ip) => vec![ip],
        Err(_) => ctx.net.resolve(&vps_host).await?,
    };
    let points_here = addresses.iter().any(|a| vps_ips.contains(a));

    let sudo = needs_sudo(ctx).await?;
    let found = listeners(ctx, sudo).await?.unwrap_or_default();
    let state = |port: u16| {
        if found.iter().any(|l| l.port == port) {
            PortState::Busy
        } else {
            PortState::Free
        }
    };
    Ok(DomainCheck {
        domain: domain.to_string(),
        addresses: addresses.iter().map(|a| a.to_string()).collect(),
        points_here,
        port80: state(80),
        port443: state(443),
        busy_by: busy_by(&found, &[80, 443]),
    })
}

// ---------------------------------------------------------------- the install

/// The steps in the order they run; a saved step means «done up to here».
const ORDER: [StepId; 7] = [
    StepId::Prepare,
    StepId::Download,
    StepId::Verify,
    StepId::Load,
    StepId::Start,
    StepId::Certificate,
    StepId::Health,
];

fn rank(step: StepId) -> usize {
    ORDER.iter().position(|s| *s == step).unwrap_or(0)
}

struct Fail {
    error: AdminError,
    step: Option<StepId>,
}

fn at(step: StepId) -> impl FnOnce(AdminError) -> Fail {
    move |error| Fail {
        error,
        step: Some(step),
    }
}

/// Where a server lives, from what the person chose.
fn layout_for(
    ctx: &InstallCtx<'_>,
    rec: &ServerRecord,
    address: &AddressChoice,
    sudo: bool,
) -> Result<Layout, AdminError> {
    let (dir, project) = match rec.place {
        Place::Vps => (VPS_DIR.to_string(), "bookeeper".to_string()),
        Place::Local => {
            let dir = ctx
                .local_dir
                .as_ref()
                .ok_or_else(|| AdminError::invalid("local folder"))?;
            (
                dir.to_string_lossy().into_owned(),
                format!("bookeeper-{}", short_id(&rec.id)),
            )
        }
    };
    Ok(Layout {
        compose_file: join(&dir, "compose.yaml"),
        env_file: Some(join(&dir, ".env")),
        dir,
        project,
        service: "server".into(),
        image_ref: "bookeeper-server:current".into(),
        caddy_service: matches!(address, AddressChoice::Caddy { .. }).then(|| "caddy".to_string()),
        sudo,
        marker: true,
    })
}

struct Run<'a, 'b> {
    ctx: &'a InstallCtx<'b>,
    resume: Option<usize>,
    version: String,
}

impl Run<'_, '_> {
    fn skip(&self, step: StepId) -> bool {
        self.resume.is_some_and(|r| rank(step) <= r)
    }

    fn event(&self, step: StepId, state: StepState) {
        emit(
            self.ctx.sink,
            &self.ctx.id,
            OpKind::Install,
            step,
            state,
            None,
            None,
        );
    }

    /// Saves «done up to this step» in the record.
    fn save(&self, step: StepId) -> Result<(), Fail> {
        let version = self.version.clone();
        self.ctx
            .store
            .update(&self.ctx.id, |r| {
                let started = r
                    .operation
                    .as_ref()
                    .filter(|o| o.op == OpKind::Install && o.to.as_deref() == Some(&version))
                    .map(|o| o.started_at.clone())
                    .unwrap_or_else(now_iso);
                r.operation = Some(OperationJournal {
                    op: OpKind::Install,
                    step,
                    from: None,
                    to: Some(version),
                    started_at: started,
                });
            })
            .map(|_| ())
            .map_err(at(step))
    }
}

/// Runs one step: skipped (and shown done) when the record says it was done, otherwise run,
/// shown and saved.
macro_rules! step {
    ($run:expr, $step:expr, $body:expr) => {{
        if $run.skip($step) {
            $run.event($step, StepState::Done);
        } else {
            $run.event($step, StepState::Running);
            let result: Result<(), AdminError> = $body;
            match result {
                Ok(()) => {
                    $run.event($step, StepState::Done);
                    $run.save($step)?;
                }
                Err(error) => {
                    $run.event($step, StepState::Failed);
                    return Err(Fail {
                        error,
                        step: Some($step),
                    });
                }
            }
        }
    }};
}

/// The install, from the step after the last one saved. `{ ok: true }` at the end; otherwise the
/// error and the step, with the steps that are done kept.
pub async fn run(ctx: &InstallCtx<'_>) -> OpOutcome {
    match run_steps(ctx).await {
        Ok(()) => OpOutcome::done(),
        Err(f) => {
            tracing::warn!(code = ?f.error.code(), step = ?f.step, "install stopped");
            OpOutcome::from_error(&f.error, f.step)
        }
    }
}

async fn run_steps(ctx: &InstallCtx<'_>) -> Result<(), Fail> {
    let op = OpKind::Install;
    let rec = record(ctx).map_err(|error| Fail { error, step: None })?;
    let address = rec
        .address
        .clone()
        .ok_or_else(|| AdminError::invalid("address"))
        .map_err(|error| Fail { error, step: None })?;
    validate_address(&address, rec.place).map_err(|error| Fail { error, step: None })?;
    let sudo = needs_sudo(ctx)
        .await
        .map_err(|error| Fail { error, step: None })?;
    let layout =
        layout_for(ctx, &rec, &address, sudo).map_err(|error| Fail { error, step: None })?;
    let public_url = public_url_of(&address);

    // The release: its signature is checked before anything is written.
    let manifest = release::fetch_latest(ctx.net, ctx.base, rec.channel, ctx.pubkey)
        .await
        .map_err(at(StepId::Download))?;
    let raw_arch = if ctx.host.kind() == HostKind::Ssh {
        let out = run_logged(
            ctx.host,
            ctx.sink,
            &ctx.id,
            op,
            &Cmd::new("uname").arg("-m"),
        )
        .await
        .map_err(at(StepId::Prepare))?;
        out.stdout.trim().to_string()
    } else {
        std::env::consts::ARCH.to_string()
    };
    let key = arch_key(&raw_arch).ok_or_else(|| Fail {
        error: AdminError::new(ErrorCode::UnsupportedArch, Some(raw_arch.clone())),
        step: Some(StepId::Prepare),
    })?;

    let resume = rec
        .operation
        .as_ref()
        .filter(|o| o.op == op && o.to.as_deref() == Some(manifest.version.as_str()))
        .map(|o| rank(o.step));
    ctx.store
        .update(&ctx.id, |r| {
            r.public_url = Some(public_url.clone());
            if resume.is_none() {
                r.operation = None;
            }
        })
        .map_err(at(StepId::Prepare))?;
    let run = Run {
        ctx,
        resume,
        version: manifest.version.clone(),
    };
    let images_dir = join(&layout.dir, "images");
    let image_file = manifest.images.get(key).map(|i| i.file.clone());
    let compose = Compose { layout: &layout };

    step!(
        run,
        StepId::Prepare,
        prepare(ctx, &rec, &layout, &address, &manifest.caddy_image, sudo).await
    );

    if run.skip(StepId::Verify) {
        run.event(StepId::Download, StepState::Done);
        run.event(StepId::Verify, StepState::Done);
    } else {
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
            let step = if e.code() == ErrorCode::ChecksumMismatch {
                StepId::Verify
            } else {
                StepId::Download
            };
            at(step)(e)
        })?;
        run.save(StepId::Verify)?;
    }
    let image_path = join(&images_dir, image_file.as_deref().unwrap_or_default());

    step!(run, StepId::Load, {
        async {
            let tag = load_image(ctx.host, ctx.sink, &ctx.id, op, &image_path, sudo).await?;
            logged(
                ctx,
                op,
                &Cmd::new("docker")
                    .args(&["tag", &tag, &layout.image_ref])
                    .sudo(sudo),
            )
            .await?;
            Ok(())
        }
        .await
    });

    step!(run, StepId::Start, {
        async {
            if layout.caddy_service.is_some() {
                let pull = logged(ctx, op, &compose.cmd(&["pull", "caddy"]).timeout(LONG)).await;
                pull.map_err(|e| AdminError::new(ErrorCode::StartFailed, e.detail()))?;
            }
            let up = run_logged(
                ctx.host,
                ctx.sink,
                &ctx.id,
                op,
                &compose.cmd(&["up", "-d"]).timeout(LONG),
            )
            .await?;
            if !up.success() {
                return Err(start_error(&up));
            }
            if rec.place == Place::Local {
                let pin = read_fingerprint(ctx, &compose).await?;
                ctx.store
                    .update(&ctx.id, |r| r.tls_pin = Some(pin))
                    .map_err(|e| AdminError::io(e.to_string()))?;
            }
            Ok(())
        }
        .await
    });

    if let AddressChoice::Caddy { domain, .. } = &address {
        step!(
            run,
            StepId::Certificate,
            wait_for_certificate(ctx, domain.trim()).await
        );
    }

    step!(run, StepId::Health, {
        async {
            let fresh = ctx.store.get(&ctx.id).ok_or_else(not_found)?;
            let pin = fresh.tls_pin.as_deref().and_then(api::parse_pin);
            let through = match address {
                AddressChoice::External { .. } => None,
                _ => Some(public_url.as_str()),
            };
            wait_for_health(ctx, &layout, through, pin, &manifest.version).await
        }
        .await
    });

    // Done: the layout is the record's, and the page goes on to the invite.
    let version = manifest.version.clone();
    ctx.store
        .update(&ctx.id, |r| {
            r.layout = Some(layout.clone());
            r.operation = None;
            r.public_url = Some(public_url.clone());
            let now = now_iso();
            match r.install.as_mut() {
                Some(progress) => {
                    if !progress.done.contains(&InstallStep::Install) {
                        progress.done.push(InstallStep::Install);
                    }
                    progress.step = InstallStep::Invite;
                    progress.updated_at = now;
                }
                None => {
                    r.install = Some(InstallProgress {
                        step: InstallStep::Invite,
                        done: vec![InstallStep::Install],
                        updated_at: now,
                    })
                }
            }
        })
        .map_err(|error| Fail { error, step: None })?;
    ctx.store
        .journal(&ctx.id, JournalKind::Installed, vec![("version", version)])
        .map_err(|error| Fail { error, step: None })?;
    Ok(())
}

fn start_error(out: &Output) -> AdminError {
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

/// The folder and its files. A folder that exists without Admin's mark is not touched.
async fn prepare(
    ctx: &InstallCtx<'_>,
    rec: &ServerRecord,
    layout: &Layout,
    address: &AddressChoice,
    caddy_image: &str,
    sudo: bool,
) -> Result<(), AdminError> {
    let op = OpKind::Install;
    let dir = layout.dir.as_str();
    let marker_path = join(dir, templates::MARKER_FILE);
    if ctx.host.read_file(&marker_path).await?.is_none() && foreign_entries(ctx, dir, sudo).await? {
        return Err(AdminError::new(
            ErrorCode::NotAdminManaged,
            Some(dir.to_string()),
        ));
    }

    let vps = ctx.host.kind() == HostKind::Ssh;
    if vps {
        let data = join(dir, "data");
        let images = join(dir, "images");
        logged(
            ctx,
            op,
            &Cmd::new("install")
                .args(&["-d", "-m", "0750", dir, &data, &images])
                .sudo(sudo),
        )
        .await?;
        if sudo {
            // The user downloads the image there; the data stays the container's.
            if let Some(user) = rec.vps.as_ref().map(|v| v.user.as_str()) {
                logged(
                    ctx,
                    op,
                    &Cmd::new("chown").args(&[user, &images]).sudo(true),
                )
                .await?;
            }
        }
    }

    let proxy = if layout.caddy_service.is_some() {
        "caddy"
    } else {
        "external"
    };
    ctx.host
        .write_file(
            &marker_path,
            templates::marker(&rec.id, proxy).as_bytes(),
            0o644,
        )
        .await?;
    let compose = match address {
        AddressChoice::Caddy { domain, .. } => templates::compose_caddy(domain.trim(), caddy_image),
        AddressChoice::External { public_url } => {
            templates::compose_external(public_url.trim().trim_end_matches('/'))
        }
        AddressChoice::Home { port, .. } => templates::compose_home(short_id(&rec.id), *port),
    };
    ctx.host
        .write_file(&layout.compose_file, compose.as_bytes(), 0o644)
        .await?;
    if let AddressChoice::Caddy { domain, email } = address {
        let caddyfile = templates::caddyfile(domain.trim(), email.as_deref());
        ctx.host
            .write_file(&join(dir, "Caddyfile"), caddyfile.as_bytes(), 0o644)
            .await?;
    }
    // The key is the person's: an `.env` that is already there stays.
    let env_path = join(dir, ".env");
    if ctx.host.read_file(&env_path).await?.is_none() {
        ctx.host
            .write_file(&env_path, templates::env_line("").as_bytes(), 0o600)
            .await?;
    }
    if !vps {
        tokio::fs::create_dir_all(join(dir, "images"))
            .await
            .map_err(AdminError::io)?;
    }
    Ok(())
}

/// The fingerprint of the certificate the server made at home, as the pin of the record: hex,
/// no colons.
async fn read_fingerprint(
    ctx: &InstallCtx<'_>,
    compose: &Compose<'_>,
) -> Result<String, AdminError> {
    let cmd = compose.cmd(&[
        "exec",
        "-T",
        &compose.layout.service,
        "bookeeper-server",
        "fingerprint",
    ]);
    let deadline = Instant::now() + ctx.timeouts.health;
    loop {
        let out = run_logged(ctx.host, ctx.sink, &ctx.id, OpKind::Install, &cmd).await?;
        let pin = out
            .stdout
            .lines()
            .find_map(|l| l.trim().strip_prefix("Impronta del certificato:"))
            .map(|v| v.trim().replace(':', "").to_ascii_lowercase())
            .filter(|v| v.len() == 64 && v.chars().all(|c| c.is_ascii_hexdigit()));
        if let Some(pin) = pin {
            return Ok(pin);
        }
        if Instant::now() >= deadline {
            let e = command_failed(&out);
            return Err(AdminError::new(ErrorCode::StartFailed, e.detail()));
        }
        tokio::time::sleep(ctx.timeouts.poll).await;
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
    layout: &Layout,
    public_url: Option<&str>,
    pin: Option<[u8; 32]>,
    expected: &str,
) -> Result<(), AdminError> {
    let deadline = Instant::now() + ctx.timeouts.health;
    let same =
        |v: &str| v.trim().trim_start_matches('v') == expected.trim().trim_start_matches('v');
    let mut last = String::new();
    loop {
        match health_via(ctx.host, ctx.net, layout, public_url, pin).await {
            Ok(v) if same(&v) => return Ok(()),
            Ok(v) => last = format!("version {v}, expected {expected}"),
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
        tokio::time::sleep(ctx.timeouts.poll).await;
    }
}

// ---------------------------------------------------------------- the first invite

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredCode {
    code: String,
    started_at: String,
}

fn parse_code(stdout: &str) -> Option<String> {
    stdout
        .lines()
        .find_map(|l| l.trim().strip_prefix("Codice di setup:"))
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty() && c.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-'))
}

/// The link of the first invite: the setup code of the server, in a link that the phone and the
/// app for computers open. The code lives in the keychain with the start time of the container;
/// a server that started again has a new one.
pub async fn owner_invite(ctx: &InstallCtx<'_>, reissue: bool) -> Result<OwnerInvite, AdminError> {
    let rec = record(ctx)?;
    let public_url = rec
        .public_url
        .clone()
        .filter(|u| !u.trim().is_empty())
        .ok_or_else(|| AdminError::invalid("the server has no address yet"))?;
    let layout = rec
        .layout
        .clone()
        .ok_or_else(|| AdminError::invalid("the server is not installed yet"))?;
    let pin = rec.tls_pin.as_deref().and_then(api::parse_pin);

    if !ctx.net.setup_status(&public_url, pin).await? {
        return Err(AdminError::new(ErrorCode::SetupClosed, None));
    }

    let compose = Compose { layout: &layout };
    let started_at = container_started_at(ctx.host, &compose).await?;
    let key = account(&ctx.id, SecretKind::SetupCode);
    let link = |code: &str| OwnerInvite {
        url: format!("{}/#/setup?code={code}", public_url.trim_end_matches('/')),
        code: code.to_string(),
    };

    if !reissue {
        if let (Some(started), Some(saved)) = (&started_at, ctx.secrets.get(&key)?) {
            if let Ok(stored) = serde_json::from_str::<StoredCode>(&saved) {
                if &stored.started_at == started {
                    return Ok(link(&stored.code));
                }
            }
        }
    }

    let cmd = compose.cmd(&[
        "exec",
        "-T",
        &layout.service,
        "bookeeper-server",
        "setup-code",
    ]);
    // `run_logged` takes the code out of the lines of «Dettagli tecnici».
    let out = run_logged(ctx.host, ctx.sink, &ctx.id, OpKind::Install, &cmd).await?;
    if !out.success() {
        return Err(command_failed(&out));
    }
    let code = parse_code(&out.stdout).ok_or_else(|| {
        AdminError::new(
            ErrorCode::CommandFailed,
            Some("the server did not give a setup code".into()),
        )
    })?;
    let stored = StoredCode {
        code: code.clone(),
        started_at: started_at.unwrap_or_default(),
    };
    let json = serde_json::to_string(&stored).map_err(AdminError::io)?;
    ctx.secrets.set(&key, &json)?;
    Ok(link(&code))
}
