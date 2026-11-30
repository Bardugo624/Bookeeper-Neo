use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::host::{Cmd, Host};
use bookeeper_admin_core::ssh::testing::TestServer;
use bookeeper_admin_core::ssh::{
    connect, generate, install_public_key, load_private, remove_public_key, SshAuth, SshHost,
    SshTarget, Zeroizing,
};

fn password(p: &str) -> SshAuth {
    SshAuth::Password(Zeroizing::new(p.to_string()))
}

async fn with_password(s: &TestServer, sudo: bool) -> SshHost {
    connect(
        &s.target("root"),
        password("secret"),
        Some(&s.host_key_fingerprint()),
        sudo,
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn connect_with_password_runs_a_command() {
    let s = TestServer::start().await;
    s.ok("echo hello", "hello\n");
    let host = with_password(&s, false).await;
    let out = host.run(&Cmd::new("echo").arg("hello")).await.unwrap();
    assert_eq!((out.status, out.stdout.as_str()), (0, "hello\n"));
    s.fail("false", 3, "nope\n");
    let out = host.run(&Cmd::new("false")).await.unwrap();
    assert_eq!((out.status, out.stderr.as_str()), (3, "nope\n"));
    let pieces = std::sync::Mutex::new(String::new());
    let out = host
        .run_streaming(&Cmd::new("false"), &|t| pieces.lock().unwrap().push_str(t))
        .await
        .unwrap();
    assert_eq!(out.status, 3);
    assert_eq!(pieces.lock().unwrap().as_str(), "nope\n");
    assert_eq!(s.executed(), vec!["echo hello", "false", "false"]);
}

#[tokio::test]
async fn first_connection_reports_the_host_key() {
    let s = TestServer::start().await;
    let e = connect(&s.target("root"), password("secret"), None, false)
        .await
        .err()
        .unwrap();
    assert_eq!(e.code(), ErrorCode::SshHostKeyUnknown);
    let fp = e.detail().unwrap();
    assert!(fp.starts_with("SHA256:") && !fp.ends_with('='), "{fp}");
    assert_eq!(fp, s.host_key_fingerprint());
    // The password was never sent: nothing ran, and the server saw no login.
    assert!(s.executed().is_empty());
}

#[tokio::test]
async fn a_changed_host_key_is_refused() {
    let s = TestServer::start().await;
    let e = connect(
        &s.target("root"),
        password("secret"),
        Some("SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
        false,
    )
    .await
    .err()
    .unwrap();
    assert_eq!(e.code(), ErrorCode::SshHostKeyChanged);
    assert_eq!(e.detail().unwrap(), s.host_key_fingerprint());
}

#[tokio::test]
async fn wrong_password_is_auth_refused() {
    let s = TestServer::start().await;
    let e = connect(
        &s.target("root"),
        password("not-it"),
        Some(&s.host_key_fingerprint()),
        false,
    )
    .await
    .err()
    .unwrap();
    assert_eq!(e.code(), ErrorCode::SshAuthRefused);
    s.set_password("new-one");
    connect(
        &s.target("root"),
        password("new-one"),
        Some(&s.host_key_fingerprint()),
        false,
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn key_auth_works_after_install_public_key() {
    let s = TestServer::start().await;
    let key = generate("bookeeper-admin@test").unwrap();
    let fp = s.host_key_fingerprint();
    let target = s.target("root");
    let try_key = || {
        connect(
            &target,
            SshAuth::Key(key.private_openssh.clone()),
            Some(&fp),
            false,
        )
    };
    assert_eq!(
        try_key().await.err().unwrap().code(),
        ErrorCode::SshAuthRefused
    );
    let host = with_password(&s, false).await;
    install_public_key(&host, &key.public_line).await.unwrap();
    assert_eq!(s.authorized(), vec![key.public_line.clone()]);
    assert_eq!(s.file(".ssh/authorized_keys").unwrap().1, 0o600);
    assert_eq!(s.dir_mode(".ssh"), Some(0o700));
    let by_key = try_key().await.unwrap();
    s.ok("echo hi", "hi\n");
    assert_eq!(
        by_key
            .run(&Cmd::new("echo").arg("hi"))
            .await
            .unwrap()
            .stdout,
        "hi\n"
    );
}

#[tokio::test]
async fn install_public_key_does_not_duplicate() {
    let s = TestServer::start().await;
    let other = generate("someone@else").unwrap();
    s.set_authorized(&[&other.public_line]);
    let key = generate("bookeeper-admin@test").unwrap();
    let host = with_password(&s, false).await;
    install_public_key(&host, &key.public_line).await.unwrap();
    install_public_key(&host, &key.public_line).await.unwrap();
    // The same key with another comment is the same key.
    let renamed = key.public_line.replace("bookeeper-admin@test", "renamed");
    install_public_key(&host, &renamed).await.unwrap();
    assert_eq!(s.authorized(), vec![other.public_line, key.public_line]);
}

#[tokio::test]
async fn remove_public_key_keeps_other_lines() {
    let s = TestServer::start().await;
    let a = generate("a@x").unwrap();
    let b = generate("b@x").unwrap();
    let c = generate("c@x").unwrap();
    s.set_authorized(&[
        &a.public_line,
        "# a comment",
        &b.public_line,
        &c.public_line,
    ]);
    let host = with_password(&s, false).await;
    remove_public_key(&host, &b.public_line).await.unwrap();
    assert_eq!(
        s.authorized(),
        vec![a.public_line.clone(), "# a comment".into(), c.public_line]
    );
    // Removing what is not there changes nothing, and no file is no error.
    remove_public_key(&host, &b.public_line).await.unwrap();
    assert_eq!(s.authorized().len(), 3);
    let empty = TestServer::start().await;
    let host = with_password(&empty, false).await;
    remove_public_key(&host, &a.public_line).await.unwrap();
}

#[tokio::test]
async fn write_file_goes_through_stdin() {
    let s = TestServer::start().await;
    let host = with_password(&s, false).await;
    let secret = "GOOGLE_BOOKS_KEY=AIzaSyVerySecret\n";
    host.write_file("/opt/bookeeper/.env", secret.as_bytes(), 0o640)
        .await
        .unwrap();
    let (bytes, mode) = s.file("/opt/bookeeper/.env").unwrap();
    assert_eq!((bytes.as_slice(), mode), (secret.as_bytes(), 0o640));
    assert_eq!(s.dir_mode("/opt/bookeeper"), Some(0o700));
    for line in s.executed() {
        assert!(!line.contains("AIzaSy"), "{line}");
    }
    assert_eq!(
        host.read_file("/opt/bookeeper/.env").await.unwrap(),
        Some(secret.as_bytes().to_vec())
    );
    assert_eq!(host.read_file("/opt/bookeeper/nope").await.unwrap(), None);
    // Bytes that are not text survive.
    let raw = vec![0u8, 255, 10, 13, 0, 7];
    host.write_file("/opt/bookeeper/raw.bin", &raw, 0o600)
        .await
        .unwrap();
    assert_eq!(s.file("/opt/bookeeper/raw.bin").unwrap().0, raw);
}

#[tokio::test]
async fn sudo_prefixes_commands() {
    let s = TestServer::start().await;
    let host = with_password(&s, true).await;
    host.run(&Cmd::new("docker").arg("ps").sudo(true))
        .await
        .unwrap();
    host.run(&Cmd::new("uname").arg("-m")).await.unwrap();
    host.write_file("/opt/x/y", b"1", 0o600).await.unwrap();
    // The home of the user is not touched with sudo.
    host.write_file("note", b"2", 0o600).await.unwrap();
    let got = s.executed();
    assert_eq!(got[0], "sudo -n docker ps");
    assert_eq!(got[1], "uname -m");
    assert!(got[2].starts_with("sudo -n sh -c "), "{}", got[2]);
    assert_eq!(got[3], "sudo -n chmod 600 /opt/x/y");
    assert!(got[4].starts_with("sh -c "), "{}", got[4]);

    let root = TestServer::start().await;
    let host = with_password(&root, false).await;
    host.run(&Cmd::new("docker").arg("ps").sudo(true))
        .await
        .unwrap();
    assert_eq!(root.executed(), vec!["docker ps"]);
}

#[tokio::test]
async fn generate_makes_an_ed25519_key_with_comment() {
    let k = generate("bookeeper-admin@portatile").unwrap();
    assert_eq!(k.algo, "ed25519");
    assert!(k.public_line.starts_with("ssh-ed25519 "));
    assert!(k.public_line.ends_with(" bookeeper-admin@portatile"));
    assert!(k.fingerprint.starts_with("SHA256:") && !k.fingerprint.ends_with('='));
    assert!(k
        .private_openssh
        .starts_with("-----BEGIN OPENSSH PRIVATE KEY-----"));
    // What was written reads back as the same key.
    let again = load_private(&k.private_openssh, None).unwrap();
    assert_eq!(again.fingerprint, k.fingerprint);
    assert_eq!(again.public_line, k.public_line);
    assert_ne!(generate("x").unwrap().fingerprint, k.fingerprint);
}

/// An OpenSSH key, ed25519, with the passphrase "correct horse".
fn encrypted_key() -> String {
    use russh::keys::{Algorithm, PrivateKey};
    let mut key =
        PrivateKey::random(&mut russh::keys::key::safe_rng(), Algorithm::Ed25519).unwrap();
    key.set_comment("sealed@test");
    let sealed = key
        .encrypt(&mut russh::keys::key::safe_rng(), "correct horse")
        .unwrap();
    sealed
        .to_openssh(russh::keys::ssh_key::LineEnding::LF)
        .unwrap()
        .to_string()
}

#[test]
fn load_private_with_passphrase() {
    let text = encrypted_key();
    let k = load_private(&text, Some("correct horse")).unwrap();
    assert_eq!(k.algo, "ed25519");
    assert!(k.public_line.ends_with(" sealed@test"));
    // The key kept in the keychain is the plain one.
    assert!(load_private(&k.private_openssh, None).is_ok());
    assert_eq!(
        load_private("this is not a key", None).unwrap_err().code(),
        ErrorCode::SshKeyFileInvalid
    );
    assert_eq!(
        load_private("", None).unwrap_err().code(),
        ErrorCode::SshKeyFileInvalid
    );
}

#[test]
fn load_private_wrong_passphrase_is_reported() {
    let text = encrypted_key();
    for phrase in [None, Some(""), Some("wrong")] {
        assert_eq!(
            load_private(&text, phrase).unwrap_err().code(),
            ErrorCode::SshKeyPassphrase,
            "{phrase:?}"
        );
    }
}

#[tokio::test]
async fn a_closed_port_is_unreachable() {
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let e = connect(
        &SshTarget {
            host: "127.0.0.1".into(),
            port,
            user: "root".into(),
        },
        password("x"),
        None,
        false,
    )
    .await
    .err()
    .unwrap();
    assert_eq!(e.code(), ErrorCode::SshUnreachable);
}

// `stdin_copy_is_wiped`: the copy russh needs is made inside `exec` and zeroized right
// after the send; it never leaves the function, so a test cannot observe it. What a test
// can prove is that stdin still arrives intact through that path.
#[tokio::test]
async fn stdin_still_arrives_with_the_wiped_copy() {
    let s = TestServer::start().await;
    let host = with_password(&s, false).await;
    host.write_file("f.txt", b"payload", 0o600).await.unwrap();
    assert_eq!(s.file("f.txt").unwrap().0, b"payload");
}
