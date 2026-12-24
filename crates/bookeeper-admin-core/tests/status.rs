use bookeeper_admin_core::model::*;
use bookeeper_admin_core::status::*;

const NOW: &str = "2026-12-01T10:00:00Z";

fn base() -> Probe {
    Probe {
        install_half: false,
        running_op: None,
        reach: Reach::Ok,
        version: Some("2.5.0".into()),
        running_since: Some("2026-11-20T10:00:00Z".into()),
        last_answer: Some("2026-12-01T09:59:00Z".into()),
        rolled_back: None,
        rollback_failed: None,
        cert_not_after: Some("2027-02-01T00:00:00Z".into()),
        cert_renew_error: false,
        cert_reason: None,
        cert_managed_by_admin: true,
        google: GoogleState::Active,
        disk: Some((50 << 30, 100 << 30)),
        latest: None,
        address: Some("https://libri.example.org".into()),
        people: Some(3),
        pending_invites: Some(1),
        ssh: Some(SshFact::ThisKey),
        now: NOW.into(),
    }
}

fn p(key: &str, v: impl Into<Param>) -> (String, Param) {
    (key.to_string(), v.into())
}

fn one(s: &StatusSnapshot) -> (&Problem, HeadlineKey) {
    assert_eq!(s.problems.len(), 1, "{:?}", s.problems);
    (&s.problems[0], s.headline.key)
}

#[test]
fn row1_working() {
    let s = compute(&Probe {
        running_op: Some(OpKind::Update),
        ..base()
    });
    assert_eq!(s.headline.key, HeadlineKey::Working);
    assert_eq!(s.headline.params, [p("op", "update")].into());
    assert_eq!(s.tone, Tone::Work);
    assert!(s.problems.is_empty());
}

#[test]
fn row2_install_half() {
    let s = compute(&Probe {
        install_half: true,
        ..base()
    });
    let (pr, h) = one(&s);
    assert_eq!(h, HeadlineKey::InstallHalf);
    assert_eq!(pr.id, ProblemId::InstallHalf);
    assert_eq!(pr.action, Some(ActionId::Resume));
}

#[test]
fn row3_rollback_failed() {
    let s = compute(&Probe {
        rollback_failed: Some("2.6.0".into()),
        ..base()
    });
    let (pr, h) = one(&s);
    assert_eq!(h, HeadlineKey::RollbackFailed);
    assert_eq!(pr.params, [p("version", "2.6.0")].into());
    assert_eq!(pr.action, Some(ActionId::RetryRollback));
}

#[test]
fn rows4_to_8_reach() {
    let cases = [
        (
            Reach::VpsDown,
            HeadlineKey::VpsDown,
            ActionId::Recheck,
            true,
        ),
        (
            Reach::ServerStopped,
            HeadlineKey::ServerStopped,
            ActionId::RestartServer,
            true,
        ),
        (
            Reach::DockerOff,
            HeadlineKey::DockerOff,
            ActionId::Recheck,
            false,
        ),
        (
            Reach::KeyRefused,
            HeadlineKey::KeyRefused,
            ActionId::ReenterPassword,
            false,
        ),
        (
            Reach::HostKeyChanged,
            HeadlineKey::HostKeyChanged,
            ActionId::OpenAccess,
            false,
        ),
    ];
    for (reach, key, action, has_since) in cases {
        let s = compute(&Probe { reach, ..base() });
        let (pr, h) = one(&s);
        assert_eq!(h, key);
        assert_eq!(pr.action, Some(action));
        assert_eq!(s.tone, Tone::Warn);
        if has_since {
            assert_eq!(pr.params, [p("since", "2026-12-01T09:59:00Z")].into());
        } else {
            assert!(pr.params.is_empty());
        }
    }
}

#[test]
fn row9_rolled_back_recently() {
    let s = compute(&Probe {
        rolled_back: Some((
            "2.5.0".into(),
            "2.6.0".into(),
            "2026-12-01T06:00:00Z".into(),
        )),
        ..base()
    });
    let (pr, h) = one(&s);
    assert_eq!(h, HeadlineKey::UpdateRolledBack);
    assert_eq!(pr.params, [p("from", "2.5.0"), p("to", "2.6.0")].into());
    assert_eq!(pr.action, Some(ActionId::RetryUpdate));
}

#[test]
fn rolled_back_older_than_a_day_is_forgotten() {
    let s = compute(&Probe {
        rolled_back: Some((
            "2.5.0".into(),
            "2.6.0".into(),
            "2026-11-30T09:00:00Z".into(),
        )),
        ..base()
    });
    assert!(s.problems.is_empty());
    assert_eq!(s.headline.key, HeadlineKey::AllGood);
}

#[test]
fn row10_cert_expiring() {
    let s = compute(&Probe {
        cert_not_after: Some("2026-12-10T10:00:01Z".into()),
        ..base()
    });
    let (pr, h) = one(&s);
    assert_eq!(h, HeadlineKey::CertExpiring);
    assert_eq!(pr.params, [p("days", 9i64), p("reason", "renewing")].into());
    assert_eq!(pr.action, Some(ActionId::RetryRenewal));
    // 14 days exactly is not yet a problem.
    let s = compute(&Probe {
        cert_not_after: Some("2026-12-15T10:00:00Z".into()),
        ..base()
    });
    assert!(s.problems.is_empty());
}

#[test]
fn cert_action_depends_on_who_manages_it() {
    let s = compute(&Probe {
        cert_not_after: Some("2026-12-05T00:00:00Z".into()),
        cert_managed_by_admin: false,
        ..base()
    });
    assert_eq!(s.problems[0].action, Some(ActionId::SeeWhy));
}

#[test]
fn row11_google_invalid() {
    let s = compute(&Probe {
        google: GoogleState::Invalid,
        ..base()
    });
    let (pr, h) = one(&s);
    assert_eq!(h, HeadlineKey::GoogleInvalid);
    assert_eq!(pr.action, Some(ActionId::ChangeGoogleKey));
}

#[test]
fn row12_disk_low() {
    let s = compute(&Probe {
        disk: Some((1 << 30, 100 << 30)),
        ..base()
    });
    let (pr, h) = one(&s);
    assert_eq!(h, HeadlineKey::DiskLow);
    assert_eq!(pr.params, [p("free", 1i64 << 30)].into());
    assert_eq!(pr.action, None);
}

#[test]
fn row13_google_quota() {
    let s = compute(&Probe {
        google: GoogleState::Quota,
        ..base()
    });
    let (pr, h) = one(&s);
    assert_eq!(h, HeadlineKey::GoogleQuota);
    assert_eq!(pr.action, None);
}

#[test]
fn row14_update_available() {
    let s = compute(&Probe {
        latest: Some("2.6.0".into()),
        ..base()
    });
    assert_eq!(s.headline.key, HeadlineKey::UpdateAvailable);
    assert_eq!(s.headline.params, [p("version", "2.6.0")].into());
    assert_eq!(
        s.update,
        Some(UpdateAvailable {
            version: "2.6.0".into()
        })
    );
    assert!(s.problems.is_empty());
}

#[test]
fn update_available_keeps_ok_tone() {
    let s = compute(&Probe {
        latest: Some("2.6.0".into()),
        ..base()
    });
    assert_eq!(s.tone, Tone::Ok);
    // The same version is not an update.
    let s = compute(&Probe {
        latest: Some("2.5.0".into()),
        ..base()
    });
    assert!(s.update.is_none());
}

#[test]
fn docker_off_at_home_offers_to_start_it() {
    let s = compute(&Probe {
        reach: Reach::DockerOff,
        ssh: None,
        ..base()
    });
    assert_eq!(s.problems[0].id, ProblemId::DockerOff);
    assert_eq!(s.problems[0].action, Some(ActionId::StartDocker));
}

#[test]
fn row15_all_good() {
    let s = compute(&base());
    assert_eq!(s.headline.key, HeadlineKey::AllGood);
    assert_eq!(s.tone, Tone::Ok);
    assert!(s.problems.is_empty() && s.update.is_none());
}

#[test]
fn problems_keep_the_table_order() {
    let s = compute(&Probe {
        google: GoogleState::Quota,
        disk: Some((1 << 30, 100 << 30)),
        cert_not_after: Some("2026-12-05T00:00:00Z".into()),
        reach: Reach::DockerOff,
        rollback_failed: Some("2.6.0".into()),
        install_half: true,
        ..base()
    });
    let ids: Vec<_> = s.problems.iter().map(|p| p.id).collect();
    assert_eq!(
        ids,
        vec![
            ProblemId::InstallHalf,
            ProblemId::RollbackFailed,
            ProblemId::DockerOff,
            ProblemId::CertExpiring,
            ProblemId::DiskLow,
            ProblemId::GoogleQuota
        ]
    );
    assert_eq!(s.headline.key, HeadlineKey::InstallHalf);
}

#[test]
fn install_half_has_unknown_tone() {
    let s = compute(&Probe {
        install_half: true,
        google: GoogleState::Quota,
        ..base()
    });
    assert_eq!(s.tone, Tone::Unknown);
}

#[test]
fn facts_copy_the_probe() {
    let s = compute(&base());
    assert_eq!(s.checked_at, NOW);
    let f = &s.facts;
    assert_eq!(f.version.as_deref(), Some("2.5.0"));
    assert_eq!(f.address.as_deref(), Some("https://libri.example.org"));
    assert_eq!(f.https_until.as_deref(), Some("2027-02-01T00:00:00Z"));
    assert_eq!(f.disk_free_bytes, Some(50 << 30));
    assert_eq!(f.disk_total_bytes, Some(100 << 30));
    assert_eq!(f.google, GoogleState::Active);
    assert_eq!(f.running_since.as_deref(), Some("2026-11-20T10:00:00Z"));
    assert_eq!(f.people, Some(3));
    assert_eq!(f.pending_invites, Some(1));
    assert_eq!(f.ssh, Some(SshState::ThisKey));
    assert_eq!(f.last_answer.as_deref(), Some("2026-12-01T09:59:00Z"));
}

#[test]
fn cert_expiring_carries_days_and_reason() {
    let near = || Probe {
        cert_not_after: Some("2026-12-10T10:00:00Z".into()),
        ..base()
    };
    let reason = |p: Probe| compute(&p).problems[0].params["reason"].clone();
    assert_eq!(reason(near()), Param::Text("renewing".into()));
    for r in ["port80", "dns", "other"] {
        let p = Probe {
            cert_reason: Some(r.into()),
            ..near()
        };
        assert_eq!(reason(p), Param::Text(r.into()));
    }
    let p = Probe {
        cert_managed_by_admin: false,
        cert_reason: Some("dns".into()),
        ..near()
    };
    assert_eq!(reason(p), Param::Text("external".into()));
    assert_eq!(
        compute(&near()).problems[0].params["days"],
        Param::from(9i64)
    );
}
