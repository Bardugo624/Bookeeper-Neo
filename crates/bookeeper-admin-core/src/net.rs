//! Everything Admin sends over the network, behind a trait so tests stay on this computer.
//! `RealNet` is written by `admin-core-install`.

use crate::error::{AdminError, ErrorCode};
use crate::model::CertInfo;
use async_trait::async_trait;
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::Path;
use std::sync::Mutex;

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
