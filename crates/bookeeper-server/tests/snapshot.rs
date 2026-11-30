use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use bookeeper_server::snapshot::{restore, server_lock, snapshot};
use rusqlite::Connection;

fn make_db(dir: &Path, rows: &[&str]) {
    fs::create_dir_all(dir).unwrap();
    let c = Connection::open(dir.join("bookeeper.sqlite")).unwrap();
    c.execute_batch("CREATE TABLE t (v TEXT)").unwrap();
    for r in rows {
        c.execute("INSERT INTO t VALUES (?1)", [r]).unwrap();
    }
}

fn values(path: &Path) -> Vec<String> {
    let c = Connection::open(path).unwrap();
    let mut st = c.prepare("SELECT v FROM t ORDER BY v").unwrap();
    st.query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn snapshot_copies_the_rows() {
    let d = tempfile::tempdir().unwrap();
    make_db(d.path(), &["a", "b"]);
    let to = d.path().join("backups/new/pre-1.sqlite");
    assert_eq!(snapshot(d.path(), &to, None).unwrap(), to);
    assert_eq!(values(&to), ["a", "b"]);
}

#[test]
fn snapshot_refuses_an_existing_file() {
    let d = tempfile::tempdir().unwrap();
    make_db(d.path(), &["a"]);
    let to = d.path().join("pre-1.sqlite");
    fs::write(&to, "x").unwrap();
    assert!(snapshot(d.path(), &to, None).is_err());
    assert_eq!(fs::read_to_string(&to).unwrap(), "x");
}

#[test]
fn snapshot_keep_prunes_the_oldest() {
    let d = tempfile::tempdir().unwrap();
    make_db(d.path(), &["a"]);
    let out = d.path().join("out");
    fs::create_dir_all(&out).unwrap();
    let base = SystemTime::now() - Duration::from_secs(10_000);
    for i in 0..3u64 {
        let p = out.join(format!("pre-{i}.sqlite"));
        fs::write(&p, "old").unwrap();
        let f = fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(base + Duration::from_secs(i * 100)).unwrap();
    }
    fs::write(out.join("other.sqlite"), "keep me").unwrap();
    snapshot(d.path(), &out.join("pre-new.sqlite"), Some(2)).unwrap();
    let mut names: Vec<String> = fs::read_dir(&out)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["other.sqlite", "pre-2.sqlite", "pre-new.sqlite"]);
}

#[test]
fn snapshot_does_not_migrate() {
    let d = tempfile::tempdir().unwrap();
    make_db(d.path(), &["a"]);
    let to = d.path().join("pre-1.sqlite");
    snapshot(d.path(), &to, None).unwrap();
    let c = Connection::open(&to).unwrap();
    let n: i64 = c
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1);
}

#[test]
fn restore_replaces_and_keeps_the_old_files() {
    let d = tempfile::tempdir().unwrap();
    make_db(d.path(), &["old"]);
    fs::write(d.path().join("bookeeper.sqlite-wal"), "wal").unwrap();
    fs::write(d.path().join("bookeeper.sqlite-shm"), "shm").unwrap();
    let copy_dir = tempfile::tempdir().unwrap();
    make_db(copy_dir.path(), &["new"]);
    let from = copy_dir.path().join("bookeeper.sqlite");
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    restore(d.path(), &from, now).unwrap();
    assert_eq!(values(&d.path().join("bookeeper.sqlite")), ["new"]);
    let sfx = ".replaced-20231114T221320Z";
    assert_eq!(
        values(&d.path().join(format!("bookeeper.sqlite{sfx}"))),
        ["old"]
    );
    assert_eq!(
        fs::read_to_string(d.path().join(format!("bookeeper.sqlite-wal{sfx}"))).unwrap(),
        "wal"
    );
    assert_eq!(
        fs::read_to_string(d.path().join(format!("bookeeper.sqlite-shm{sfx}"))).unwrap(),
        "shm"
    );
    assert!(!d.path().join("bookeeper.sqlite-wal").exists());
}

#[test]
fn restore_checks_the_copy_first() {
    let d = tempfile::tempdir().unwrap();
    make_db(d.path(), &["old"]);
    let bad = d.path().join("bad.sqlite");
    fs::write(&bad, vec![0x42u8; 4096]).unwrap();
    assert!(restore(d.path(), &bad, SystemTime::now()).is_err());
    assert_eq!(values(&d.path().join("bookeeper.sqlite")), ["old"]);
    assert!(!fs::read_dir(d.path()).unwrap().any(|e| e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .contains("replaced")));
}

#[test]
fn restore_refuses_while_the_lock_is_held() {
    let d = tempfile::tempdir().unwrap();
    make_db(d.path(), &["old"]);
    let copy_dir = tempfile::tempdir().unwrap();
    make_db(copy_dir.path(), &["new"]);
    let _lock = server_lock(d.path()).unwrap();
    let err = restore(
        d.path(),
        &copy_dir.path().join("bookeeper.sqlite"),
        SystemTime::now(),
    )
    .unwrap_err();
    assert!(err.to_string().contains("il server è acceso"), "{err}");
    assert_eq!(values(&d.path().join("bookeeper.sqlite")), ["old"]);
}

#[test]
fn a_second_server_lock_fails() {
    let d = tempfile::tempdir().unwrap();
    let first = server_lock(d.path()).unwrap();
    let err = server_lock(d.path()).unwrap_err();
    assert!(err.to_string().contains("un altro server"), "{err}");
    drop(first);
    server_lock(d.path()).unwrap();
}

#[test]
fn keep_zero_is_refused() {
    use clap::Parser;
    let args = |k: &str| {
        bookeeper_server::Cli::try_parse_from([
            "bookeeper-server",
            "snapshot",
            "--to",
            "/tmp/pre-1.sqlite",
            "--keep",
            k,
        ])
    };
    assert!(args("0").is_err());
    assert!(args("1").is_ok());
}

#[test]
fn a_failed_copy_leaves_the_live_files_in_place() {
    let d = tempfile::tempdir().unwrap();
    make_db(d.path(), &["old"]);
    fs::write(d.path().join("bookeeper.sqlite-wal"), "wal").unwrap();
    // A directory where the temporary copy goes makes the copy fail.
    fs::create_dir(d.path().join("bookeeper.sqlite.restoring")).unwrap();
    let copy_dir = tempfile::tempdir().unwrap();
    make_db(copy_dir.path(), &["new"]);
    let from = copy_dir.path().join("bookeeper.sqlite");
    assert!(restore(d.path(), &from, SystemTime::now()).is_err());
    // Checked before opening the database, which would drop the stray wal file.
    assert_eq!(
        fs::read_to_string(d.path().join("bookeeper.sqlite-wal")).unwrap(),
        "wal"
    );
    assert_eq!(values(&d.path().join("bookeeper.sqlite")), ["old"]);
    assert!(!fs::read_dir(d.path()).unwrap().any(|e| e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .contains("replaced")));
}
