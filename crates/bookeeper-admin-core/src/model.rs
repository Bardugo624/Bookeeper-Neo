//! The types of the bridge (`CONTRATTO.md` §2) and the ones that are only stored.
//! JSON is camelCase, the same as `apps/admin/src/bridge/types.ts`.

use crate::error::{AdminError, ErrorCode};
use rand::Rng;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt;

pub type ServerId = String;

/// A value of `params`: the page only reads strings and numbers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Param {
    Text(String),
    Int(i64),
    Float(f64),
}

impl From<&str> for Param {
    fn from(v: &str) -> Self {
        Param::Text(v.to_string())
    }
}
impl From<String> for Param {
    fn from(v: String) -> Self {
        Param::Text(v)
    }
}
impl From<i64> for Param {
    fn from(v: i64) -> Self {
        Param::Int(v)
    }
}
impl From<u64> for Param {
    fn from(v: u64) -> Self {
        Param::Int(v as i64)
    }
}
impl From<u16> for Param {
    fn from(v: u16) -> Self {
        Param::Int(v as i64)
    }
}

pub type Params = BTreeMap<String, Param>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    Local,
    Vps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Channel {
    Stable,
    Beta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    Ok,
    Warn,
    Work,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Owner,
    Admin,
    Member,
    Guest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InviteRole {
    Admin,
    Member,
    Guest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Platform {
    Windows,
    Macos,
    Linux,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeychainState {
    Ok,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub platform: Platform,
    pub computer_name: String,
    pub keychain: KeychainState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdate {
    pub version: String,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vps {
    pub host: String,
    pub port: u16,
    pub user: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AddressChoice {
    Caddy {
        domain: String,
        email: Option<String>,
    },
    External {
        public_url: String,
    },
    Home {
        lan_ip: String,
        port: u16,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallStep {
    Where,
    Access,
    Checks,
    Address,
    Install,
    Invite,
    Sources,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallProgress {
    pub step: InstallStep,
    pub done: Vec<InstallStep>,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiAccount {
    pub display_name: String,
    pub role: Role,
    pub library_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JournalKind {
    Installed,
    Adopted,
    Updated,
    RolledBack,
    Restarted,
    InviteCreated,
    InviteRevoked,
    KeySaved,
    KeyRemoved,
    SshKeyRotated,
    DomainChanged,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalEntry {
    pub at: String,
    pub kind: JournalKind,
    pub params: Params,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    Installed,
    Adopted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSummary {
    pub id: ServerId,
    pub name: String,
    pub place: Place,
    pub vps: Option<Vps>,
    pub origin: Origin,
    pub address: Option<AddressChoice>,
    pub public_url: Option<String>,
    pub channel: Channel,
    pub install: Option<InstallProgress>,
    pub status: Option<StatusSnapshot>,
    pub account: Option<ApiAccount>,
    pub journal: Vec<JournalEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HeadlineKey {
    Checking,
    Working,
    InstallHalf,
    RollbackFailed,
    VpsDown,
    ServerStopped,
    DockerOff,
    KeyRefused,
    HostKeyChanged,
    UpdateRolledBack,
    CertExpiring,
    GoogleInvalid,
    DiskLow,
    GoogleQuota,
    UpdateAvailable,
    AllGood,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProblemId {
    InstallHalf,
    RollbackFailed,
    VpsDown,
    ServerStopped,
    DockerOff,
    KeyRefused,
    HostKeyChanged,
    UpdateRolledBack,
    CertExpiring,
    GoogleInvalid,
    DiskLow,
    GoogleQuota,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionId {
    Resume,
    RetryRollback,
    Recheck,
    RestartServer,
    StartDocker,
    ReenterPassword,
    OpenAccess,
    RetryUpdate,
    RetryRenewal,
    SeeWhy,
    ChangeGoogleKey,
    Update,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub id: ProblemId,
    pub params: Params,
    pub action: Option<ActionId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GoogleState {
    Active,
    Invalid,
    Quota,
    None,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SshState {
    ThisKey,
    Refused,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    pub version: Option<String>,
    pub address: Option<String>,
    pub https_until: Option<String>,
    pub disk_free_bytes: Option<u64>,
    pub disk_total_bytes: Option<u64>,
    pub google: GoogleState,
    pub running_since: Option<String>,
    pub people: Option<u32>,
    pub pending_invites: Option<u32>,
    pub ssh: Option<SshState>,
    pub last_answer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Headline {
    pub key: HeadlineKey,
    pub params: Params,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAvailable {
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusSnapshot {
    pub checked_at: String,
    pub tone: Tone,
    pub headline: Headline,
    pub problems: Vec<Problem>,
    pub facts: Facts,
    pub update: Option<UpdateAvailable>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusEvent {
    pub server_id: ServerId,
    pub status: StatusSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OpKind {
    Install,
    Docker,
    Update,
    Rollback,
    Restart,
    RotateKey,
    Caddy,
    Domain,
    Uninstall,
    GoogleKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StepId {
    Prepare,
    Download,
    Verify,
    Load,
    Start,
    Certificate,
    Health,
    DockerRepo,
    DockerPackages,
    DockerService,
    Snapshot,
    Switch,
    Stop,
    Restore,
    Restart,
    Generate,
    AddKey,
    TestKey,
    RemoveKey,
    Write,
    Remove,
    DeleteData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StepState {
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bytes {
    pub done: u64,
    pub total: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub server_id: ServerId,
    pub op: OpKind,
    pub step: StepId,
    pub state: StepState,
    pub fraction: Option<f64>,
    pub bytes: Option<Bytes>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TechKind {
    Cmd,
    Out,
    Ok,
    Err,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TechLine {
    pub server_id: ServerId,
    pub op: OpKind,
    pub kind: TechKind,
    pub text: String,
}

/// How the commands refuse: `{ code, detail }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmdError {
    pub code: ErrorCode,
    pub detail: Option<String>,
}

impl From<AdminError> for CmdError {
    fn from(e: AdminError) -> Self {
        CmdError {
            code: e.code(),
            detail: e.detail(),
        }
    }
}

/// The end of a long operation. `{ ok: true }` alone, or all the fields of a failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpOutcome {
    pub ok: bool,
    pub error: Option<ErrorCode>,
    pub step: Option<StepId>,
    pub rolled_back: bool,
    pub detail: Option<String>,
}

impl OpOutcome {
    pub fn done() -> Self {
        OpOutcome {
            ok: true,
            error: None,
            step: None,
            rolled_back: false,
            detail: None,
        }
    }

    pub fn failed(
        error: ErrorCode,
        step: Option<StepId>,
        rolled_back: bool,
        detail: Option<String>,
    ) -> Self {
        OpOutcome {
            ok: false,
            error: Some(error),
            step,
            rolled_back,
            detail,
        }
    }

    pub fn from_error(e: &AdminError, step: Option<StepId>) -> Self {
        Self::failed(e.code(), step, false, e.detail())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpOutcomeWire {
    ok: bool,
    #[serde(default)]
    error: Option<ErrorCode>,
    #[serde(default)]
    step: Option<StepId>,
    #[serde(default)]
    rolled_back: bool,
    #[serde(default)]
    detail: Option<String>,
}

impl Serialize for OpOutcome {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.ok {
            #[derive(Serialize)]
            struct Done {
                ok: bool,
            }
            return Done { ok: true }.serialize(s);
        }
        OpOutcomeWire {
            ok: false,
            error: self.error,
            step: self.step,
            rolled_back: self.rolled_back,
            detail: self.detail.clone(),
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for OpOutcome {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let w = OpOutcomeWire::deserialize(d)?;
        Ok(OpOutcome {
            ok: w.ok,
            error: w.error,
            step: w.step,
            rolled_back: w.rolled_back,
            detail: w.detail,
        })
    }
}

/// The way into a VPS. Secrets stay out of `Debug`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum VpsAuth {
    Password {
        password: String,
    },
    ThisKey,
    KeyFile {
        path: String,
        passphrase: Option<String>,
    },
}

impl fmt::Debug for VpsAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VpsAuth::Password { .. } => f.write_str("VpsAuth::Password(..)"),
            VpsAuth::ThisKey => f.write_str("VpsAuth::ThisKey"),
            VpsAuth::KeyFile { path, .. } => write!(f, "VpsAuth::KeyFile({path})"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ConnectResult {
    Ok,
    HostKey { fingerprint: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckId {
    System,
    Arch,
    Root,
    Docker,
    Compose,
    Port,
    Ports,
    Disk,
    Sharing,
    Existing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckFix {
    InstallDocker,
    DownloadDocker,
    UseExternal,
    ChangePort,
    Adopt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckState {
    Ok,
    Problem,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckItem {
    pub id: CheckId,
    pub state: CheckState,
    pub params: Params,
    pub fix: Option<CheckFix>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Arch {
    Amd64,
    Arm64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Checks {
    pub place: Place,
    pub items: Vec<CheckItem>,
    pub os: Option<String>,
    pub arch: Option<Arch>,
    pub can_install_docker: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PortState {
    Free,
    Busy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainCheck {
    pub domain: String,
    pub addresses: Vec<String>,
    pub points_here: bool,
    pub port80: PortState,
    pub port443: PortState,
    pub busy_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnerInvite {
    pub url: String,
    pub code: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnerForm {
    pub library_name: String,
    pub display_name: String,
    pub email: String,
    pub password: String,
}

impl fmt::Debug for OwnerForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnerForm")
            .field("library_name", &self.library_name)
            .field("email", &self.email)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProxyKind {
    External,
    SelfTls,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdoptFound {
    pub dir: String,
    pub service: String,
    pub image_ref: String,
    pub version: Option<String>,
    pub proxy: ProxyKind,
    pub public_url: Option<String>,
    pub google_key_from_env: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryRef {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: String,
    pub display_name: String,
    pub role: Role,
    pub is_me: bool,
    pub email: Option<String>,
    pub devices: u32,
    pub last_seen: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invite {
    pub id: String,
    pub role: Role,
    pub created_by: String,
    pub created_at: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedInvite {
    pub link: String,
    pub code: String,
    pub role: InviteRole,
    pub expires_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatestRelease {
    pub version: String,
    pub pub_date: String,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseInfo {
    pub current: Option<String>,
    pub latest: Option<LatestRelease>,
    pub channel: Channel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryResult {
    Ok,
    RolledBack,
    Failed,
    External,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub at: String,
    pub from: Option<String>,
    pub to: String,
    pub result: HistoryResult,
    pub seconds: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyStatus {
    Ok,
    InvalidKey,
    Quota,
    Unreachable,
    NotConfigured,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleKeyInfo {
    pub status: GoogleState,
    pub last4: Option<String>,
    pub editable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleKeySave {
    pub status: KeyStatus,
    pub saved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceStat {
    pub id: String,
    pub configured: bool,
    pub calls: u64,
    pub found: u64,
    pub failed: u64,
    pub avg_ms: Option<u64>,
    pub paused_until: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TlsKind {
    Webpki,
    #[serde(rename = "self")]
    SelfSigned,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ManagedBy {
    Admin,
    External,
    Server,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TlsInfo {
    pub kind: TlsKind,
    pub domain: Option<String>,
    pub issuer: Option<String>,
    pub not_after: Option<String>,
    pub fingerprint: Option<String>,
    pub phrase: Option<String>,
    pub managed_by: ManagedBy,
    pub email: Option<String>,
    pub last_renewal_error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyAlgo {
    Ed25519,
    Rsa,
    Ecdsa,
}

/// The host key seen the first time, trusted by the person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostKey {
    pub fingerprint: String,
    pub seen_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessInfo {
    pub vps: Option<Vps>,
    pub key_fingerprint: Option<String>,
    pub key_algo: Option<KeyAlgo>,
    pub host_key: Option<HostKey>,
    pub refused: bool,
    pub account: Option<ApiAccount>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LogService {
    Server,
    Caddy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub at: Option<String>,
    pub service: LogService,
    pub level: LogLevel,
    pub text: String,
}

// ---- What is only stored ----

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshKeyInfo {
    pub fingerprint: String,
    pub algo: KeyAlgo,
    pub public_line: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountMeta {
    pub library_id: String,
    pub user_id: String,
    pub device_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleCache {
    pub state: GoogleState,
    pub checked_at: String,
}

/// Where a server lives on its host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub dir: String,
    pub compose_file: String,
    pub project: String,
    pub service: String,
    pub image_ref: String,
    pub caddy_service: Option<String>,
    pub env_file: Option<String>,
    pub sudo: bool,
    pub marker: bool,
}

/// The operation that was running, so a restart of Admin can tell it was cut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationJournal {
    pub op: OpKind,
    pub step: StepId,
    pub from: Option<String>,
    pub to: Option<String>,
    pub started_at: String,
}

/// What `servers.json` keeps for a server. No secrets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerRecord {
    pub id: ServerId,
    pub name: String,
    pub place: Place,
    #[serde(default)]
    pub vps: Option<Vps>,
    pub origin: Origin,
    #[serde(default)]
    pub address: Option<AddressChoice>,
    #[serde(default)]
    pub public_url: Option<String>,
    pub channel: Channel,
    #[serde(default)]
    pub install: Option<InstallProgress>,
    #[serde(default)]
    pub layout: Option<Layout>,
    #[serde(default)]
    pub host_key: Option<HostKey>,
    #[serde(default)]
    pub ssh_key: Option<SshKeyInfo>,
    #[serde(default)]
    pub tls_pin: Option<String>,
    #[serde(default)]
    pub account: Option<ApiAccount>,
    #[serde(default)]
    pub account_meta: Option<AccountMeta>,
    #[serde(default)]
    pub status: Option<StatusSnapshot>,
    #[serde(default)]
    pub operation: Option<OperationJournal>,
    /// At most 20, the most recent first.
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
    /// At most 30, the most recent first.
    #[serde(default)]
    pub journal: Vec<JournalEntry>,
    #[serde(default)]
    pub google: Option<GoogleCache>,
    pub created_at: String,
}

impl ServerRecord {
    /// A new record with nothing but the basics: installed by Admin, stable channel.
    pub fn new(id: ServerId, name: &str, place: Place, vps: Option<Vps>) -> Self {
        ServerRecord {
            id,
            name: name.to_string(),
            place,
            vps,
            origin: Origin::Installed,
            address: None,
            public_url: None,
            channel: Channel::Stable,
            install: None,
            layout: None,
            host_key: None,
            ssh_key: None,
            tls_pin: None,
            account: None,
            account_meta: None,
            status: None,
            operation: None,
            history: Vec::new(),
            journal: Vec::new(),
            google: None,
            created_at: now_iso(),
        }
    }

    /// What the page gets: the last 5 entries of the journal.
    pub fn summary(&self) -> ServerSummary {
        ServerSummary {
            id: self.id.clone(),
            name: self.name.clone(),
            place: self.place,
            vps: self.vps.clone(),
            origin: self.origin,
            address: self.address.clone(),
            public_url: self.public_url.clone(),
            channel: self.channel,
            install: self.install.clone(),
            status: self.status.clone(),
            account: self.account.clone(),
            journal: self.journal.iter().take(5).cloned().collect(),
        }
    }
}

/// What a certificate looks like from the outside.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CertInfo {
    pub not_after: String,
    pub issuer: String,
    pub sha256: String,
    pub webpki_valid: bool,
}

/// 12 random characters in `[a-z0-9]`.
pub fn new_server_id() -> ServerId {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::rng();
    (0..12)
        .map(|_| ALPHABET[rng.random_range(0..ALPHABET.len())] as char)
        .collect()
}

/// The first 6 characters of an id.
pub fn short_id(id: &ServerId) -> &str {
    match id.char_indices().nth(6) {
        Some((i, _)) => &id[..i],
        None => id,
    }
}

/// Now, in ISO 8601 UTC with whole seconds: `2026-11-30T21:14:00Z`.
pub fn now_iso() -> String {
    use time::format_description::well_known::Rfc3339;
    let now = time::OffsetDateTime::now_utc();
    let now = now.replace_nanosecond(0).unwrap_or(now);
    now.format(&Rfc3339).unwrap_or_default()
}
