//! The JSON of the page and the Rust types agree: JSON → type → JSON comes back equal.

use bookeeper_admin_core::model::*;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../apps/admin/src/bridge/shapes.fixture.json");

fn round<T: DeserializeOwned + Serialize>(key: &str, examples: &[Value]) {
    for (i, ex) in examples.iter().enumerate() {
        let typed: T = serde_json::from_value(ex.clone())
            .unwrap_or_else(|e| panic!("{key}[{i}] does not read: {e}"));
        let back = serde_json::to_value(&typed).unwrap();
        assert_eq!(&back, ex, "{key}[{i}] does not come back equal");
    }
}

macro_rules! shapes {
    ($doc:expr, $($name:ident),* $(,)?) => {{
        let mut seen: Vec<&str> = Vec::new();
        $(
            let examples = $doc
                .get(stringify!($name))
                .unwrap_or_else(|| panic!("{} is not in the fixture", stringify!($name)))
                .as_array()
                .unwrap_or_else(|| panic!("{} is not a list", stringify!($name)));
            assert!(!examples.is_empty(), "{} has no examples", stringify!($name));
            round::<$name>(stringify!($name), examples);
            seen.push(stringify!($name));
        )*
        seen
    }};
}

#[test]
fn every_shape_of_the_fixture_round_trips() {
    let doc: Value = serde_json::from_str(FIXTURE).unwrap();
    let seen = shapes!(
        doc,
        AppInfo,
        AppUpdate,
        AddressChoice,
        ServerSummary,
        StatusSnapshot,
        StatusEvent,
        ProgressEvent,
        TechLine,
        CmdError,
        OpOutcome,
        VpsAuth,
        ConnectResult,
        Checks,
        DomainCheck,
        OwnerInvite,
        OwnerForm,
        AdoptFound,
        LibraryRef,
        Person,
        Invite,
        CreatedInvite,
        ReleaseInfo,
        HistoryEntry,
        GoogleKeyInfo,
        GoogleKeySave,
        SourceStat,
        TlsInfo,
        AccessInfo,
        LogLine,
    );
    // A key the fixture has and Rust does not know is a failure of this test.
    let keys: Vec<&String> = doc.as_object().unwrap().keys().collect();
    for k in keys {
        assert!(
            seen.contains(&k.as_str()),
            "{k} is in the fixture but not in this test"
        );
    }
}

#[test]
fn a_success_outcome_has_no_other_field() {
    let v = serde_json::to_value(OpOutcome::done()).unwrap();
    assert_eq!(v, serde_json::json!({ "ok": true }));
}
