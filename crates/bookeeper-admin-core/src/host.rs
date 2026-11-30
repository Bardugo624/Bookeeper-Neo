//! A place where commands run: this computer (`LocalHost`), a VPS (`ssh::SshHost`) or a
//! scripted stand-in for tests (`FakeHost`).

use crate::error::{AdminError, ErrorCode};
use crate::quote;
use async_trait::async_trait;
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::Duration;
use zeroize::Zeroizing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostKind {
    Local,
    Ssh,
}

/// A command. The secrets go in `stdin`, never in the arguments.
#[derive(Clone)]
pub struct Cmd {
    pub program: String,
    pub args: Vec<String>,
    pub stdin: Option<Zeroizing<Vec<u8>>>,
    pub sudo: bool,
    pub cwd: Option<String>,
    pub timeout: Duration,
}

impl std::fmt::Debug for Cmd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cmd")
            .field("command", &self.display())
            .field("stdin", &self.stdin.as_ref().map(|s| s.len()))
            .finish()
    }
}

impl Cmd {
    pub fn new(program: &str) -> Self {
        Cmd {
            program: program.to_string(),
            args: Vec::new(),
            stdin: None,
            sudo: false,
            cwd: None,
            timeout: Duration::from_secs(120),
        }
    }

    pub fn arg(mut self, a: impl Into<String>) -> Self {
        self.args.push(a.into());
        self
    }

    pub fn args(mut self, a: &[&str]) -> Self {
        self.args.extend(a.iter().map(|s| s.to_string()));
        self
    }

    pub fn stdin(mut self, bytes: Vec<u8>) -> Self {
        self.stdin = Some(Zeroizing::new(bytes));
        self
    }

    pub fn sudo(mut self, on: bool) -> Self {
        self.sudo = on;
        self
    }

    pub fn cwd(mut self, dir: &str) -> Self {
        self.cwd = Some(dir.to_string());
        self
    }

    pub fn timeout(mut self, d: Duration) -> Self {
        self.timeout = d;
        self
    }

    /// What «Dettagli tecnici» shows: `sudo -n` first when needed, the arguments quoted for
    /// a POSIX shell. Never the standard input.
    pub fn display(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.sudo {
            parts.push("sudo".into());
            parts.push("-n".into());
        }
        parts.push(quote::sh(&self.program));
        parts.extend(self.args.iter().map(|a| quote::sh(a)));
        parts.join(" ")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Output {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    pub fn success(&self) -> bool {
        self.status == 0
    }
}

#[async_trait]
pub trait Host: Send + Sync {
    fn kind(&self) -> HostKind;
    async fn run(&self, cmd: &Cmd) -> Result<Output, AdminError>;
    /// Like `run`, calling `on_err` with each piece of stderr as it comes (curl and its progress).
    async fn run_streaming(
        &self,
        cmd: &Cmd,
        on_err: &(dyn for<'a> Fn(&'a str) + Send + Sync),
    ) -> Result<Output, AdminError>;
    async fn write_file(&self, path: &str, bytes: &[u8], mode: u32) -> Result<(), AdminError>;
    async fn read_file(&self, path: &str) -> Result<Option<Vec<u8>>, AdminError>;
}

// ---- This computer ----

/// Where `docker` lives when the PATH of the shell was not inherited (a window app on the Mac).
const DOCKER_DIRS: &[&str] = &[
    r"C:\Program Files\Docker\Docker\resources\bin",
    "/usr/local/bin",
    "/opt/homebrew/bin",
    "/Applications/Docker.app/Contents/Resources/bin",
];

pub struct LocalHost;

impl LocalHost {
    pub fn new() -> Self {
        LocalHost
    }

    /// The path to run for `program`: `docker` is looked for in the PATH, then in `DOCKER_DIRS`.
    fn resolve(program: &str) -> String {
        if program != "docker" {
            return program.to_string();
        }
        let exe = if cfg!(windows) {
            "docker.exe"
        } else {
            "docker"
        };
        let path = std::env::var_os("PATH").unwrap_or_default();
        let from_path = std::env::split_paths(&path);
        let extra = DOCKER_DIRS.iter().map(std::path::PathBuf::from);
        for dir in from_path.chain(extra) {
            let candidate = dir.join(exe);
            if candidate.is_file() {
                return candidate.to_string_lossy().into_owned();
            }
        }
        program.to_string()
    }

    /// The PATH the child gets: ours, plus the Docker folders.
    fn child_path() -> Option<std::ffi::OsString> {
        let mut dirs: Vec<std::path::PathBuf> =
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
        for d in DOCKER_DIRS {
            let d = std::path::PathBuf::from(d);
            if !dirs.contains(&d) {
                dirs.push(d);
            }
        }
        std::env::join_paths(dirs).ok()
    }

    async fn exec(
        &self,
        cmd: &Cmd,
        on_err: Option<&(dyn for<'a> Fn(&'a str) + Send + Sync)>,
    ) -> Result<Output, AdminError> {
        use std::process::Stdio;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::process::Command;

        let mut c = Command::new(Self::resolve(&cmd.program));
        c.args(&cmd.args)
            .stdin(if cmd.stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(p) = Self::child_path() {
            c.env("PATH", p);
        }
        if let Some(dir) = &cmd.cwd {
            c.current_dir(dir);
        }
        #[cfg(windows)]
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let mut child = match c.spawn() {
            Ok(child) => child,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Output {
                    status: 127,
                    stdout: String::new(),
                    stderr: format!("{}: not found", cmd.program),
                });
            }
            Err(e) => return Err(AdminError::io(e)),
        };
        let stdin = child.stdin.take();
        let mut stdout = child.stdout.take();
        let mut stderr = child.stderr.take();
        let input = cmd.stdin.clone();

        let work = async {
            let write = async move {
                if let (Some(mut s), Some(bytes)) = (stdin, input) {
                    let _ = s.write_all(&bytes).await;
                    let _ = s.shutdown().await;
                }
            };
            let read_out = async {
                let mut buf = Vec::new();
                if let Some(s) = stdout.as_mut() {
                    let _ = s.read_to_end(&mut buf).await;
                }
                buf
            };
            let read_err = async {
                let mut all = Vec::new();
                if let Some(s) = stderr.as_mut() {
                    let mut chunk = [0u8; 4096];
                    while let Ok(n) = s.read(&mut chunk).await {
                        if n == 0 {
                            break;
                        }
                        if let Some(f) = on_err {
                            f(&String::from_utf8_lossy(&chunk[..n]));
                        }
                        all.extend_from_slice(&chunk[..n]);
                    }
                }
                all
            };
            let (_, out, err) = tokio::join!(write, read_out, read_err);
            let status = child.wait().await;
            (status, out, err)
        };
        match tokio::time::timeout(cmd.timeout, work).await {
            Ok((status, out, err)) => {
                let status = status.map_err(AdminError::io)?;
                Ok(Output {
                    status: status.code().unwrap_or(-1),
                    stdout: String::from_utf8_lossy(&out).into_owned(),
                    stderr: String::from_utf8_lossy(&err).into_owned(),
                })
            }
            Err(_) => Err(AdminError::new(
                ErrorCode::CommandFailed,
                Some(format!("timeout after {} s", cmd.timeout.as_secs())),
            )),
        }
    }
}

impl Default for LocalHost {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Host for LocalHost {
    fn kind(&self) -> HostKind {
        HostKind::Local
    }

    async fn run(&self, cmd: &Cmd) -> Result<Output, AdminError> {
        self.exec(cmd, None).await
    }

    async fn run_streaming(
        &self,
        cmd: &Cmd,
        on_err: &(dyn for<'a> Fn(&'a str) + Send + Sync),
    ) -> Result<Output, AdminError> {
        self.exec(cmd, Some(on_err)).await
    }

    async fn write_file(&self, path: &str, bytes: &[u8], mode: u32) -> Result<(), AdminError> {
        let path = std::path::PathBuf::from(path);
        let bytes = bytes.to_vec();
        tokio::task::spawn_blocking(move || -> std::io::Result<()> {
            use std::io::Write;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut opts = std::fs::OpenOptions::new();
            opts.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(mode);
            }
            let mut f = opts.open(&path)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                f.set_permissions(std::fs::Permissions::from_mode(mode))?;
            }
            #[cfg(not(unix))]
            let _ = mode;
            f.write_all(&bytes)?;
            f.flush()
        })
        .await
        .map_err(AdminError::io)?
        .map_err(AdminError::io)
    }

    async fn read_file(&self, path: &str) -> Result<Option<Vec<u8>>, AdminError> {
        match tokio::fs::read(path).await {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(AdminError::io(e)),
        }
    }
}

// ---- The stand-in ----

#[derive(Default)]
struct FakeState {
    answers: Vec<(String, VecDeque<Output>)>,
    commands: Vec<String>,
    files: HashMap<String, (Vec<u8>, u32)>,
}

/// A scripted host. Always compiled: other crates and modules test with it.
pub struct FakeHost {
    kind: HostKind,
    state: Mutex<FakeState>,
}

impl FakeHost {
    pub fn new(kind: HostKind) -> Self {
        FakeHost {
            kind,
            state: Mutex::new(FakeState::default()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, FakeState> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The first `on` whose prefix matches `cmd.display()` answers. More answers for the same
    /// prefix are used in order, and the last one stays.
    pub fn on(&self, prefix: &str, out: Output) -> &Self {
        let mut st = self.lock();
        match st.answers.iter_mut().find(|(p, _)| p == prefix) {
            Some((_, q)) => q.push_back(out),
            None => st.answers.push((prefix.to_string(), VecDeque::from([out]))),
        }
        drop(st);
        self
    }

    pub fn ok(&self, prefix: &str, stdout: &str) -> &Self {
        self.on(
            prefix,
            Output {
                status: 0,
                stdout: stdout.to_string(),
                stderr: String::new(),
            },
        )
    }

    pub fn fail(&self, prefix: &str, status: i32, stderr: &str) -> &Self {
        self.on(
            prefix,
            Output {
                status,
                stdout: String::new(),
                stderr: stderr.to_string(),
            },
        )
    }

    /// The `display()` of every command run, in order.
    pub fn commands(&self) -> Vec<String> {
        self.lock().commands.clone()
    }

    /// What was written to `path`, and the mode.
    pub fn file(&self, path: &str) -> Option<(Vec<u8>, u32)> {
        self.lock().files.get(path).cloned()
    }

    pub fn put_file(&self, path: &str, bytes: &[u8]) {
        self.lock()
            .files
            .insert(path.to_string(), (bytes.to_vec(), 0o644));
    }

    fn answer(&self, cmd: &Cmd) -> Output {
        let shown = cmd.display();
        let mut st = self.lock();
        st.commands.push(shown.clone());
        for (prefix, q) in st.answers.iter_mut() {
            if shown.starts_with(prefix.as_str()) {
                return if q.len() > 1 {
                    q.pop_front().unwrap_or_default()
                } else {
                    q.front().cloned().unwrap_or_default()
                };
            }
        }
        Output {
            status: 127,
            stdout: String::new(),
            stderr: format!("{}: not found", cmd.program),
        }
    }
}

#[async_trait]
impl Host for FakeHost {
    fn kind(&self) -> HostKind {
        self.kind
    }

    async fn run(&self, cmd: &Cmd) -> Result<Output, AdminError> {
        Ok(self.answer(cmd))
    }

    async fn run_streaming(
        &self,
        cmd: &Cmd,
        on_err: &(dyn for<'a> Fn(&'a str) + Send + Sync),
    ) -> Result<Output, AdminError> {
        let out = self.answer(cmd);
        if !out.stderr.is_empty() {
            on_err(&out.stderr);
        }
        Ok(out)
    }

    async fn write_file(&self, path: &str, bytes: &[u8], mode: u32) -> Result<(), AdminError> {
        self.lock()
            .files
            .insert(path.to_string(), (bytes.to_vec(), mode));
        Ok(())
    }

    async fn read_file(&self, path: &str) -> Result<Option<Vec<u8>>, AdminError> {
        Ok(self.lock().files.get(path).map(|(b, _)| b.clone()))
    }
}
