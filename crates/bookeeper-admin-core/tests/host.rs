#[cfg(unix)]
use bookeeper_admin_core::host::LocalHost;
use bookeeper_admin_core::host::{Cmd, FakeHost, Host, HostKind, Output};

#[tokio::test]
async fn fake_host_answers_by_prefix_in_order() {
    let h = FakeHost::new(HostKind::Ssh);
    h.ok("docker version", "27.0\n");
    h.fail("docker compose", 1, "no plugin");
    h.ok("uname", "x86_64\n").ok("uname", "aarch64\n");

    let v = h
        .run(&Cmd::new("docker").args(&["version", "--format", "{{.Server.Version}}"]))
        .await
        .unwrap();
    assert_eq!((v.status, v.stdout.as_str()), (0, "27.0\n"));
    let c = h
        .run(&Cmd::new("docker").args(&["compose", "version"]))
        .await
        .unwrap();
    assert_eq!((c.status, c.stderr.as_str()), (1, "no plugin"));
    let first = h.run(&Cmd::new("uname").arg("-m")).await.unwrap();
    let second = h.run(&Cmd::new("uname").arg("-m")).await.unwrap();
    let third = h.run(&Cmd::new("uname").arg("-m")).await.unwrap();
    assert_eq!(first.stdout, "x86_64\n");
    assert_eq!(second.stdout, "aarch64\n");
    assert_eq!(third.stdout, "aarch64\n", "the last answer stays");
    assert_eq!(h.commands().len(), 5);
    assert_eq!(
        h.commands()[0],
        "docker version --format '{{.Server.Version}}'"
    );
}

#[tokio::test]
async fn fake_host_without_an_answer_says_127() {
    let h = FakeHost::new(HostKind::Local);
    let o = h.run(&Cmd::new("nothing")).await.unwrap();
    assert_eq!(o.status, 127);
    assert_eq!(h.kind(), HostKind::Local);
}

#[tokio::test]
async fn fake_host_the_first_matching_on_answers() {
    let h = FakeHost::new(HostKind::Ssh);
    h.on(
        "docker",
        Output {
            status: 0,
            stdout: "general".into(),
            stderr: String::new(),
        },
    );
    h.ok("docker ps", "specific");
    let o = h.run(&Cmd::new("docker").arg("ps")).await.unwrap();
    assert_eq!(o.stdout, "general");
}

#[tokio::test]
async fn fake_host_streams_stderr_and_keeps_files() {
    let h = FakeHost::new(HostKind::Ssh);
    h.fail("curl", 0, "###### 100%");
    let seen = std::sync::Mutex::new(String::new());
    h.run_streaming(&Cmd::new("curl").arg("-#"), &|s| {
        seen.lock().unwrap().push_str(s)
    })
    .await
    .unwrap();
    assert_eq!(*seen.lock().unwrap(), "###### 100%");

    assert_eq!(h.file("/a"), None);
    h.write_file("/a", b"secret", 0o600).await.unwrap();
    assert_eq!(h.file("/a"), Some((b"secret".to_vec(), 0o600)));
    assert_eq!(h.read_file("/a").await.unwrap(), Some(b"secret".to_vec()));
    assert_eq!(h.read_file("/b").await.unwrap(), None);
    h.put_file("/b", b"x");
    assert_eq!(h.read_file("/b").await.unwrap(), Some(b"x".to_vec()));
}

#[test]
fn display_puts_sudo_first_quotes_and_never_shows_stdin() {
    let c = Cmd::new("docker")
        .args(&["compose", "-f", "/opt/my dir/compose.yaml", "up", "-d"])
        .sudo(true);
    assert_eq!(
        c.display(),
        "sudo -n docker compose -f '/opt/my dir/compose.yaml' up -d"
    );
    let c = Cmd::new("sh")
        .args(&["-c", "cat > \"$1\""])
        .stdin(b"TOPSECRET".to_vec());
    assert_eq!(c.display(), "sh -c 'cat > \"$1\"'");
    assert!(!c.display().contains("TOPSECRET"));
    assert!(!format!("{c:?}").contains("TOPSECRET"));
}

#[cfg(unix)]
#[tokio::test]
async fn local_host_runs_commands() {
    let h = LocalHost::new();
    let o = h.run(&Cmd::new("echo").arg("ciao")).await.unwrap();
    assert_eq!((o.status, o.stdout.as_str()), (0, "ciao\n"));
    let o = h
        .run(&Cmd::new("cat").stdin(b"dal stdin".to_vec()))
        .await
        .unwrap();
    assert_eq!(o.stdout, "dal stdin");
    let o = h
        .run(&Cmd::new("sh").args(&["-c", "echo no >&2; exit 3"]))
        .await
        .unwrap();
    assert_eq!((o.status, o.stderr.as_str()), (3, "no\n"));
    let o = h
        .run(&Cmd::new("definitely-not-a-program-xyz"))
        .await
        .unwrap();
    assert_eq!(o.status, 127);
    let slow = Cmd::new("sleep")
        .arg("5")
        .timeout(std::time::Duration::from_millis(100));
    assert!(h.run(&slow).await.is_err());
}

#[cfg(unix)]
#[tokio::test]
async fn local_host_writes_files_with_the_mode() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub/secret.env");
    let p = path.to_str().unwrap();
    let h = LocalHost::new();
    h.write_file(p, b"KEY=1", 0o600).await.unwrap();
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    h.write_file(p, b"KEY=2", 0o644).await.unwrap();
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o644
    );
    assert_eq!(h.read_file(p).await.unwrap(), Some(b"KEY=2".to_vec()));
    assert_eq!(
        h.read_file(dir.path().join("none").to_str().unwrap())
            .await
            .unwrap(),
        None
    );
}
