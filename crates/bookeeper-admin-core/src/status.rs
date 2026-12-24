//! The state of a server, from what the probe found (`CONTRATTO.md` §10). A pure function:
//! no network, no clock. `now` comes in the `Probe`.

use crate::model::{
    ActionId, Facts, GoogleState, Headline, HeadlineKey, OpKind, Param, Params, Problem, ProblemId,
    SshState, StatusSnapshot, Tone, UpdateAvailable,
};
use crate::release::is_newer;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

/// What the SSH check found.
pub type SshFact = SshState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Ok,
    VpsDown,
    ServerStopped,
    DockerOff,
    KeyRefused,
    HostKeyChanged,
}

#[derive(Debug, Clone)]
pub struct Probe {
    pub install_half: bool,
    pub running_op: Option<OpKind>,
    pub reach: Reach,
    pub version: Option<String>,
    pub running_since: Option<String>,
    pub last_answer: Option<String>,
    /// (from, to, at): `from` runs again, `to` was tried.
    pub rolled_back: Option<(String, String, String)>,
    pub rollback_failed: Option<String>,
    pub cert_not_after: Option<String>,
    pub cert_renew_error: bool,
    /// `port80`, `dns` or `other`, from Caddy's last ACME error; `None` when there is none.
    pub cert_reason: Option<String>,
    pub cert_managed_by_admin: bool,
    pub google: GoogleState,
    /// (free, total) bytes.
    pub disk: Option<(u64, u64)>,
    pub latest: Option<String>,
    pub address: Option<String>,
    pub people: Option<u32>,
    pub pending_invites: Option<u32>,
    pub ssh: Option<SshFact>,
    pub now: String,
}

const DAY: i64 = 86_400;
const DISK_LOW: u64 = 2 * 1024 * 1024 * 1024;

fn parse(t: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(t, &Rfc3339).ok()
}

fn params(items: &[(&str, Param)]) -> Params {
    items
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

fn op_name(op: OpKind) -> String {
    serde_json::to_value(op)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn problem(id: ProblemId, params: Params, action: Option<ActionId>) -> Problem {
    Problem { id, params, action }
}

fn headline_key(id: ProblemId) -> HeadlineKey {
    match id {
        ProblemId::InstallHalf => HeadlineKey::InstallHalf,
        ProblemId::RollbackFailed => HeadlineKey::RollbackFailed,
        ProblemId::VpsDown => HeadlineKey::VpsDown,
        ProblemId::ServerStopped => HeadlineKey::ServerStopped,
        ProblemId::DockerOff => HeadlineKey::DockerOff,
        ProblemId::KeyRefused => HeadlineKey::KeyRefused,
        ProblemId::HostKeyChanged => HeadlineKey::HostKeyChanged,
        ProblemId::UpdateRolledBack => HeadlineKey::UpdateRolledBack,
        ProblemId::CertExpiring => HeadlineKey::CertExpiring,
        ProblemId::GoogleInvalid => HeadlineKey::GoogleInvalid,
        ProblemId::DiskLow => HeadlineKey::DiskLow,
        ProblemId::GoogleQuota => HeadlineKey::GoogleQuota,
    }
}

pub fn compute(p: &Probe) -> StatusSnapshot {
    let now = parse(&p.now);
    let mut problems: Vec<Problem> = Vec::new();

    if p.install_half {
        problems.push(problem(
            ProblemId::InstallHalf,
            Params::new(),
            Some(ActionId::Resume),
        ));
    }
    if let Some(v) = &p.rollback_failed {
        problems.push(problem(
            ProblemId::RollbackFailed,
            params(&[("version", v.as_str().into())]),
            Some(ActionId::RetryRollback),
        ));
    }
    let since = || -> Params {
        match &p.last_answer {
            Some(t) => params(&[("since", t.as_str().into())]),
            None => Params::new(),
        }
    };
    match p.reach {
        Reach::Ok => {}
        Reach::VpsDown => problems.push(problem(
            ProblemId::VpsDown,
            since(),
            Some(ActionId::Recheck),
        )),
        Reach::ServerStopped => problems.push(problem(
            ProblemId::ServerStopped,
            since(),
            Some(ActionId::RestartServer),
        )),
        Reach::DockerOff => problems.push(problem(
            ProblemId::DockerOff,
            Params::new(),
            // «Start Docker» starts it on this computer: a VPS is only checked again.
            Some(if p.ssh.is_some() {
                ActionId::Recheck
            } else {
                ActionId::StartDocker
            }),
        )),
        Reach::KeyRefused => problems.push(problem(
            ProblemId::KeyRefused,
            Params::new(),
            Some(ActionId::ReenterPassword),
        )),
        Reach::HostKeyChanged => problems.push(problem(
            ProblemId::HostKeyChanged,
            Params::new(),
            Some(ActionId::OpenAccess),
        )),
    }
    if let Some((from, to, at)) = &p.rolled_back {
        let recent = match (now, parse(at)) {
            (Some(n), Some(a)) => (n - a).whole_seconds() < DAY,
            _ => false,
        };
        if recent {
            problems.push(problem(
                ProblemId::UpdateRolledBack,
                params(&[("from", from.as_str().into()), ("to", to.as_str().into())]),
                Some(ActionId::RetryUpdate),
            ));
        }
    }
    if let (Some(n), Some(end)) = (now, p.cert_not_after.as_deref().and_then(parse)) {
        let secs = (end - n).whole_seconds();
        if secs < 14 * DAY {
            let days = secs.div_euclid(DAY).max(0);
            let action = if p.cert_managed_by_admin {
                ActionId::RetryRenewal
            } else {
                ActionId::SeeWhy
            };
            let reason = match p.cert_reason.as_deref() {
                _ if !p.cert_managed_by_admin => "external",
                Some(r) => r,
                None => "renewing",
            };
            problems.push(problem(
                ProblemId::CertExpiring,
                params(&[("days", days.into()), ("reason", reason.into())]),
                Some(action),
            ));
        }
    }
    if p.google == GoogleState::Invalid {
        problems.push(problem(
            ProblemId::GoogleInvalid,
            Params::new(),
            Some(ActionId::ChangeGoogleKey),
        ));
    }
    if let Some((free, _)) = p.disk {
        if free < DISK_LOW {
            problems.push(problem(
                ProblemId::DiskLow,
                params(&[("free", free.into())]),
                None,
            ));
        }
    }
    if p.google == GoogleState::Quota {
        problems.push(problem(ProblemId::GoogleQuota, Params::new(), None));
    }

    let update = p
        .latest
        .as_ref()
        .filter(|l| match &p.version {
            Some(v) => is_newer(l, v),
            None => true,
        })
        .map(|l| UpdateAvailable { version: l.clone() });

    let headline = if let Some(op) = p.running_op {
        Headline {
            key: HeadlineKey::Working,
            params: params(&[("op", op_name(op).into())]),
        }
    } else if let Some(first) = problems.first() {
        Headline {
            key: headline_key(first.id),
            params: first.params.clone(),
        }
    } else if let Some(u) = &update {
        Headline {
            key: HeadlineKey::UpdateAvailable,
            params: params(&[("version", u.version.as_str().into())]),
        }
    } else {
        Headline {
            key: HeadlineKey::AllGood,
            params: Params::new(),
        }
    };

    let tone = if p.running_op.is_some() {
        Tone::Work
    } else if p.install_half {
        Tone::Unknown
    } else if !problems.is_empty() {
        Tone::Warn
    } else {
        Tone::Ok
    };

    StatusSnapshot {
        checked_at: p.now.clone(),
        tone,
        headline,
        problems,
        facts: Facts {
            version: p.version.clone(),
            address: p.address.clone(),
            https_until: p.cert_not_after.clone(),
            disk_free_bytes: p.disk.map(|d| d.0),
            disk_total_bytes: p.disk.map(|d| d.1),
            google: p.google,
            running_since: p.running_since.clone(),
            people: p.people,
            pending_invites: p.pending_invites,
            ssh: p.ssh,
            last_answer: p.last_answer.clone(),
        },
        update,
    }
}
