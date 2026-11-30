//! Errors: the codes the page knows, and the error type the core returns.

use serde::{Deserialize, Serialize};

/// The codes of the bridge (`CONTRATTO.md` §2), in the same order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    KeychainUnavailable,
    NotFound,
    Busy,
    InvalidInput,
    SshUnreachable,
    SshAuthRefused,
    SshHostKeyUnknown,
    SshHostKeyChanged,
    SshKeyFileInvalid,
    SshKeyPassphrase,
    NotRoot,
    UnsupportedOs,
    UnsupportedArch,
    DockerMissing,
    DockerOff,
    ComposeMissing,
    PortBusy,
    DiskLow,
    DnsMismatch,
    ReleaseUnavailable,
    SignatureInvalid,
    UpdateOlder,
    DownloadFailed,
    ChecksumMismatch,
    ImageLoadFailed,
    StartFailed,
    CertificateTimeout,
    HealthTimeout,
    CommandFailed,
    NotAdminManaged,
    ApiUnreachable,
    ApiAuth,
    ApiForbidden,
    ApiSessionExpired,
    SetupClosed,
    SetupCodeInvalid,
    RateLimited,
    GoogleUnreachable,
    Io,
    NotReady,
}

impl ErrorCode {
    /// The code as the page spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::KeychainUnavailable => "keychain_unavailable",
            ErrorCode::NotFound => "not_found",
            ErrorCode::Busy => "busy",
            ErrorCode::InvalidInput => "invalid_input",
            ErrorCode::SshUnreachable => "ssh_unreachable",
            ErrorCode::SshAuthRefused => "ssh_auth_refused",
            ErrorCode::SshHostKeyUnknown => "ssh_host_key_unknown",
            ErrorCode::SshHostKeyChanged => "ssh_host_key_changed",
            ErrorCode::SshKeyFileInvalid => "ssh_key_file_invalid",
            ErrorCode::SshKeyPassphrase => "ssh_key_passphrase",
            ErrorCode::NotRoot => "not_root",
            ErrorCode::UnsupportedOs => "unsupported_os",
            ErrorCode::UnsupportedArch => "unsupported_arch",
            ErrorCode::DockerMissing => "docker_missing",
            ErrorCode::DockerOff => "docker_off",
            ErrorCode::ComposeMissing => "compose_missing",
            ErrorCode::PortBusy => "port_busy",
            ErrorCode::DiskLow => "disk_low",
            ErrorCode::DnsMismatch => "dns_mismatch",
            ErrorCode::ReleaseUnavailable => "release_unavailable",
            ErrorCode::SignatureInvalid => "signature_invalid",
            ErrorCode::UpdateOlder => "update_older",
            ErrorCode::DownloadFailed => "download_failed",
            ErrorCode::ChecksumMismatch => "checksum_mismatch",
            ErrorCode::ImageLoadFailed => "image_load_failed",
            ErrorCode::StartFailed => "start_failed",
            ErrorCode::CertificateTimeout => "certificate_timeout",
            ErrorCode::HealthTimeout => "health_timeout",
            ErrorCode::CommandFailed => "command_failed",
            ErrorCode::NotAdminManaged => "not_admin_managed",
            ErrorCode::ApiUnreachable => "api_unreachable",
            ErrorCode::ApiAuth => "api_auth",
            ErrorCode::ApiForbidden => "api_forbidden",
            ErrorCode::ApiSessionExpired => "api_session_expired",
            ErrorCode::SetupClosed => "setup_closed",
            ErrorCode::SetupCodeInvalid => "setup_code_invalid",
            ErrorCode::RateLimited => "rate_limited",
            ErrorCode::GoogleUnreachable => "google_unreachable",
            ErrorCode::Io => "io",
            ErrorCode::NotReady => "not_ready",
        }
    }
}

fn fmt_detail(d: &Option<String>) -> String {
    match d {
        Some(d) => format!(": {d}"),
        None => String::new(),
    }
}

/// What the core returns. The detail is technical text already cleaned of secrets.
#[derive(Debug, Clone, thiserror::Error)]
pub enum AdminError {
    #[error("keychain_unavailable{}", fmt_detail(.0))]
    KeychainUnavailable(Option<String>),
    #[error("not_found{}", fmt_detail(.0))]
    NotFound(Option<String>),
    #[error("busy{}", fmt_detail(.0))]
    Busy(Option<String>),
    #[error("invalid_input{}", fmt_detail(.0))]
    InvalidInput(Option<String>),
    #[error("ssh_unreachable{}", fmt_detail(.0))]
    SshUnreachable(Option<String>),
    #[error("ssh_auth_refused{}", fmt_detail(.0))]
    SshAuthRefused(Option<String>),
    #[error("ssh_host_key_unknown{}", fmt_detail(.0))]
    SshHostKeyUnknown(Option<String>),
    #[error("ssh_host_key_changed{}", fmt_detail(.0))]
    SshHostKeyChanged(Option<String>),
    #[error("ssh_key_file_invalid{}", fmt_detail(.0))]
    SshKeyFileInvalid(Option<String>),
    #[error("ssh_key_passphrase{}", fmt_detail(.0))]
    SshKeyPassphrase(Option<String>),
    #[error("not_root{}", fmt_detail(.0))]
    NotRoot(Option<String>),
    #[error("unsupported_os{}", fmt_detail(.0))]
    UnsupportedOs(Option<String>),
    #[error("unsupported_arch{}", fmt_detail(.0))]
    UnsupportedArch(Option<String>),
    #[error("docker_missing{}", fmt_detail(.0))]
    DockerMissing(Option<String>),
    #[error("docker_off{}", fmt_detail(.0))]
    DockerOff(Option<String>),
    #[error("compose_missing{}", fmt_detail(.0))]
    ComposeMissing(Option<String>),
    #[error("port_busy{}", fmt_detail(.0))]
    PortBusy(Option<String>),
    #[error("disk_low{}", fmt_detail(.0))]
    DiskLow(Option<String>),
    #[error("dns_mismatch{}", fmt_detail(.0))]
    DnsMismatch(Option<String>),
    #[error("release_unavailable{}", fmt_detail(.0))]
    ReleaseUnavailable(Option<String>),
    #[error("signature_invalid{}", fmt_detail(.0))]
    SignatureInvalid(Option<String>),
    #[error("update_older{}", fmt_detail(.0))]
    UpdateOlder(Option<String>),
    #[error("download_failed{}", fmt_detail(.0))]
    DownloadFailed(Option<String>),
    #[error("checksum_mismatch{}", fmt_detail(.0))]
    ChecksumMismatch(Option<String>),
    #[error("image_load_failed{}", fmt_detail(.0))]
    ImageLoadFailed(Option<String>),
    #[error("start_failed{}", fmt_detail(.0))]
    StartFailed(Option<String>),
    #[error("certificate_timeout{}", fmt_detail(.0))]
    CertificateTimeout(Option<String>),
    #[error("health_timeout{}", fmt_detail(.0))]
    HealthTimeout(Option<String>),
    #[error("command_failed{}", fmt_detail(.0))]
    CommandFailed(Option<String>),
    #[error("not_admin_managed{}", fmt_detail(.0))]
    NotAdminManaged(Option<String>),
    #[error("api_unreachable{}", fmt_detail(.0))]
    ApiUnreachable(Option<String>),
    #[error("api_auth{}", fmt_detail(.0))]
    ApiAuth(Option<String>),
    #[error("api_forbidden{}", fmt_detail(.0))]
    ApiForbidden(Option<String>),
    #[error("api_session_expired{}", fmt_detail(.0))]
    ApiSessionExpired(Option<String>),
    #[error("setup_closed{}", fmt_detail(.0))]
    SetupClosed(Option<String>),
    #[error("setup_code_invalid{}", fmt_detail(.0))]
    SetupCodeInvalid(Option<String>),
    #[error("rate_limited{}", fmt_detail(.0))]
    RateLimited(Option<String>),
    #[error("google_unreachable{}", fmt_detail(.0))]
    GoogleUnreachable(Option<String>),
    #[error("io{}", fmt_detail(.0))]
    Io(Option<String>),
    #[error("not_ready{}", fmt_detail(.0))]
    NotReady(Option<String>),
}

impl AdminError {
    pub fn new(code: ErrorCode, detail: Option<String>) -> Self {
        match code {
            ErrorCode::KeychainUnavailable => AdminError::KeychainUnavailable(detail),
            ErrorCode::NotFound => AdminError::NotFound(detail),
            ErrorCode::Busy => AdminError::Busy(detail),
            ErrorCode::InvalidInput => AdminError::InvalidInput(detail),
            ErrorCode::SshUnreachable => AdminError::SshUnreachable(detail),
            ErrorCode::SshAuthRefused => AdminError::SshAuthRefused(detail),
            ErrorCode::SshHostKeyUnknown => AdminError::SshHostKeyUnknown(detail),
            ErrorCode::SshHostKeyChanged => AdminError::SshHostKeyChanged(detail),
            ErrorCode::SshKeyFileInvalid => AdminError::SshKeyFileInvalid(detail),
            ErrorCode::SshKeyPassphrase => AdminError::SshKeyPassphrase(detail),
            ErrorCode::NotRoot => AdminError::NotRoot(detail),
            ErrorCode::UnsupportedOs => AdminError::UnsupportedOs(detail),
            ErrorCode::UnsupportedArch => AdminError::UnsupportedArch(detail),
            ErrorCode::DockerMissing => AdminError::DockerMissing(detail),
            ErrorCode::DockerOff => AdminError::DockerOff(detail),
            ErrorCode::ComposeMissing => AdminError::ComposeMissing(detail),
            ErrorCode::PortBusy => AdminError::PortBusy(detail),
            ErrorCode::DiskLow => AdminError::DiskLow(detail),
            ErrorCode::DnsMismatch => AdminError::DnsMismatch(detail),
            ErrorCode::ReleaseUnavailable => AdminError::ReleaseUnavailable(detail),
            ErrorCode::SignatureInvalid => AdminError::SignatureInvalid(detail),
            ErrorCode::UpdateOlder => AdminError::UpdateOlder(detail),
            ErrorCode::DownloadFailed => AdminError::DownloadFailed(detail),
            ErrorCode::ChecksumMismatch => AdminError::ChecksumMismatch(detail),
            ErrorCode::ImageLoadFailed => AdminError::ImageLoadFailed(detail),
            ErrorCode::StartFailed => AdminError::StartFailed(detail),
            ErrorCode::CertificateTimeout => AdminError::CertificateTimeout(detail),
            ErrorCode::HealthTimeout => AdminError::HealthTimeout(detail),
            ErrorCode::CommandFailed => AdminError::CommandFailed(detail),
            ErrorCode::NotAdminManaged => AdminError::NotAdminManaged(detail),
            ErrorCode::ApiUnreachable => AdminError::ApiUnreachable(detail),
            ErrorCode::ApiAuth => AdminError::ApiAuth(detail),
            ErrorCode::ApiForbidden => AdminError::ApiForbidden(detail),
            ErrorCode::ApiSessionExpired => AdminError::ApiSessionExpired(detail),
            ErrorCode::SetupClosed => AdminError::SetupClosed(detail),
            ErrorCode::SetupCodeInvalid => AdminError::SetupCodeInvalid(detail),
            ErrorCode::RateLimited => AdminError::RateLimited(detail),
            ErrorCode::GoogleUnreachable => AdminError::GoogleUnreachable(detail),
            ErrorCode::Io => AdminError::Io(detail),
            ErrorCode::NotReady => AdminError::NotReady(detail),
        }
    }

    pub fn code(&self) -> ErrorCode {
        match self {
            AdminError::KeychainUnavailable(_) => ErrorCode::KeychainUnavailable,
            AdminError::NotFound(_) => ErrorCode::NotFound,
            AdminError::Busy(_) => ErrorCode::Busy,
            AdminError::InvalidInput(_) => ErrorCode::InvalidInput,
            AdminError::SshUnreachable(_) => ErrorCode::SshUnreachable,
            AdminError::SshAuthRefused(_) => ErrorCode::SshAuthRefused,
            AdminError::SshHostKeyUnknown(_) => ErrorCode::SshHostKeyUnknown,
            AdminError::SshHostKeyChanged(_) => ErrorCode::SshHostKeyChanged,
            AdminError::SshKeyFileInvalid(_) => ErrorCode::SshKeyFileInvalid,
            AdminError::SshKeyPassphrase(_) => ErrorCode::SshKeyPassphrase,
            AdminError::NotRoot(_) => ErrorCode::NotRoot,
            AdminError::UnsupportedOs(_) => ErrorCode::UnsupportedOs,
            AdminError::UnsupportedArch(_) => ErrorCode::UnsupportedArch,
            AdminError::DockerMissing(_) => ErrorCode::DockerMissing,
            AdminError::DockerOff(_) => ErrorCode::DockerOff,
            AdminError::ComposeMissing(_) => ErrorCode::ComposeMissing,
            AdminError::PortBusy(_) => ErrorCode::PortBusy,
            AdminError::DiskLow(_) => ErrorCode::DiskLow,
            AdminError::DnsMismatch(_) => ErrorCode::DnsMismatch,
            AdminError::ReleaseUnavailable(_) => ErrorCode::ReleaseUnavailable,
            AdminError::SignatureInvalid(_) => ErrorCode::SignatureInvalid,
            AdminError::UpdateOlder(_) => ErrorCode::UpdateOlder,
            AdminError::DownloadFailed(_) => ErrorCode::DownloadFailed,
            AdminError::ChecksumMismatch(_) => ErrorCode::ChecksumMismatch,
            AdminError::ImageLoadFailed(_) => ErrorCode::ImageLoadFailed,
            AdminError::StartFailed(_) => ErrorCode::StartFailed,
            AdminError::CertificateTimeout(_) => ErrorCode::CertificateTimeout,
            AdminError::HealthTimeout(_) => ErrorCode::HealthTimeout,
            AdminError::CommandFailed(_) => ErrorCode::CommandFailed,
            AdminError::NotAdminManaged(_) => ErrorCode::NotAdminManaged,
            AdminError::ApiUnreachable(_) => ErrorCode::ApiUnreachable,
            AdminError::ApiAuth(_) => ErrorCode::ApiAuth,
            AdminError::ApiForbidden(_) => ErrorCode::ApiForbidden,
            AdminError::ApiSessionExpired(_) => ErrorCode::ApiSessionExpired,
            AdminError::SetupClosed(_) => ErrorCode::SetupClosed,
            AdminError::SetupCodeInvalid(_) => ErrorCode::SetupCodeInvalid,
            AdminError::RateLimited(_) => ErrorCode::RateLimited,
            AdminError::GoogleUnreachable(_) => ErrorCode::GoogleUnreachable,
            AdminError::Io(_) => ErrorCode::Io,
            AdminError::NotReady(_) => ErrorCode::NotReady,
        }
    }

    pub fn detail(&self) -> Option<String> {
        match self {
            AdminError::KeychainUnavailable(d)
            | AdminError::NotFound(d)
            | AdminError::Busy(d)
            | AdminError::InvalidInput(d)
            | AdminError::SshUnreachable(d)
            | AdminError::SshAuthRefused(d)
            | AdminError::SshHostKeyUnknown(d)
            | AdminError::SshHostKeyChanged(d)
            | AdminError::SshKeyFileInvalid(d)
            | AdminError::SshKeyPassphrase(d)
            | AdminError::NotRoot(d)
            | AdminError::UnsupportedOs(d)
            | AdminError::UnsupportedArch(d)
            | AdminError::DockerMissing(d)
            | AdminError::DockerOff(d)
            | AdminError::ComposeMissing(d)
            | AdminError::PortBusy(d)
            | AdminError::DiskLow(d)
            | AdminError::DnsMismatch(d)
            | AdminError::ReleaseUnavailable(d)
            | AdminError::SignatureInvalid(d)
            | AdminError::UpdateOlder(d)
            | AdminError::DownloadFailed(d)
            | AdminError::ChecksumMismatch(d)
            | AdminError::ImageLoadFailed(d)
            | AdminError::StartFailed(d)
            | AdminError::CertificateTimeout(d)
            | AdminError::HealthTimeout(d)
            | AdminError::CommandFailed(d)
            | AdminError::NotAdminManaged(d)
            | AdminError::ApiUnreachable(d)
            | AdminError::ApiAuth(d)
            | AdminError::ApiForbidden(d)
            | AdminError::ApiSessionExpired(d)
            | AdminError::SetupClosed(d)
            | AdminError::SetupCodeInvalid(d)
            | AdminError::RateLimited(d)
            | AdminError::GoogleUnreachable(d)
            | AdminError::Io(d)
            | AdminError::NotReady(d) => d.clone(),
        }
    }

    pub fn not_ready() -> Self {
        Self::NotReady(None)
    }

    pub fn invalid(detail: &str) -> Self {
        Self::InvalidInput(Some(detail.to_string()))
    }

    pub fn io(detail: impl std::fmt::Display) -> Self {
        Self::Io(Some(detail.to_string()))
    }
}

impl From<std::io::Error> for AdminError {
    fn from(e: std::io::Error) -> Self {
        AdminError::io(e)
    }
}
