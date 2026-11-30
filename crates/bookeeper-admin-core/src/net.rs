//! Everything Admin sends over the network, behind a trait so tests stay on this computer.
//! `RealNet` is the real one, `FakeNet` the stand-in.

use crate::api::{Api, Endpoint};
use crate::error::{AdminError, ErrorCode};
use crate::model::CertInfo;
use crate::tls;
use async_trait::async_trait;
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[async_trait]
pub trait Net: Send + Sync {
    async fn resolve(&self, domain: &str) -> Result<Vec<IpAddr>, AdminError>;
    async fn cert(&self, host: &str, port: u16) -> Result<CertInfo, AdminError>;
    /// The server's version.
    async fn health(&self, base_url: &str, pin: Option<[u8; 32]>) -> Result<String, AdminError>;
    /// Whether the server still needs its first setup.
    async fn setup_status(&self, base_url: &str, pin: Option<[u8; 32]>)
        -> Result<bool, AdminError>;
    async fn get_bytes(&self, url: &str) -> Result<Vec<u8>, AdminError>;
    async fn download(
        &self,
        url: &str,
        dest: &Path,
        on_progress: &(dyn Fn(u64, u64) + Send + Sync),
    ) -> Result<(), AdminError>;
}

// ---- The real one ----

const CERT_TIMEOUT: Duration = Duration::from_secs(10);
const GET_TIMEOUT: Duration = Duration::from_secs(30);
/// The longest a download waits for the next piece.
const CHUNK_TIMEOUT: Duration = Duration::from_secs(60);
/// `on_progress` at most four times a second.
const PROGRESS_EVERY: Duration = Duration::from_millis(250);

fn download_failed(detail: impl std::fmt::Display) -> AdminError {
    AdminError::new(ErrorCode::DownloadFailed, Some(detail.to_string()))
}

/// The network of the app: DNS from this computer, handshakes, the server's API, plain HTTPS downloads.
pub struct RealNet {
    client: reqwest::Client,
}

impl RealNet {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_default();
        RealNet { client }
    }
}

impl Default for RealNet {
    fn default() -> Self {
        Self::new()
    }
}

fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.as_os_str().to_os_string();
    name.push(".part");
    PathBuf::from(name)
}

#[async_trait]
impl Net for RealNet {
    async fn resolve(&self, domain: &str) -> Result<Vec<IpAddr>, AdminError> {
        // A name that does not resolve is an empty answer, not a failure: the page says
        // that the domain does not point anywhere yet.
        let mut ips: Vec<IpAddr> = match tokio::net::lookup_host((domain, 0)).await {
            Ok(found) => found.map(|a| a.ip()).collect(),
            Err(_) => Vec::new(),
        };
        ips.sort();
        ips.dedup();
        Ok(ips)
    }

    async fn cert(&self, host: &str, port: u16) -> Result<CertInfo, AdminError> {
        tls::probe(host, port, CERT_TIMEOUT).await
    }

    async fn health(&self, base_url: &str, pin: Option<[u8; 32]>) -> Result<String, AdminError> {
        Api::new(Endpoint {
            base_url: base_url.to_string(),
            pin,
        })?
        .health()
        .await
    }

    async fn setup_status(
        &self,
        base_url: &str,
        pin: Option<[u8; 32]>,
    ) -> Result<bool, AdminError> {
        let (needs_setup, _) = Api::new(Endpoint {
            base_url: base_url.to_string(),
            pin,
        })?
        .setup_status()
        .await?;
        Ok(needs_setup)
    }

    async fn get_bytes(&self, url: &str) -> Result<Vec<u8>, AdminError> {
        let resp = self
            .client
            .get(url)
            .timeout(GET_TIMEOUT)
            .send()
            .await
            .map_err(|e| download_failed(format!("{url}: {e}")))?;
        if !resp.status().is_success() {
            return Err(download_failed(format!("{} {url}", resp.status().as_u16())));
        }
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| download_failed(format!("{url}: {e}")))
    }

    async fn download(
        &self,
        url: &str,
        dest: &Path,
        on_progress: &(dyn Fn(u64, u64) + Send + Sync),
    ) -> Result<(), AdminError> {
        use tokio::io::AsyncWriteExt;

        if let Some(parent) = dest.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(AdminError::io)?;
        }
        let part = part_path(dest);
        let result = async {
            let mut resp = self
                .client
                .get(url)
                .send()
                .await
                .map_err(|e| download_failed(format!("{url}: {e}")))?;
            if !resp.status().is_success() {
                return Err(download_failed(format!("{} {url}", resp.status().as_u16())));
            }
            let total = resp.content_length().unwrap_or(0);
            let mut file = tokio::fs::File::create(&part)
                .await
                .map_err(AdminError::io)?;
            let mut done = 0u64;
            let mut last: Option<Instant> = None;
            loop {
                let chunk = tokio::time::timeout(CHUNK_TIMEOUT, resp.chunk())
                    .await
                    .map_err(|_| download_failed(format!("{url}: timeout")))?
                    .map_err(|e| download_failed(format!("{url}: {e}")))?;
                let Some(chunk) = chunk else { break };
                file.write_all(&chunk).await.map_err(AdminError::io)?;
                done += chunk.len() as u64;
                if last.is_none_or(|t| t.elapsed() >= PROGRESS_EVERY) {
                    last = Some(Instant::now());
                    on_progress(done, total.max(done));
                }
            }
            file.flush().await.map_err(AdminError::io)?;
            drop(file);
            if total > 0 && done != total {
                return Err(download_failed(format!("{url}: {done} of {total} bytes")));
            }
            on_progress(done, done);
            tokio::fs::rename(&part, dest)
                .await
                .map_err(AdminError::io)?;
            Ok(())
        }
        .await;
        if result.is_err() {
            let _ = tokio::fs::remove_file(&part).await;
        }
        result
    }
}

// ---- The stand-in ----

#[derive(Default)]
struct FakeNetState {
    resolve: HashMap<String, Vec<IpAddr>>,
    certs: HashMap<String, CertInfo>,
    health: Vec<Result<String, ErrorCode>>,
    health_next: usize,
    needs_setup: Vec<bool>,
    setup_next: usize,
    bytes: HashMap<String, Vec<u8>>,
    calls: Vec<String>,
}

/// A network with prepared answers: `FakeNet::new().resolve_to(..).cert_for(..)`.
#[derive(Default)]
pub struct FakeNet {
    state: Mutex<FakeNetState>,
}

impl FakeNet {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, FakeNetState> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// `domain` resolves to these addresses. An unknown domain resolves to none.
    pub fn resolve_to(self, domain: &str, ips: &[&str]) -> Self {
        let ips = ips.iter().filter_map(|s| s.parse().ok()).collect();
        self.lock().resolve.insert(domain.to_string(), ips);
        self
    }

    pub fn cert_for(self, host: &str, info: CertInfo) -> Self {
        self.lock().certs.insert(host.to_string(), info);
        self
    }

    /// The answers of `health`, in order; the last one stays.
    pub fn health_seq(self, answers: Vec<Result<&str, ErrorCode>>) -> Self {
        self.lock().health = answers.into_iter().map(|a| a.map(str::to_string)).collect();
        self
    }

    /// The answers of `setup_status`, in order; the last one stays.
    pub fn setup_seq(self, answers: Vec<bool>) -> Self {
        self.lock().needs_setup = answers;
        self
    }

    pub fn bytes(self, url: &str, data: &[u8]) -> Self {
        self.lock().bytes.insert(url.to_string(), data.to_vec());
        self
    }

    /// What was asked, in order: `resolve <domain>`, `cert <host>:<port>`, `health <url>`, `get <url>`…
    pub fn calls(&self) -> Vec<String> {
        self.lock().calls.clone()
    }
}

#[async_trait]
impl Net for FakeNet {
    async fn resolve(&self, domain: &str) -> Result<Vec<IpAddr>, AdminError> {
        let mut st = self.lock();
        st.calls.push(format!("resolve {domain}"));
        Ok(st.resolve.get(domain).cloned().unwrap_or_default())
    }

    async fn cert(&self, host: &str, port: u16) -> Result<CertInfo, AdminError> {
        let mut st = self.lock();
        st.calls.push(format!("cert {host}:{port}"));
        st.certs.get(host).cloned().ok_or_else(|| {
            AdminError::new(
                ErrorCode::ApiUnreachable,
                Some(format!("no certificate for {host}")),
            )
        })
    }

    async fn health(&self, base_url: &str, _pin: Option<[u8; 32]>) -> Result<String, AdminError> {
        let mut st = self.lock();
        st.calls.push(format!("health {base_url}"));
        if st.health.is_empty() {
            return Err(AdminError::new(ErrorCode::ApiUnreachable, None));
        }
        let i = st.health_next.min(st.health.len() - 1);
        st.health_next += 1;
        st.health[i].clone().map_err(|c| AdminError::new(c, None))
    }

    async fn setup_status(
        &self,
        base_url: &str,
        _pin: Option<[u8; 32]>,
    ) -> Result<bool, AdminError> {
        let mut st = self.lock();
        st.calls.push(format!("setup_status {base_url}"));
        if st.needs_setup.is_empty() {
            return Err(AdminError::new(ErrorCode::ApiUnreachable, None));
        }
        let i = st.setup_next.min(st.needs_setup.len() - 1);
        st.setup_next += 1;
        Ok(st.needs_setup[i])
    }

    async fn get_bytes(&self, url: &str) -> Result<Vec<u8>, AdminError> {
        let mut st = self.lock();
        st.calls.push(format!("get {url}"));
        st.bytes
            .get(url)
            .cloned()
            .ok_or_else(|| AdminError::new(ErrorCode::DownloadFailed, Some(format!("404 {url}"))))
    }

    async fn download(
        &self,
        url: &str,
        dest: &Path,
        on_progress: &(dyn Fn(u64, u64) + Send + Sync),
    ) -> Result<(), AdminError> {
        let data = {
            let mut st = self.lock();
            st.calls.push(format!("download {url}"));
            st.bytes.get(url).cloned().ok_or_else(|| {
                AdminError::new(ErrorCode::DownloadFailed, Some(format!("404 {url}")))
            })?
        };
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(AdminError::io)?;
        }
        std::fs::write(dest, &data).map_err(AdminError::io)?;
        on_progress(data.len() as u64, data.len() as u64);
        Ok(())
    }
}
