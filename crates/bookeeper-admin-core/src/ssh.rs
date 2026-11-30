//! SSH to a VPS: connection, keys, the Host over SSH and the test server.
//!
//! The host key is checked before anything secret is sent: with no known fingerprint the
//! connection stops with `ssh_host_key_unknown` (the fingerprint is in the detail), with a
//! different one with `ssh_host_key_changed`. It is never accepted in silence.

use crate::error::{AdminError, ErrorCode};
use crate::host::{Cmd, Host, HostKind, Output};
use crate::quote;
use async_trait::async_trait;
use russh::client;
use russh::keys::{Algorithm, HashAlg, PrivateKey, PrivateKeyWithHashAlg};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub use zeroize::Zeroizing;

/// How long the connection (TCP and handshake) may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long the authentication may take.
const AUTH_TIMEOUT: Duration = Duration::from_secs(30);

/// The script `write_file` runs: the content comes from the standard input, never from
/// the arguments. `$1` is the path.
pub const WRITE_SCRIPT: &str = r#"umask 077; mkdir -p "$(dirname "$1")"; cat > "$1""#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshTarget {
    pub host: String,
    pub port: u16,
    pub user: String,
}

pub enum SshAuth {
    Password(Zeroizing<String>),
    /// The private key, OpenSSH format.
    Key(Zeroizing<String>),
}

impl std::fmt::Debug for SshAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SshAuth::Password(_) => f.write_str("SshAuth::Password(..)"),
            SshAuth::Key(_) => f.write_str("SshAuth::Key(..)"),
        }
    }
}

fn unreachable(e: impl std::fmt::Display) -> AdminError {
    AdminError::new(ErrorCode::SshUnreachable, Some(e.to_string()))
}

// ---- Keys ----

pub struct KeyPair {
    pub private_openssh: Zeroizing<String>,
    pub public_line: String,
    /// `SHA256:…`, as `ssh-keygen -l` shows it.
    pub fingerprint: String,
    /// `ed25519`, `rsa` or `ecdsa`.
    pub algo: String,
}

impl std::fmt::Debug for KeyPair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyPair")
            .field("fingerprint", &self.fingerprint)
            .field("algo", &self.algo)
            .finish()
    }
}

fn algo_name(k: &PrivateKey) -> Result<&'static str, AdminError> {
    match k.algorithm() {
        Algorithm::Ed25519 => Ok("ed25519"),
        Algorithm::Rsa { .. } => Ok("rsa"),
        Algorithm::Ecdsa { .. } => Ok("ecdsa"),
        other => Err(AdminError::new(
            ErrorCode::SshKeyFileInvalid,
            Some(format!("unsupported key type {other}")),
        )),
    }
}

fn pair_of(k: &PrivateKey) -> Result<KeyPair, AdminError> {
    let invalid = |e: &dyn std::fmt::Display| {
        AdminError::new(ErrorCode::SshKeyFileInvalid, Some(e.to_string()))
    };
    let algo = algo_name(k)?;
    let private_openssh = k
        .to_openssh(russh::keys::ssh_key::LineEnding::LF)
        .map_err(|e| invalid(&e))?;
    let mut public = k.public_key().clone();
    public.set_comment(k.comment().clone());
    let public_line = public.to_openssh().map_err(|e| invalid(&e))?;
    Ok(KeyPair {
        private_openssh: Zeroizing::new(private_openssh.to_string()),
        public_line,
        fingerprint: k.fingerprint(HashAlg::Sha256).to_string(),
        algo: algo.to_string(),
    })
}

/// A new ed25519 key with `comment`.
pub fn generate(comment: &str) -> Result<KeyPair, AdminError> {
    let mut key = PrivateKey::random(&mut russh::keys::key::safe_rng(), Algorithm::Ed25519)
        .map_err(|e| AdminError::io(format!("key generation: {e}")))?;
    key.set_comment(comment);
    pair_of(&key)
}

fn parse_private(text: &str, passphrase: Option<&str>) -> Result<PrivateKey, AdminError> {
    let invalid = || AdminError::new(ErrorCode::SshKeyFileInvalid, None);
    let needs_phrase = || AdminError::new(ErrorCode::SshKeyPassphrase, None);
    let phrase = passphrase.filter(|p| !p.is_empty());
    let trimmed = text.trim();
    if trimmed.contains("BEGIN OPENSSH PRIVATE KEY") {
        let key = PrivateKey::from_openssh(trimmed).map_err(|_| invalid())?;
        if key.is_encrypted() {
            let phrase = phrase.ok_or_else(needs_phrase)?;
            return key.decrypt(phrase).map_err(|_| needs_phrase());
        }
        return Ok(key);
    }
    match russh::keys::decode_secret_key(text, phrase) {
        Ok(k) => Ok(k),
        Err(russh::keys::Error::KeyIsEncrypted) => Err(needs_phrase()),
        Err(_) => Err(invalid()),
    }
}

/// A private key from its text. OpenSSH (and the older PEM forms): ed25519, rsa, ecdsa.
/// The `private_openssh` of the result is never encrypted.
pub fn load_private(text: &str, passphrase: Option<&str>) -> Result<KeyPair, AdminError> {
    pair_of(&parse_private(text, passphrase)?)
}

// ---- Connection ----

struct ClientHandler {
    known: Option<String>,
    seen: Arc<Mutex<Option<String>>>,
}

impl client::Handler for ClientHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        key: &russh::keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let fingerprint = match key {
            russh::keys::PublicKeyOrCertificate::PublicKey { key, .. } => {
                key.fingerprint(HashAlg::Sha256).to_string()
            }
            russh::keys::PublicKeyOrCertificate::Certificate(c) => {
                russh::keys::PublicKey::from(c.public_key().clone())
                    .fingerprint(HashAlg::Sha256)
                    .to_string()
            }
        };
        *self.seen.lock().unwrap_or_else(|p| p.into_inner()) = Some(fingerprint.clone());
        Ok(self.known.as_deref() == Some(fingerprint.as_str()))
    }
}

/// What a failed handshake means: the host key, when it was the reason.
fn handshake_error(
    e: russh::Error,
    seen: &Mutex<Option<String>>,
    known: Option<&str>,
) -> AdminError {
    let seen = seen.lock().unwrap_or_else(|p| p.into_inner()).clone();
    match (seen, known) {
        (Some(fp), None) => AdminError::new(ErrorCode::SshHostKeyUnknown, Some(fp)),
        (Some(fp), Some(k)) if fp != k => AdminError::new(ErrorCode::SshHostKeyChanged, Some(fp)),
        _ => unreachable(e),
    }
}

/// A connection to a VPS. Commands go through one `exec` channel each.
pub struct SshHost {
    handle: client::Handle<ClientHandler>,
    sudo: AtomicBool,
    fingerprint: String,
}

impl std::fmt::Debug for SshHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SshHost")
            .field("sudo", &self.sudo())
            .finish()
    }
}

/// Connects and authenticates. With no `known` fingerprint, or a different one, nothing
/// secret is sent: the error says what was seen.
pub async fn connect(
    t: &SshTarget,
    auth: SshAuth,
    known: Option<&str>,
    sudo: bool,
) -> Result<SshHost, AdminError> {
    // A bad key is the person's mistake: tell it before touching the network.
    let key = match &auth {
        SshAuth::Key(text) => Some(parse_private(text, None)?),
        SshAuth::Password(_) => None,
    };
    let seen = Arc::new(Mutex::new(None));
    let handler = ClientHandler {
        known: known.map(str::to_string),
        seen: seen.clone(),
    };
    let config = Arc::new(client::Config {
        keepalive_interval: Some(Duration::from_secs(30)),
        keepalive_max: 3,
        ..Default::default()
    });
    let connecting = client::connect(config, (t.host.as_str(), t.port), handler);
    let mut handle = match tokio::time::timeout(CONNECT_TIMEOUT, connecting).await {
        Err(_) => return Err(unreachable("timeout after 10 s")),
        Ok(Err(e)) => return Err(handshake_error(e, &seen, known)),
        Ok(Ok(h)) => h,
    };
    let fingerprint = seen
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
        .unwrap_or_default();

    let authenticating = async {
        match (&auth, key) {
            (SshAuth::Password(p), _) => handle
                .authenticate_password(t.user.as_str(), p.as_str())
                .await
                .map(|r| r.success()),
            (SshAuth::Key(_), Some(key)) => {
                let hash = if matches!(key.algorithm(), Algorithm::Rsa { .. }) {
                    handle.best_supported_rsa_hash().await?.flatten()
                } else {
                    None
                };
                handle
                    .authenticate_publickey(
                        t.user.as_str(),
                        PrivateKeyWithHashAlg::new(Arc::new(key), hash),
                    )
                    .await
                    .map(|r| r.success())
            }
            (SshAuth::Key(_), None) => Ok(false),
        }
    };
    match tokio::time::timeout(AUTH_TIMEOUT, authenticating).await {
        Err(_) => Err(unreachable("authentication timed out")),
        Ok(Err(e)) => Err(unreachable(e)),
        Ok(Ok(false)) => Err(AdminError::new(ErrorCode::SshAuthRefused, None)),
        Ok(Ok(true)) => Ok(SshHost {
            handle,
            sudo: AtomicBool::new(sudo),
            fingerprint,
        }),
    }
}

struct Raw {
    status: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl SshHost {
    pub fn sudo(&self) -> bool {
        self.sudo.load(Ordering::Relaxed)
    }

    pub fn set_sudo(&self, on: bool) {
        self.sudo.store(on, Ordering::Relaxed);
    }

    /// The fingerprint of the host key this connection was made against.
    pub fn host_fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// Whether the connection is gone.
    pub fn is_closed(&self) -> bool {
        self.handle.is_closed()
    }

    pub async fn close(&self) {
        let _ = self
            .handle
            .disconnect(russh::Disconnect::ByApplication, "", "en")
            .await;
    }

    /// The command line sent: `display()`, `sudo -n` only when this connection needs it.
    fn line(&self, cmd: &Cmd) -> String {
        let mut c = cmd.clone();
        c.sudo = cmd.sudo && self.sudo();
        let line = c.display();
        match &cmd.cwd {
            Some(dir) => format!("cd {} && {line}", quote::sh(dir)),
            None => line,
        }
    }

    async fn exec(
        &self,
        cmd: &Cmd,
        on_err: Option<&(dyn for<'a> Fn(&'a str) + Send + Sync)>,
    ) -> Result<Raw, AdminError> {
        let line = self.line(cmd);
        let work = async {
            let mut channel = self
                .handle
                .channel_open_session()
                .await
                .map_err(unreachable)?;
            channel.exec(true, line).await.map_err(unreachable)?;
            if let Some(input) = &cmd.stdin {
                // The copy russh needs is wiped as soon as it is sent.
                let mut copy = zeroize::Zeroizing::new(input.to_vec());
                let sent = channel.data(&copy[..]).await;
                zeroize::Zeroize::zeroize(&mut *copy);
                sent.map_err(unreachable)?;
            }
            channel.eof().await.map_err(unreachable)?;
            let mut raw = Raw {
                status: -1,
                stdout: Vec::new(),
                stderr: Vec::new(),
            };
            while let Some(msg) = channel.wait().await {
                match msg {
                    russh::ChannelMsg::Data { data } => raw.stdout.extend_from_slice(&data),
                    russh::ChannelMsg::ExtendedData { data, .. } => {
                        if let Some(f) = on_err {
                            f(&String::from_utf8_lossy(&data));
                        }
                        raw.stderr.extend_from_slice(&data);
                    }
                    russh::ChannelMsg::ExitStatus { exit_status } => {
                        raw.status = exit_status as i32;
                    }
                    russh::ChannelMsg::ExitSignal { signal_name, .. } => {
                        raw.status = 128;
                        raw.stderr
                            .extend_from_slice(format!("killed by {signal_name:?}").as_bytes());
                    }
                    russh::ChannelMsg::Close => break,
                    _ => {}
                }
            }
            Ok::<Raw, AdminError>(raw)
        };
        match tokio::time::timeout(cmd.timeout, work).await {
            Ok(r) => r,
            Err(_) => Err(AdminError::new(
                ErrorCode::CommandFailed,
                Some(format!("timeout after {} s", cmd.timeout.as_secs())),
            )),
        }
    }

    fn output(raw: Raw) -> Output {
        Output {
            status: raw.status,
            stdout: String::from_utf8_lossy(&raw.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&raw.stderr).into_owned(),
        }
    }

    /// A path in the home of the user stays in it: only absolute ones need `sudo`.
    fn sudo_for(&self, path: &str) -> bool {
        self.sudo() && path.starts_with('/')
    }
}

fn failed(what: &str, out: &Output) -> AdminError {
    AdminError::new(
        ErrorCode::CommandFailed,
        Some(format!("{what}: exit {} {}", out.status, out.stderr.trim())),
    )
}

#[async_trait]
impl Host for SshHost {
    fn kind(&self) -> HostKind {
        HostKind::Ssh
    }

    async fn run(&self, cmd: &Cmd) -> Result<Output, AdminError> {
        self.exec(cmd, None).await.map(Self::output)
    }

    async fn run_streaming(
        &self,
        cmd: &Cmd,
        on_err: &(dyn for<'a> Fn(&'a str) + Send + Sync),
    ) -> Result<Output, AdminError> {
        self.exec(cmd, Some(on_err)).await.map(Self::output)
    }

    async fn write_file(&self, path: &str, bytes: &[u8], mode: u32) -> Result<(), AdminError> {
        let sudo = self.sudo_for(path);
        let write = Cmd::new("sh")
            .args(&["-c", WRITE_SCRIPT, "sh", path])
            .stdin(bytes.to_vec())
            .sudo(sudo);
        let out = self.run(&write).await?;
        if !out.success() {
            return Err(failed("write", &out));
        }
        let chmod = Cmd::new("chmod")
            .arg(format!("{:o}", mode & 0o7777))
            .arg(path)
            .sudo(sudo);
        let out = self.run(&chmod).await?;
        if !out.success() {
            return Err(failed("chmod", &out));
        }
        Ok(())
    }

    async fn read_file(&self, path: &str) -> Result<Option<Vec<u8>>, AdminError> {
        let cat = Cmd::new("cat").arg(path).sudo(self.sudo_for(path));
        let raw = self.exec(&cat, None).await?;
        if raw.status == 0 {
            return Ok(Some(raw.stdout));
        }
        let out = Self::output(raw);
        if out.stderr.contains("No such file or directory") {
            return Ok(None);
        }
        Err(failed("read", &out))
    }
}

// ---- authorized_keys ----

const AUTHORIZED_KEYS: &str = ".ssh/authorized_keys";

/// `algorithm base64`, the part of a line that says which key it is.
fn key_part(line: &str) -> Option<(&str, &str)> {
    let words: Vec<&str> = line.split_whitespace().collect();
    // An `options` field may come first.
    words
        .windows(2)
        .find(|w| w[0].starts_with("ssh-") || w[0].starts_with("ecdsa-") || w[0].starts_with("sk-"))
        .map(|w| (w[0], w[1]))
}

fn same_key(line: &str, public_line: &str) -> bool {
    match (key_part(line), key_part(public_line)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// Puts `public_line` in `~/.ssh/authorized_keys` of the user: the folder 700, the file 600.
/// A line already there is not added twice, the others stay.
pub async fn install_public_key(host: &dyn Host, public_line: &str) -> Result<(), AdminError> {
    let public_line = public_line.trim();
    if key_part(public_line).is_none() {
        return Err(AdminError::invalid("public key"));
    }
    // The paths are the home of the user: the shell of the login starts there.
    for cmd in [
        Cmd::new("mkdir").args(&["-p", ".ssh"]),
        Cmd::new("chmod").args(&["700", ".ssh"]),
    ] {
        let out = host.run(&cmd).await?;
        if !out.success() {
            return Err(failed(&cmd.display(), &out));
        }
    }
    let current = host.read_file(AUTHORIZED_KEYS).await?.unwrap_or_default();
    let mut text = String::from_utf8_lossy(&current).into_owned();
    if text.lines().any(|l| same_key(l, public_line)) {
        return Ok(());
    }
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(public_line);
    text.push('\n');
    host.write_file(AUTHORIZED_KEYS, text.as_bytes(), 0o600)
        .await
}

/// Takes `public_line` out of `~/.ssh/authorized_keys`. The other lines stay as they are.
pub async fn remove_public_key(host: &dyn Host, public_line: &str) -> Result<(), AdminError> {
    let Some(current) = host.read_file(AUTHORIZED_KEYS).await? else {
        return Ok(());
    };
    let text = String::from_utf8_lossy(&current).into_owned();
    let kept: Vec<&str> = text.lines().filter(|l| !same_key(l, public_line)).collect();
    if kept.len() == text.lines().count() {
        return Ok(());
    }
    let mut out = kept.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    host.write_file(AUTHORIZED_KEYS, out.as_bytes(), 0o600)
        .await
}

// ---- The test server ----

#[cfg(any(test, feature = "testing"))]
pub mod testing {
    //! An SSH server in this process (`russh::server`), on `127.0.0.1` and a free port.
    //!
    //! It has its own ed25519 host key, a password, an in-memory file system (with the
    //! `authorized_keys` its authentication respects) that understands `cat >`, `cat`,
    //! `chmod`, `mkdir -p` and `dirname`, and a table of answers for any other command.

    use super::*;
    use russh::server::{self, Auth, Msg, Server as _, Session, VerifiedPublicKey};
    use russh::{Channel, ChannelId};
    use std::collections::{HashMap, VecDeque};
    use tokio::net::TcpListener;

    /// Where relative paths (the home of the user) live.
    const HOME: &str = "/home/test";

    #[derive(Default)]
    struct Fs {
        files: HashMap<String, (Vec<u8>, u32)>,
        dirs: HashMap<String, u32>,
    }

    struct Shared {
        password: Mutex<String>,
        keys_accepted: AtomicBool,
        /// Writes still allowed before they fail (negative: no limit).
        writes_left: std::sync::atomic::AtomicI64,
        fs: Mutex<Fs>,
        answers: Mutex<Vec<(String, VecDeque<Output>)>>,
        executed: Mutex<Vec<String>>,
    }

    fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        m.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn norm(path: &str) -> String {
        let full = if path.starts_with('/') {
            path.to_string()
        } else {
            format!("{HOME}/{path}")
        };
        let t = full.trim_end_matches('/');
        if t.is_empty() {
            "/".into()
        } else {
            t.to_string()
        }
    }

    fn parent(path: &str) -> String {
        match path.rfind('/') {
            Some(0) => "/".into(),
            Some(i) => path[..i].to_string(),
            None => ".".into(),
        }
    }

    /// The words of a command line, as a POSIX shell would split them (quotes only).
    fn words(line: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut cur = String::new();
        let mut started = false;
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\'' => {
                    started = true;
                    for c in chars.by_ref() {
                        if c == '\'' {
                            break;
                        }
                        cur.push(c);
                    }
                }
                '"' => {
                    started = true;
                    while let Some(c) = chars.next() {
                        match c {
                            '"' => break,
                            '\\' => {
                                if let Some(n) = chars.next() {
                                    cur.push(n);
                                }
                            }
                            c => cur.push(c),
                        }
                    }
                }
                '\\' => {
                    started = true;
                    if let Some(n) = chars.next() {
                        cur.push(n);
                    }
                }
                c if c.is_whitespace() => {
                    if started {
                        out.push(std::mem::take(&mut cur));
                        started = false;
                    }
                }
                c => {
                    started = true;
                    cur.push(c);
                }
            }
        }
        if started {
            out.push(cur);
        }
        out
    }

    fn reply(status: i32, stdout: &str, stderr: &str) -> Output {
        Output {
            status,
            stdout: stdout.to_string(),
            stderr: stderr.to_string(),
        }
    }

    impl Shared {
        fn builtin(&self, line: &str, stdin: &[u8]) -> Output {
            let mut rest = line;
            if let Some(i) = rest.find(" && ") {
                if rest.starts_with("cd ") {
                    rest = &rest[i + 4..];
                }
            }
            let rest = rest.strip_prefix("sudo -n ").unwrap_or(rest);
            let w = words(rest);
            let w: Vec<&str> = w.iter().map(String::as_str).collect();
            let mut fs = lock(&self.fs);
            match w.as_slice() {
                ["sh", "-c", script, "sh", path] if *script == WRITE_SCRIPT => {
                    let left = self.writes_left.load(Ordering::Relaxed);
                    if left == 0 {
                        return reply(1, "", "sh: write failed\n");
                    }
                    if left > 0 {
                        self.writes_left.store(left - 1, Ordering::Relaxed);
                    }
                    let dir = norm(&parent(&norm(path)));
                    let mut d = dir.as_str();
                    // `mkdir -p` under umask 077: new folders are 700.
                    let mut made = Vec::new();
                    while d != "/" && !fs.dirs.contains_key(d) {
                        made.push(d.to_string());
                        d = match d.rfind('/') {
                            Some(0) | None => "/",
                            Some(i) => &d[..i],
                        };
                    }
                    for m in made {
                        fs.dirs.insert(m, 0o700);
                    }
                    let path = norm(path);
                    let mode = fs.files.get(&path).map_or(0o600, |f| f.1);
                    fs.files.insert(path, (stdin.to_vec(), mode));
                    reply(0, "", "")
                }
                ["cat", path] => match fs.files.get(&norm(path)) {
                    Some((b, _)) => Output {
                        status: 0,
                        stdout: String::from_utf8_lossy(b).into_owned(),
                        stderr: String::new(),
                    },
                    None => reply(1, "", &format!("cat: {path}: No such file or directory\n")),
                },
                ["chmod", mode, path] => {
                    let Ok(mode) = u32::from_str_radix(mode, 8) else {
                        return reply(1, "", "chmod: invalid mode\n");
                    };
                    let p = norm(path);
                    if let Some(f) = fs.files.get_mut(&p) {
                        f.1 = mode;
                        reply(0, "", "")
                    } else if let Some(d) = fs.dirs.get_mut(&p) {
                        *d = mode;
                        reply(0, "", "")
                    } else {
                        reply(
                            1,
                            "",
                            &format!("chmod: {path}: No such file or directory\n"),
                        )
                    }
                }
                ["mkdir", "-p", path] => {
                    let mut d = norm(path);
                    while d != "/" && !fs.dirs.contains_key(&d) {
                        fs.dirs.insert(d.clone(), 0o755);
                        d = parent(&d);
                    }
                    reply(0, "", "")
                }
                ["dirname", path] => reply(0, &format!("{}\n", parent(&norm(path))), ""),
                ["id", "-u"] => reply(0, "0\n", ""),
                ["true"] => reply(0, "", ""),
                _ => reply(
                    127,
                    "",
                    &format!("{}: command not found\n", w.first().unwrap_or(&"")),
                ),
            }
        }

        fn run(&self, line: &str, stdin: &[u8]) -> Output {
            lock(&self.executed).push(line.to_string());
            {
                let mut answers = lock(&self.answers);
                if let Some((_, q)) = answers
                    .iter_mut()
                    .find(|(p, _)| line.starts_with(p.as_str()))
                {
                    return if q.len() > 1 {
                        q.pop_front().unwrap_or_default()
                    } else {
                        q.front().cloned().unwrap_or_default()
                    };
                }
            }
            self.builtin(line, stdin)
        }

        fn authorized_lines(&self) -> Vec<String> {
            let fs = lock(&self.fs);
            fs.files
                .get(&norm(AUTHORIZED_KEYS))
                .map(|(b, _)| {
                    String::from_utf8_lossy(b)
                        .lines()
                        .filter(|l| !l.trim().is_empty())
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        }
    }

    #[derive(Default)]
    struct Pending {
        command: Option<String>,
        stdin: Vec<u8>,
    }

    struct Handler {
        shared: Arc<Shared>,
        channels: HashMap<ChannelId, Pending>,
    }

    impl server::Handler for Handler {
        type Error = russh::Error;

        async fn auth_password(
            &mut self,
            _user: &str,
            password: &str,
        ) -> Result<Auth, Self::Error> {
            Ok(if *lock(&self.shared.password) == password {
                Auth::Accept
            } else {
                Auth::reject()
            })
        }

        async fn auth_publickey(
            &mut self,
            _user: &str,
            key: VerifiedPublicKey<'_>,
        ) -> Result<Auth, Self::Error> {
            if !self.shared.keys_accepted.load(Ordering::Relaxed) {
                return Ok(Auth::reject());
            }
            let line = key.public_key.to_openssh().unwrap_or_default();
            let known = self
                .shared
                .authorized_lines()
                .iter()
                .any(|l| same_key(l, &line));
            Ok(if known { Auth::Accept } else { Auth::reject() })
        }

        async fn channel_open_session(
            &mut self,
            channel: Channel<Msg>,
            reply: server::ChannelOpenHandle,
            _session: &mut Session,
        ) -> Result<(), Self::Error> {
            self.channels.insert(channel.id(), Pending::default());
            reply.accept().await;
            Ok(())
        }

        async fn exec_request(
            &mut self,
            channel: ChannelId,
            data: &[u8],
            session: &mut Session,
        ) -> Result<(), Self::Error> {
            if let Some(p) = self.channels.get_mut(&channel) {
                p.command = Some(String::from_utf8_lossy(data).into_owned());
            }
            session.channel_success(channel)?;
            Ok(())
        }

        async fn data(
            &mut self,
            channel: ChannelId,
            data: &[u8],
            _session: &mut Session,
        ) -> Result<(), Self::Error> {
            if let Some(p) = self.channels.get_mut(&channel) {
                p.stdin.extend_from_slice(data);
            }
            Ok(())
        }

        /// The client closes its standard input: now the command runs.
        async fn channel_eof(
            &mut self,
            channel: ChannelId,
            session: &mut Session,
        ) -> Result<(), Self::Error> {
            let Some(p) = self.channels.remove(&channel) else {
                return Ok(());
            };
            let Some(line) = p.command else {
                return Ok(());
            };
            let out = self.shared.run(&line, &p.stdin);
            if !out.stdout.is_empty() {
                session.data(channel, out.stdout.into_bytes())?;
            }
            if !out.stderr.is_empty() {
                session.extended_data(channel, 1, out.stderr.into_bytes())?;
            }
            session.exit_status_request(channel, out.status as u32)?;
            session.eof(channel)?;
            session.close(channel)?;
            Ok(())
        }
    }

    struct Srv {
        shared: Arc<Shared>,
    }

    impl server::Server for Srv {
        type Handler = Handler;

        fn new_client(&mut self, _peer: Option<std::net::SocketAddr>) -> Handler {
            Handler {
                shared: self.shared.clone(),
                channels: HashMap::new(),
            }
        }
    }

    pub struct TestServer {
        port: u16,
        fingerprint: String,
        shared: Arc<Shared>,
        task: tokio::task::JoinHandle<()>,
    }

    impl TestServer {
        /// Starts on `127.0.0.1` and a free port. The password is `secret`.
        pub async fn start() -> TestServer {
            let host_key =
                PrivateKey::random(&mut russh::keys::key::safe_rng(), Algorithm::Ed25519)
                    .expect("a host key");
            let fingerprint = host_key.fingerprint(HashAlg::Sha256).to_string();
            let shared = Arc::new(Shared {
                password: Mutex::new("secret".into()),
                keys_accepted: AtomicBool::new(true),
                writes_left: std::sync::atomic::AtomicI64::new(-1),
                fs: Mutex::new(Fs::default()),
                answers: Mutex::new(Vec::new()),
                executed: Mutex::new(Vec::new()),
            });
            let config = Arc::new(server::Config {
                keys: vec![host_key],
                auth_rejection_time: Duration::from_millis(5),
                auth_rejection_time_initial: Some(Duration::ZERO),
                inactivity_timeout: Some(Duration::from_secs(120)),
                ..Default::default()
            });
            let listener = TcpListener::bind(("127.0.0.1", 0))
                .await
                .expect("a free port");
            let port = listener.local_addr().expect("an address").port();
            let mut srv = Srv {
                shared: shared.clone(),
            };
            let task = tokio::spawn(async move {
                let _ = srv.run_on_socket(config, &listener).await;
            });
            TestServer {
                port,
                fingerprint,
                shared,
                task,
            }
        }

        pub fn port(&self) -> u16 {
            self.port
        }

        /// `SHA256:…` of the host key of this server.
        pub fn host_key_fingerprint(&self) -> String {
            self.fingerprint.clone()
        }

        pub fn target(&self, user: &str) -> SshTarget {
            SshTarget {
                host: "127.0.0.1".into(),
                port: self.port,
                user: user.into(),
            }
        }

        pub fn set_password(&self, password: &str) {
            *lock(&self.shared.password) = password.to_string();
        }

        /// Whether the public keys in `authorized_keys` are accepted (on by default).
        pub fn set_keys_accepted(&self, on: bool) {
            self.shared.keys_accepted.store(on, Ordering::Relaxed);
        }

        /// Lets `n` more file writes through; the ones after fail.
        pub fn fail_writes_after(&self, n: i64) {
            self.shared.writes_left.store(n, Ordering::Relaxed);
        }

        /// The lines of `~/.ssh/authorized_keys`.
        pub fn authorized(&self) -> Vec<String> {
            self.shared.authorized_lines()
        }

        /// Replaces `~/.ssh/authorized_keys`.
        pub fn set_authorized(&self, lines: &[&str]) {
            let mut text = lines.join("\n");
            if !text.is_empty() {
                text.push('\n');
            }
            self.put_file(AUTHORIZED_KEYS, text.as_bytes(), 0o600);
        }

        /// A file in the file system of the server: content and mode.
        pub fn file(&self, path: &str) -> Option<(Vec<u8>, u32)> {
            lock(&self.shared.fs).files.get(&norm(path)).cloned()
        }

        pub fn put_file(&self, path: &str, bytes: &[u8], mode: u32) {
            lock(&self.shared.fs)
                .files
                .insert(norm(path), (bytes.to_vec(), mode));
        }

        /// The mode of a folder.
        pub fn dir_mode(&self, path: &str) -> Option<u32> {
            lock(&self.shared.fs).dirs.get(&norm(path)).copied()
        }

        /// The answer to a command whose line starts with `prefix`. More answers for the
        /// same prefix are used in order, and the last one stays.
        pub fn on(&self, prefix: &str, out: Output) -> &Self {
            let mut answers = lock(&self.shared.answers);
            match answers.iter_mut().find(|(p, _)| p == prefix) {
                Some((_, q)) => q.push_back(out),
                None => answers.push((prefix.to_string(), VecDeque::from([out]))),
            }
            drop(answers);
            self
        }

        pub fn ok(&self, prefix: &str, stdout: &str) -> &Self {
            self.on(prefix, reply(0, stdout, ""))
        }

        pub fn fail(&self, prefix: &str, status: i32, stderr: &str) -> &Self {
            self.on(prefix, reply(status, "", stderr))
        }

        /// Every command line received, in order.
        pub fn executed(&self) -> Vec<String> {
            lock(&self.shared.executed).clone()
        }
    }

    impl Drop for TestServer {
        fn drop(&mut self) {
            self.task.abort();
        }
    }
}
