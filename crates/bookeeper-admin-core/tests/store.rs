use bookeeper_admin_core::error::ErrorCode;
use bookeeper_admin_core::model::*;
use bookeeper_admin_core::store::Store;

fn record(id: &str, name: &str) -> ServerRecord {
    ServerRecord::new(id.to_string(), name, Place::Local, None)
}

#[test]
fn open_insert_update_remove() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert!(store.list().is_empty());
    store.insert(record("b", "Beta")).unwrap();
    store.insert(record("a", "Alfa")).unwrap();
    assert_eq!(
        store.insert(record("a", "Again")).unwrap_err().code(),
        ErrorCode::InvalidInput
    );
    let names: Vec<_> = store.list().into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["Beta", "Alfa"], "the order of the file");

    let r = store
        .update(&"a".to_string(), |r| r.name = "Nuovo".into())
        .unwrap();
    assert_eq!(r.name, "Nuovo");
    assert_eq!(store.get(&"a".to_string()).unwrap().name, "Nuovo");
    assert_eq!(
        store.update(&"zz".to_string(), |_| {}).unwrap_err().code(),
        ErrorCode::NotFound
    );

    // What was written comes back on the next open.
    let again = Store::open(dir.path()).unwrap();
    assert_eq!(again.list().len(), 2);
    assert_eq!(again.get(&"a".to_string()).unwrap().name, "Nuovo");

    store.remove(&"b".to_string()).unwrap();
    assert_eq!(
        store.remove(&"b".to_string()).unwrap_err().code(),
        ErrorCode::NotFound
    );
    assert_eq!(Store::open(dir.path()).unwrap().list().len(), 1);
}

#[test]
fn writes_are_atomic_and_leave_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    store.insert(record("a", "Alfa")).unwrap();
    let files: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(files, ["servers.json"]);
}

#[test]
fn a_broken_file_is_an_error_and_is_not_lost() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("servers.json");
    std::fs::write(&path, "{ not json").unwrap();
    let err = Store::open(dir.path()).err().unwrap();
    assert_eq!(err.code(), ErrorCode::Io);
    assert!(err.detail().unwrap().contains("servers.json"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
}

#[test]
fn the_file_keeps_no_secret_fields() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    store.insert(record("a", "Alfa")).unwrap();
    let text = std::fs::read_to_string(dir.path().join("servers.json")).unwrap();
    assert!(text.contains("\"createdAt\""));
    assert!(!text.to_lowercase().contains("password"));
}

#[test]
fn journal_keeps_30_and_history_20() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let id = "a".to_string();
    store.insert(record("a", "Alfa")).unwrap();
    for i in 0..35 {
        store
            .journal(&id, JournalKind::Updated, vec![("to", format!("2.5.{i}"))])
            .unwrap();
    }
    for i in 0..25 {
        store
            .history(
                &id,
                HistoryEntry {
                    at: "t".into(),
                    from: None,
                    to: format!("2.5.{i}"),
                    result: HistoryResult::Ok,
                    seconds: Some(1),
                },
            )
            .unwrap();
    }
    let r = store.get(&id).unwrap();
    assert_eq!(r.journal.len(), 30);
    assert_eq!(
        r.journal[0].params["to"],
        Param::Text("2.5.34".into()),
        "the most recent first"
    );
    assert_eq!(r.history.len(), 20);
    assert_eq!(r.history[0].to, "2.5.24");
    assert_eq!(
        store
            .journal(&"zz".to_string(), JournalKind::Updated, vec![])
            .unwrap_err()
            .code(),
        ErrorCode::NotFound
    );
}

#[test]
fn summary_has_the_last_five_journal_entries() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let id = "a".to_string();
    store.insert(record("a", "Alfa")).unwrap();
    for i in 0..8 {
        store
            .journal(&id, JournalKind::Restarted, vec![("n", i.to_string())])
            .unwrap();
    }
    let s = store.get(&id).unwrap().summary();
    assert_eq!(s.journal.len(), 5);
    assert_eq!(s.journal[0].params["n"], Param::Text("7".into()));
    assert_eq!(s.journal[4].params["n"], Param::Text("3".into()));
}

#[test]
fn ids_are_12_lowercase_alphanumerics() {
    let id = new_server_id();
    assert_eq!(id.len(), 12);
    assert!(id
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));
    assert_ne!(id, new_server_id());
    assert_eq!(short_id(&id), &id[..6]);
    assert_eq!(short_id(&"ab".to_string()), "ab");
}
