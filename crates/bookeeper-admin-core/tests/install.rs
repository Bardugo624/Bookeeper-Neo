use base64::Engine;
use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::host::{FakeHost, HostKind};
use bookeeper_admin_core::install::*;
use bookeeper_admin_core::model::*;
use bookeeper_admin_core::net::FakeNet;
use bookeeper_admin_core::progress::VecSink;
use bookeeper_admin_core::release::image_url;
use bookeeper_admin_core::secrets::{account, MemorySecrets, SecretKind, Secrets};
use bookeeper_admin_core::store::Store;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::time::Duration;

const BASE: &str = "https://u.test/v2";
const IMAGE: &[u8] = b"the image of the server";
const COMPOSE: &str = "docker compose -f /opt/bookeeper/compose.yaml -p bookeeper";
const UBUNTU: &str = "PRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nNAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\nVERSION_CODENAME=noble\nID=ubuntu\nUBUNTU_CODENAME=noble\n";

fn b64(s: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(s)
}

fn sha() -> String {
    hex::encode(Sha256::digest(IMAGE))
}

fn file_of(key: &str) -> String {
    format!("bookeeper-server-2.6.0-{key}.tar.gz")
}

/// A net that serves a signed release, with both architectures and the image bytes.
fn release_net(pubkey: &mut String) -> FakeNet {
    let manifest = json!({
        "version": "2.6.0",
        "pub_date": "2026-12-01T10:00:00Z",
        "notes": "n",
        "caddy_image": "caddy:2-alpine",
        "images": {
            "linux-amd64": {"file": file_of("linux-amd64"), "size": IMAGE.len(), "sha256": sha()},
            "linux-arm64": {"file": file_of("linux-arm64"), "size": IMAGE.len(), "sha256": sha()}
        }
    })
    .to_string();
    let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    *pubkey = b64(&kp.pk.to_box().unwrap().to_string());
    let sig = minisign::sign(
        Some(&kp.pk),
        &kp.sk,
        std::io::Cursor::new(manifest.as_bytes()),
        None,
        None,
    )
    .unwrap();
    let manifest_url = format!("{BASE}/server/2.6.0/server-manifest.json");
    FakeNet::new()
        .bytes(
            &format!("{BASE}/server/stable.json"),
            json!({"version": "2.6.0", "manifest": manifest_url})
                .to_string()
                .as_bytes(),
        )
        .bytes(&manifest_url, manifest.as_bytes())
        .bytes(
            &format!("{manifest_url}.sig"),
            b64(&sig.to_string()).as_bytes(),
        )
        .bytes(&image_url(BASE, "2.6.0", &file_of("linux-amd64")), IMAGE)
        .bytes(&image_url(BASE, "2.6.0", &file_of("linux-arm64")), IMAGE)
}

struct Rig {
    dir: tempfile::TempDir,
    store: Store,
    secrets: MemorySecrets,
    sink: VecSink,
    host: FakeHost,
    net: FakeNet,
    pubkey: String,
    id: ServerId,
    place: Place,
}

impl Rig {
    fn new(place: Place, address: Option<AddressChoice>) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("data")).unwrap();
        let id = new_server_id();
        let vps = (place == Place::Vps).then(|| Vps {
            host: "203.0.113.24".into(),
            port: 22,
            user: "root".into(),
        });
        let mut record = ServerRecord::new(id.clone(), "Libreria", place, vps);
        record.address = address;
        record.install = Some(InstallProgress {
            step: InstallStep::Install,
            done: vec![
                InstallStep::Where,
                InstallStep::Checks,
                InstallStep::Address,
            ],
            updated_at: now_iso(),
        });
        store.insert(record).unwrap();
        let mut pubkey = String::new();
        let net = release_net(&mut pubkey);
        Rig {
            dir,
            store,
            secrets: MemorySecrets::new(),
            sink: VecSink::new(),
            host: FakeHost::new(match place {
                Place::Local => HostKind::Local,
                Place::Vps => HostKind::Ssh,
            }),
            net,
            pubkey,
            id,
            place,
        }
    }

    fn caddy() -> Rig {
        Rig::new(
            Place::Vps,
            Some(AddressChoice::Caddy {
                domain: "libri.example.org".into(),
                email: Some("anna@example.org".into()),
            }),
        )
    }

    fn ctx(&self) -> InstallCtx<'_> {
        InstallCtx {
            host: &self.host,
            net: &self.net,
            sink: &self.sink,
            store: &self.store,
            secrets: &self.secrets,
            base: BASE,
            pubkey: Some(&self.pubkey),
            id: self.id.clone(),
            local_dir: (self.place == Place::Local)
                .then(|| self.dir.path().join("servers").join(&self.id)),
            timeouts: Timeouts {
                cert: Duration::from_millis(40),
                health: Duration::from_millis(40),
                poll: Duration::from_millis(5),
            },
        }
    }

    fn record(&self) -> ServerRecord {
        self.store.get(&self.id).unwrap()
    }

    /// A VPS where everything the install needs answers.
    fn script_vps(&self) {
        let h = &self.host;
        h.ok("id -u", "0\n");
        h.ok("uname -m", "x86_64\n");
        h.fail("ls -A", 2, "ls: cannot access: No such file or directory");
        h.ok("install -d", "");
        h.ok("sudo -n install -d", "");
        h.ok("sudo -n curl -fL", "");
        h.ok("sudo -n mv ", "");
        h.ok("sudo -n sha256sum ", &format!("{}  file\n", sha()));
        h.ok("docker load", "Loaded image: bookeeper-server:2.6.0\n");
        h.ok("docker tag", "");
        h.ok(&format!("{COMPOSE} pull"), "");
        h.ok(&format!("{COMPOSE} up -d"), "");
    }

    fn script_domain(&mut self) {
        let net = std::mem::take(&mut self.net);
        self.net = net
            .cert_for(
                "libri.example.org",
                CertInfo {
                    not_after: "2027-02-01T00:00:00Z".into(),
                    issuer: "Let’s Encrypt".into(),
                    sha256: "ab".into(),
                    webpki_valid: true,
                },
            )
            .health_seq(vec![Err(ErrorCode::ApiUnreachable), Ok("2.6.0")]);
    }

    /// The events as the page sees them: each step and state once, in order.
    fn steps(&self) -> Vec<(StepId, StepState)> {
        let mut out: Vec<(StepId, StepState)> = Vec::new();
        for e in self.sink.progress_events() {
            if out.last() != Some(&(e.step, e.state)) {
                out.push((e.step, e.state));
            }
        }
        out
    }

    fn installed_record(&self) {
        self.store
            .update(&self.id, |r| {
                r.public_url = Some("https://libri.example.org".into());
                r.layout = Some(Layout {
                    dir: "/opt/bookeeper".into(),
                    compose_file: "/opt/bookeeper/compose.yaml".into(),
                    project: "bookeeper".into(),
                    service: "server".into(),
                    image_ref: "bookeeper-server:current".into(),
                    caddy_service: Some("caddy".into()),
                    env_file: Some("/opt/bookeeper/.env".into()),
                    sudo: false,
                    marker: true,
                });
            })
            .unwrap();
    }
}

fn state_of(checks: &Checks, id: CheckId) -> &CheckItem {
    checks.items.iter().find(|i| i.id == id).unwrap()
}

// ---------------------------------------------------------------- the checks

#[tokio::test]
async fn local_checks_report_missing_docker() {
    let r = Rig::new(Place::Local, None);
    let checks = checks(&r.ctx()).await.unwrap();
    assert_eq!(checks.place, Place::Local);
    let docker = state_of(&checks, CheckId::Docker);
    assert_eq!(docker.state, CheckState::Problem);
    assert_eq!(docker.fix, Some(CheckFix::DownloadDocker));
    assert_eq!(
        state_of(&checks, CheckId::Compose).state,
        CheckState::Unknown
    );
    let ids: Vec<CheckId> = checks.items.iter().map(|i| i.id).collect();
    assert_eq!(
        ids,
        vec![
            CheckId::Docker,
            CheckId::Compose,
            CheckId::Port,
            CheckId::Disk,
            CheckId::System,
            CheckId::Arch,
            CheckId::Sharing
        ]
    );
    assert!(!checks.can_install_docker);
}

#[tokio::test]
async fn local_checks_pass_with_docker() {
    let r = Rig::new(Place::Local, None);
    r.host.ok("docker version", "27.1.0\n");
    r.host.ok("docker compose version", "2.29.1\n");
    let done = checks(&r.ctx()).await.unwrap();
    assert_eq!(state_of(&done, CheckId::Docker).state, CheckState::Ok);
    assert_eq!(state_of(&done, CheckId::Compose).state, CheckState::Ok);
    // A stopped engine is a problem with nothing to download.
    let off = Rig::new(Place::Local, None);
    off.host
        .fail("docker version", 1, "Cannot connect to the Docker daemon");
    let checks = checks(&off.ctx()).await.unwrap();
    let docker = state_of(&checks, CheckId::Docker);
    assert_eq!(docker.state, CheckState::Problem);
    assert_eq!(docker.fix, None);
}

#[tokio::test]
async fn a_busy_home_port_suggests_the_next_free_one() {
    let busy = std::net::TcpListener::bind(("0.0.0.0", 7842));
    let r = Rig::new(Place::Local, None);
    let checks = checks(&r.ctx()).await.unwrap();
    let port = state_of(&checks, CheckId::Port);
    match busy {
        Ok(_guard) => {
            assert_eq!(port.state, CheckState::Problem);
            assert_eq!(port.fix, Some(CheckFix::ChangePort));
            let suggested = match port.params.get("suggested") {
                Some(Param::Int(n)) => *n,
                other => panic!("no suggested port: {other:?}"),
            };
            assert!(suggested >= 7843);
        }
        // Something else on this computer has it: the check is about that.
        Err(_) => assert_eq!(port.state, CheckState::Problem),
    }
}

fn script_ubuntu(h: &FakeHost) {
    h.ok("cat /etc/os-release", UBUNTU);
    h.ok("uname -m", "x86_64\n");
    h.ok("id -u", "0\n");
    h.ok("ss -H", "");
    h.ok(
        "df -Pk /opt",
        "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/vda1 41152736 9000000 30000000 24% /\n",
    );
}

#[tokio::test]
async fn vps_checks_offer_docker_on_ubuntu() {
    let r = Rig::new(Place::Vps, None);
    script_ubuntu(&r.host);
    let checks = checks(&r.ctx()).await.unwrap();
    assert_eq!(checks.os.as_deref(), Some("Ubuntu 24.04"));
    assert_eq!(checks.arch, Some(Arch::Amd64));
    assert!(checks.can_install_docker);
    let ids: Vec<CheckId> = checks.items.iter().map(|i| i.id).collect();
    assert_eq!(
        ids,
        vec![
            CheckId::System,
            CheckId::Arch,
            CheckId::Root,
            CheckId::Docker,
            CheckId::Compose,
            CheckId::Ports,
            CheckId::Port,
            CheckId::Disk,
            CheckId::Existing
        ]
    );
    let docker = state_of(&checks, CheckId::Docker);
    assert_eq!(docker.state, CheckState::Problem);
    assert_eq!(docker.fix, Some(CheckFix::InstallDocker));
    assert_eq!(state_of(&checks, CheckId::System).state, CheckState::Ok);
    assert_eq!(state_of(&checks, CheckId::Root).state, CheckState::Ok);
    assert_eq!(state_of(&checks, CheckId::Ports).state, CheckState::Ok);
    let disk = state_of(&checks, CheckId::Disk);
    assert_eq!(disk.state, CheckState::Ok);
    assert_eq!(
        disk.params.get("free"),
        Some(&Param::Int(30_000_000 * 1024))
    );
    assert_eq!(state_of(&checks, CheckId::Existing).state, CheckState::Ok);
}

#[tokio::test]
async fn vps_checks_on_another_system_do_not_offer_docker() {
    let r = Rig::new(Place::Vps, None);
    r.host.ok(
        "cat /etc/os-release",
        "ID=fedora\nNAME=Fedora\nVERSION_ID=40\n",
    );
    r.host.ok("uname -m", "aarch64\n");
    r.host.ok("id -u", "0\n");
    let checks = checks(&r.ctx()).await.unwrap();
    assert!(!checks.can_install_docker);
    assert_eq!(checks.arch, Some(Arch::Arm64));
    assert_eq!(state_of(&checks, CheckId::Docker).fix, None);
    assert_eq!(
        state_of(&checks, CheckId::Docker).state,
        CheckState::Problem
    );
}

#[tokio::test]
async fn vps_checks_refuse_an_unknown_arch() {
    let r = Rig::new(Place::Vps, None);
    r.host.ok("cat /etc/os-release", UBUNTU);
    r.host.ok("uname -m", "riscv64\n");
    r.host.ok("id -u", "0\n");
    let checks = checks(&r.ctx()).await.unwrap();
    let arch = state_of(&checks, CheckId::Arch);
    assert_eq!(arch.state, CheckState::Problem);
    assert_eq!(
        arch.params.get("arch"),
        Some(&Param::Text("riscv64".into()))
    );
    assert_eq!(checks.arch, None);
}

#[tokio::test]
async fn busy_ports_suggest_external() {
    let r = Rig::new(Place::Vps, None);
    r.host.ok("cat /etc/os-release", UBUNTU);
    r.host.ok("uname -m", "x86_64\n");
    r.host.ok("id -u", "0\n");
    r.host.ok(
        "ss -H -ltnp",
        "LISTEN 0 511 0.0.0.0:80 0.0.0.0:* users:((\"nginx\",pid=812,fd=6))\n\
         LISTEN 0 511 [::]:443 [::]:* users:((\"nginx\",pid=812,fd=7))\n\
         LISTEN 0 128 0.0.0.0:22 0.0.0.0:* users:((\"sshd\",pid=1,fd=3))\n",
    );
    let checks = checks(&r.ctx()).await.unwrap();
    let ports = state_of(&checks, CheckId::Ports);
    assert_eq!(ports.state, CheckState::Problem);
    assert_eq!(ports.fix, Some(CheckFix::UseExternal));
    assert_eq!(ports.params.get("by"), Some(&Param::Text("nginx".into())));
    assert_eq!(state_of(&checks, CheckId::Port).state, CheckState::Ok);
}

#[tokio::test]
async fn an_existing_bookeeper_suggests_adopt() {
    let r = Rig::new(Place::Vps, None);
    script_ubuntu(&r.host);
    r.host.ok(
        "docker ps -a",
        "{\"ID\":\"9f8e\",\"Image\":\"bookeeper-server:deploy\",\"State\":\"running\"}\n",
    );
    r.host.ok(
        "docker inspect 9f8e",
        &json!([{"Config": {"Image": "bookeeper-server:deploy", "Env": [],
            "Labels": {
                "com.docker.compose.project": "bookeeper",
                "com.docker.compose.project.working_dir": "/opt/bookeeper",
                "com.docker.compose.project.config_files": "/opt/bookeeper/docker-compose.yml",
                "com.docker.compose.service": "bookeeper"}}}])
        .to_string(),
    );
    let checks = checks(&r.ctx()).await.unwrap();
    let existing = state_of(&checks, CheckId::Existing);
    assert_eq!(existing.state, CheckState::Problem);
    assert_eq!(existing.fix, Some(CheckFix::Adopt));
    assert_eq!(
        existing.params.get("dir"),
        Some(&Param::Text("/opt/bookeeper".into()))
    );
}

#[tokio::test]
async fn a_folder_without_the_mark_suggests_adopt_too() {
    let r = Rig::new(Place::Vps, None);
    script_ubuntu(&r.host);
    r.host.ok("ls -A /opt/bookeeper", "docker-compose.yml\n");
    let checks = checks(&r.ctx()).await.unwrap();
    assert_eq!(
        state_of(&checks, CheckId::Existing).fix,
        Some(CheckFix::Adopt)
    );
}

#[tokio::test]
async fn the_domain_is_compared_with_the_vps_address() {
    let r = Rig::caddy();
    r.host.ok("id -u", "0\n");
    r.host.ok(
        "ss -H -ltnp",
        "LISTEN 0 511 0.0.0.0:80 0.0.0.0:* users:((\"apache2\",pid=9,fd=4))\n",
    );
    let mut r = r;
    r.net = FakeNet::new()
        .resolve_to("libri.example.org", &["203.0.113.24"])
        .resolve_to("altro.example.org", &["198.51.100.7"]);
    let here = check_domain(&r.ctx(), "libri.example.org").await.unwrap();
    assert!(here.points_here);
    assert_eq!(here.addresses, vec!["203.0.113.24"]);
    assert_eq!(here.port80, PortState::Busy);
    assert_eq!(here.port443, PortState::Free);
    assert_eq!(here.busy_by.as_deref(), Some("apache2"));
    let elsewhere = check_domain(&r.ctx(), "altro.example.org").await.unwrap();
    assert!(!elsewhere.points_here);
    let nowhere = check_domain(&r.ctx(), "mai.example.org").await.unwrap();
    assert!(!nowhere.points_here && nowhere.addresses.is_empty());
    let bad = check_domain(&r.ctx(), "not a domain").await.unwrap_err();
    assert_eq!(bad.code(), ErrorCode::InvalidInput);
}

// ---------------------------------------------------------------- Docker

#[tokio::test]
async fn docker_install_runs_the_three_steps() {
    let r = Rig::new(Place::Vps, None);
    r.host.ok("cat /etc/os-release", UBUNTU);
    r.host.ok("id -u", "0\n");
    r.host.ok("", "");
    let outcome = install_docker(&r.ctx()).await;
    assert!(outcome.ok, "{outcome:?}");
    assert_eq!(
        r.steps(),
        vec![
            (StepId::DockerRepo, StepState::Running),
            (StepId::DockerRepo, StepState::Done),
            (StepId::DockerPackages, StepState::Running),
            (StepId::DockerPackages, StepState::Done),
            (StepId::DockerService, StepState::Running),
            (StepId::DockerService, StepState::Done),
        ]
    );
    let commands = r.host.commands();
    let at = |needle: &str| {
        commands
            .iter()
            .position(|c| c.contains(needle))
            .unwrap_or_else(|| panic!("{needle} not run: {commands:?}"))
    };
    assert!(
        at("https://download.docker.com/linux/ubuntu/gpg")
            < at("apt-get install -y docker-ce docker-ce-cli containerd.io docker-compose-plugin")
    );
    assert!(at("docker-compose-plugin") < at("systemctl enable --now docker"));
    let sources = String::from_utf8(
        r.host
            .file("/etc/apt/sources.list.d/docker.sources")
            .unwrap()
            .0,
    )
    .unwrap();
    assert!(sources.contains("URIs: https://download.docker.com/linux/ubuntu\n"));
    assert!(sources.contains("Suites: noble\n"));
    assert!(r
        .sink
        .tech_lines()
        .iter()
        .any(|l| l.kind == TechKind::Cmd && l.text.contains("systemctl enable --now docker")));
}

#[tokio::test]
async fn docker_install_refuses_other_systems_and_stops_at_a_failed_step() {
    let r = Rig::new(Place::Vps, None);
    r.host
        .ok("cat /etc/os-release", "ID=fedora\nVERSION_ID=40\n");
    let outcome = install_docker(&r.ctx()).await;
    assert!(!outcome.ok);
    assert_eq!(outcome.error, Some(ErrorCode::UnsupportedOs));
    assert!(r.host.commands().iter().all(|c| !c.contains("apt-get")));

    let r = Rig::new(Place::Vps, None);
    r.host.ok("cat /etc/os-release", UBUNTU);
    r.host.ok("id -u", "1000\n");
    r.host.fail(
        "sudo -n env DEBIAN_FRONTEND=noninteractive apt-get install -y docker-ce",
        100,
        "E: Unable to locate package docker-ce\n",
    );
    r.host.ok("", "");
    let outcome = install_docker(&r.ctx()).await;
    assert_eq!(outcome.step, Some(StepId::DockerPackages));
    assert_eq!(outcome.error, Some(ErrorCode::CommandFailed));
    assert!(outcome.detail.unwrap().contains("Unable to locate package"));
    assert!(r.host.commands().iter().all(|c| !c.contains("systemctl")));
}

// ---------------------------------------------------------------- the run

#[tokio::test]
async fn caddy_install_runs_every_step_in_order() {
    let mut r = Rig::caddy();
    r.script_domain();
    r.script_vps();
    let outcome = run(&r.ctx()).await;
    assert!(outcome.ok, "{outcome:?}");

    let file = file_of("linux-amd64");
    let url = image_url(BASE, "2.6.0", &file);
    let images = "/opt/bookeeper/images";
    assert_eq!(
        r.host.commands(),
        vec![
            "id -u".to_string(),
            "uname -m".to_string(),
            "ls -A /opt/bookeeper".to_string(),
            "install -d -m 0750 /opt/bookeeper /opt/bookeeper/data /opt/bookeeper/images"
                .to_string(),
            format!("sudo -n install -d -m 0750 {images}"),
            format!("sudo -n curl -fL --retry 3 '-#' -o {images}/{file}.part {url}"),
            format!("sudo -n mv {images}/{file}.part {images}/{file}"),
            format!("sudo -n sha256sum {images}/{file}"),
            format!("docker load -i {images}/{file}"),
            "docker tag bookeeper-server:2.6.0 bookeeper-server:current".to_string(),
            format!("{COMPOSE} pull caddy"),
            format!("{COMPOSE} up -d"),
        ]
    );
    let running_done = |s: StepId| [(s, StepState::Running), (s, StepState::Done)];
    let mut expected = Vec::new();
    for s in [
        StepId::Prepare,
        StepId::Download,
        StepId::Verify,
        StepId::Load,
        StepId::Start,
        StepId::Certificate,
        StepId::Health,
    ] {
        expected.extend(running_done(s));
    }
    // Download and verify each have a pair; the fractions in between are not steps.
    assert_eq!(r.steps(), expected);
    assert!(r
        .net
        .calls()
        .contains(&"cert libri.example.org:443".to_string()));

    // The files, and what the record keeps.
    let compose = String::from_utf8(r.host.file("/opt/bookeeper/compose.yaml").unwrap().0).unwrap();
    assert!(compose.contains("BOOKEEPER_PUBLIC_URL: https://libri.example.org"));
    assert!(compose.contains("image: caddy:2-alpine"));
    let caddyfile = String::from_utf8(r.host.file("/opt/bookeeper/Caddyfile").unwrap().0).unwrap();
    assert!(caddyfile.starts_with("{\n\temail anna@example.org\n}"));
    let marker = r.host.file("/opt/bookeeper/.bookeeper-admin.json").unwrap();
    assert_eq!(marker.1, 0o644);
    assert!(String::from_utf8(marker.0).unwrap().contains(&r.id));
    let rec = r.record();
    let layout = rec.layout.unwrap();
    assert!(layout.marker && !layout.sudo);
    assert_eq!(layout.caddy_service.as_deref(), Some("caddy"));
    assert_eq!(layout.compose_file, "/opt/bookeeper/compose.yaml");
    assert_eq!(rec.public_url.as_deref(), Some("https://libri.example.org"));
    assert!(rec.operation.is_none());
    let progress = rec.install.unwrap();
    assert!(progress.done.contains(&InstallStep::Install));
    assert_eq!(progress.step, InstallStep::Invite);
    assert_eq!(rec.journal[0].kind, JournalKind::Installed);
}

#[tokio::test]
async fn install_with_a_web_server_of_the_person_skips_caddy_and_the_certificate() {
    let r = Rig::new(
        Place::Vps,
        Some(AddressChoice::External {
            public_url: "https://mobile.example.org".into(),
        }),
    );
    r.script_vps();
    r.host.ok(
        "curl -fsS --max-time 5 http://127.0.0.1:7842/api/v1/health",
        "{\"status\":\"ok\",\"version\":\"2.6.0\"}",
    );
    let outcome = run(&r.ctx()).await;
    assert!(outcome.ok, "{outcome:?}");
    assert!(r.steps().iter().all(|(s, _)| *s != StepId::Certificate));
    let commands = r.host.commands();
    assert!(commands.iter().all(|c| !c.contains("pull caddy")));
    assert!(r.host.file("/opt/bookeeper/Caddyfile").is_none());
    let compose = String::from_utf8(r.host.file("/opt/bookeeper/compose.yaml").unwrap().0).unwrap();
    assert!(compose.contains("127.0.0.1:7842:7842"));
    assert_eq!(r.record().layout.unwrap().caddy_service, None);
    assert_eq!(
        r.record().public_url.as_deref(),
        Some("https://mobile.example.org")
    );
}

#[tokio::test]
async fn install_resumes_after_the_saved_step() {
    let mut r = Rig::caddy();
    r.script_domain();
    r.script_vps();
    r.store
        .update(&r.id, |rec| {
            rec.operation = Some(OperationJournal {
                op: OpKind::Install,
                step: StepId::Verify,
                from: None,
                to: Some("2.6.0".into()),
                started_at: now_iso(),
            })
        })
        .unwrap();
    let outcome = run(&r.ctx()).await;
    assert!(outcome.ok, "{outcome:?}");
    let file = file_of("linux-amd64");
    assert_eq!(
        r.host.commands(),
        vec![
            "id -u".to_string(),
            "uname -m".to_string(),
            format!("docker load -i /opt/bookeeper/images/{file}"),
            "docker tag bookeeper-server:2.6.0 bookeeper-server:current".to_string(),
            format!("{COMPOSE} pull caddy"),
            format!("{COMPOSE} up -d"),
        ]
    );
    // The page still sees the first steps as done.
    assert_eq!(r.steps()[0], (StepId::Prepare, StepState::Done));
    assert!(r.host.file("/opt/bookeeper/compose.yaml").is_none());
}

#[tokio::test]
async fn a_saved_step_of_another_version_starts_again() {
    let mut r = Rig::caddy();
    r.script_domain();
    r.script_vps();
    r.store
        .update(&r.id, |rec| {
            rec.operation = Some(OperationJournal {
                op: OpKind::Install,
                step: StepId::Start,
                from: None,
                to: Some("2.5.0".into()),
                started_at: now_iso(),
            })
        })
        .unwrap();
    assert!(run(&r.ctx()).await.ok);
    assert!(r
        .host
        .commands()
        .iter()
        .any(|c| c.starts_with("install -d")));
}

#[tokio::test]
async fn a_failed_download_keeps_the_done_steps() {
    let mut r = Rig::caddy();
    r.script_domain();
    // The answers of a prefix come in order: the failure first, then the rest.
    r.host.fail(
        "sudo -n curl -fL",
        22,
        "curl: (22) The requested URL returned error: 404\n",
    );
    r.script_vps();
    let outcome = run(&r.ctx()).await;
    assert!(!outcome.ok);
    assert_eq!(outcome.error, Some(ErrorCode::DownloadFailed));
    assert_eq!(outcome.step, Some(StepId::Download));
    let saved = r.record().operation.unwrap();
    assert_eq!((saved.op, saved.step), (OpKind::Install, StepId::Prepare));
    assert!(r.record().layout.is_none());
    assert!(r.steps().contains(&(StepId::Download, StepState::Failed)));

    // «Riprova»: the folder is not prepared a second time.
    let before = r.host.commands().len();
    let outcome = run(&r.ctx()).await;
    assert!(outcome.ok, "{outcome:?}");
    let again = &r.host.commands()[before..];
    assert!(
        again.iter().all(|c| !c.starts_with("install -d")),
        "{again:?}"
    );
    assert!(again.iter().any(|c| c.starts_with("sudo -n curl -fL")));
}

#[tokio::test]
async fn certificate_timeout_is_reported() {
    let r = Rig::caddy();
    r.script_vps();
    let outcome = run(&r.ctx()).await;
    assert!(!outcome.ok);
    assert_eq!(outcome.error, Some(ErrorCode::CertificateTimeout));
    assert_eq!(outcome.step, Some(StepId::Certificate));
    let calls = r.net.calls();
    assert!(calls.iter().filter(|c| c.starts_with("cert ")).count() >= 2);
    assert!(!calls.iter().any(|c| c.starts_with("health ")));
    assert_eq!(r.record().operation.unwrap().step, StepId::Start);
}

#[tokio::test]
async fn a_server_that_never_answers_is_a_health_timeout() {
    let mut r = Rig::caddy();
    r.script_domain();
    r.script_vps();
    r.net = std::mem::take(&mut r.net).health_seq(vec![Ok("2.5.0")]);
    let outcome = run(&r.ctx()).await;
    assert_eq!(outcome.error, Some(ErrorCode::HealthTimeout));
    assert_eq!(outcome.step, Some(StepId::Health));
    assert!(outcome.detail.unwrap().contains("2.5.0"));
}

#[tokio::test]
async fn home_install_reads_the_fingerprint() {
    let mut r = Rig::new(
        Place::Local,
        Some(AddressChoice::Home {
            lan_ip: "192.168.1.20".into(),
            port: 7843,
        }),
    );
    let key = match std::env::consts::ARCH {
        "x86_64" => "linux-amd64",
        "aarch64" => "linux-arm64",
        _ => return,
    };
    let project = format!("bookeeper-{}", short_id(&r.id));
    let dir = r.ctx().local_dir.unwrap();
    // The path as the code builds it (backslashes on Windows), quoted as `Cmd::display()` quotes it.
    let compose_file = dir.join("compose.yaml").display().to_string();
    let compose = format!(
        "docker compose -f {} -p {project}",
        bookeeper_admin_core::quote::sh(&compose_file)
    );
    r.host
        .ok("docker load", "Loaded image: bookeeper-server:2.6.0\n");
    r.host.ok("docker tag", "");
    r.host.ok(&format!("{compose} up -d"), "");
    r.host.ok(
        &format!("{compose} exec -T server bookeeper-server fingerprint"),
        &format!(
            "Impronta del certificato: {}\nFrase di verifica: gatto luna rosso\n",
            vec!["AB"; 32].join(":")
        ),
    );
    r.net = std::mem::take(&mut r.net).health_seq(vec![Ok("2.6.0")]);
    let outcome = run(&r.ctx()).await;
    assert!(outcome.ok, "{outcome:?}");

    let rec = r.record();
    assert_eq!(rec.tls_pin.as_deref(), Some("ab".repeat(32).as_str()));
    assert_eq!(rec.public_url.as_deref(), Some("https://192.168.1.20:7843"));
    let layout = rec.layout.unwrap();
    assert_eq!(layout.project, project);
    assert_eq!(layout.caddy_service, None);
    // No VPS commands and no Caddy: the image came by Admin, the file is on this computer.
    let commands = r.host.commands();
    assert!(
        commands
            .iter()
            .all(|c| !c.starts_with("curl") && !c.starts_with("id ") && !c.contains("caddy")),
        "{commands:?}"
    );
    assert!(dir.join("images").join(file_of(key)).is_file());
    assert!(r
        .net
        .calls()
        .contains(&"health https://192.168.1.20:7843".to_string()));
    assert!(r.steps().iter().all(|(s, _)| *s != StepId::Certificate));
    let written = String::from_utf8(r.host.file(&compose_file).unwrap().0).unwrap();
    assert!(written.contains("BOOKEEPER_TLS: self"));
    assert!(written.contains("\"7843:7842\""));
}

#[tokio::test]
async fn env_file_is_written_through_stdin_with_0600() {
    let mut r = Rig::caddy();
    r.script_domain();
    r.script_vps();
    assert!(run(&r.ctx()).await.ok);
    assert_eq!(
        r.host.file("/opt/bookeeper/.env"),
        Some((b"BOOKEEPER_GOOGLE_BOOKS_KEY=\n".to_vec(), 0o600))
    );
    // No command line carries a key: the file goes through `write_file`.
    assert!(r
        .host
        .commands()
        .iter()
        .all(|c| !c.contains("BOOKEEPER_GOOGLE_BOOKS_KEY")));

    // A key the person saved stays when the install is run again.
    let mut again = Rig::caddy();
    again.script_domain();
    again.script_vps();
    again
        .host
        .put_file("/opt/bookeeper/.bookeeper-admin.json", b"{}");
    again.host.put_file(
        "/opt/bookeeper/.env",
        b"BOOKEEPER_GOOGLE_BOOKS_KEY=AIza-mine\n",
    );
    assert!(run(&again.ctx()).await.ok);
    assert_eq!(
        again.host.file("/opt/bookeeper/.env").unwrap().0,
        b"BOOKEEPER_GOOGLE_BOOKS_KEY=AIza-mine\n"
    );
}

#[tokio::test]
async fn a_folder_without_marker_is_not_admin_managed() {
    let r = Rig::caddy();
    r.host
        .ok("ls -A /opt/bookeeper", "docker-compose.yml\n.env\n");
    r.script_vps();
    let outcome = run(&r.ctx()).await;
    assert!(!outcome.ok);
    assert_eq!(outcome.error, Some(ErrorCode::NotAdminManaged));
    assert_eq!(outcome.step, Some(StepId::Prepare));
    let commands = r.host.commands();
    assert!(commands.iter().all(|c| !c.starts_with("install -d")));
    assert!(r.host.file("/opt/bookeeper/compose.yaml").is_none());
    assert!(r
        .host
        .file("/opt/bookeeper/.bookeeper-admin.json")
        .is_none());
}

#[tokio::test]
async fn the_address_must_be_one_the_files_can_hold() {
    let r = Rig::new(
        Place::Vps,
        Some(AddressChoice::Caddy {
            domain: "libri.example.org\n    evil: yes".into(),
            email: None,
        }),
    );
    r.script_vps();
    let outcome = run(&r.ctx()).await;
    assert_eq!(outcome.error, Some(ErrorCode::InvalidInput));
    assert!(r.host.file("/opt/bookeeper/compose.yaml").is_none());
}

// ---------------------------------------------------------------- the first invite

const START: &str = "2026-11-30T10:00:00.123456789Z";

fn invite_rig() -> Rig {
    let mut r = Rig::caddy();
    r.installed_record();
    r.net = std::mem::take(&mut r.net).setup_seq(vec![true]);
    r.host.ok(&format!("{COMPOSE} ps -q server"), "cid1\n");
    r.host.ok("docker inspect -f", &format!("{START}\n"));
    r
}

fn setup_commands(r: &Rig) -> usize {
    r.host
        .commands()
        .iter()
        .filter(|c| c.ends_with("setup-code"))
        .count()
}

#[tokio::test]
async fn owner_invite_issues_and_stores_the_code() {
    let r = invite_rig();
    r.host.ok(
        &format!("{COMPOSE} exec -T server bookeeper-server setup-code"),
        "Codice di setup: K7Q2-ABCD-EFGH\n",
    );
    let invite = owner_invite(&r.ctx(), false).await.unwrap();
    assert_eq!(invite.code, "K7Q2-ABCD-EFGH");
    assert_eq!(
        invite.url,
        "https://libri.example.org/#/setup?code=K7Q2-ABCD-EFGH"
    );
    let stored = r
        .secrets
        .get(&account(&r.id, SecretKind::SetupCode))
        .unwrap()
        .unwrap();
    let stored: serde_json::Value = serde_json::from_str(&stored).unwrap();
    assert_eq!(
        stored,
        json!({"code": "K7Q2-ABCD-EFGH", "startedAt": START})
    );

    // The same server, still running: the same code, with no new one asked for.
    let again = owner_invite(&r.ctx(), false).await.unwrap();
    assert_eq!(again, invite);
    assert_eq!(setup_commands(&r), 1);
}

#[tokio::test]
async fn owner_invite_reissues_after_a_restart() {
    let r = invite_rig();
    r.host.ok(
        &format!("{COMPOSE} exec -T server bookeeper-server setup-code"),
        "Codice di setup: K7Q2-ABCD-EFGH\n",
    );
    r.host.ok(
        &format!("{COMPOSE} exec -T server bookeeper-server setup-code"),
        "Codice di setup: M4N5-PQRS-TUVW\n",
    );
    r.host.ok("docker inspect -f", "2026-11-30T12:00:00Z\n");
    assert_eq!(
        owner_invite(&r.ctx(), false).await.unwrap().code,
        "K7Q2-ABCD-EFGH"
    );
    // The container started again: the old code is not valid, so a new one is asked.
    let second = owner_invite(&r.ctx(), false).await.unwrap();
    assert_eq!(second.code, "M4N5-PQRS-TUVW");
    let stored = r
        .secrets
        .get(&account(&r.id, SecretKind::SetupCode))
        .unwrap()
        .unwrap();
    assert!(stored.contains("M4N5-PQRS-TUVW") && stored.contains("2026-11-30T12:00:00Z"));
    assert_eq!(setup_commands(&r), 2);
}

#[tokio::test]
async fn owner_invite_can_be_asked_again_by_hand() {
    let r = invite_rig();
    r.host.ok(
        &format!("{COMPOSE} exec -T server bookeeper-server setup-code"),
        "Codice di setup: K7Q2-ABCD-EFGH\n",
    );
    r.host.ok(
        &format!("{COMPOSE} exec -T server bookeeper-server setup-code"),
        "Codice di setup: M4N5-PQRS-TUVW\n",
    );
    owner_invite(&r.ctx(), false).await.unwrap();
    assert_eq!(
        owner_invite(&r.ctx(), true).await.unwrap().code,
        "M4N5-PQRS-TUVW"
    );
}

#[tokio::test]
async fn owner_invite_after_setup_is_setup_closed() {
    let mut r = invite_rig();
    r.net = FakeNet::new().setup_seq(vec![false]);
    let err = owner_invite(&r.ctx(), false).await.unwrap_err();
    assert_eq!(err.code(), ErrorCode::SetupClosed);
    assert_eq!(setup_commands(&r), 0);
    assert!(r
        .secrets
        .get(&account(&r.id, SecretKind::SetupCode))
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn the_setup_code_never_reaches_tech_lines() {
    let r = invite_rig();
    r.host.ok(
        &format!("{COMPOSE} exec -T server bookeeper-server setup-code"),
        "Codice di setup: K7Q2-ABCD-EFGH\n",
    );
    let invite = owner_invite(&r.ctx(), false).await.unwrap();
    let lines = r.sink.tech_lines();
    assert!(!lines.is_empty());
    assert!(
        lines.iter().all(|l| !l.text.contains(&invite.code)),
        "{lines:?}"
    );
    assert!(lines.iter().any(|l| l.text.contains("‹codice›")));
}

#[tokio::test]
async fn installed_is_written_once() {
    let mut r = Rig::caddy();
    r.script_domain();
    r.script_vps();
    let outcome = run(&r.ctx()).await;
    assert!(outcome.ok, "{outcome:?}");
    let journal = r.record().journal;
    let installed: Vec<_> = journal
        .iter()
        .filter(|j| j.kind == JournalKind::Installed)
        .collect();
    assert_eq!(installed.len(), 1);
    assert!(installed[0]
        .params
        .iter()
        .any(|(k, v)| k == "version" && *v == Param::Text("2.6.0".into())));
}
