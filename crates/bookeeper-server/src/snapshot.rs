//! Database copy, return to a copy, and the lock that keeps two servers apart.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use bookeeper_core::lookup::google::KeyCheck;
use rusqlite::{Connection, OpenFlags};

use crate::StartError;

const DB_FILE: &str = "bookeeper.sqlite";
const LOCK_FILE: &str = "server.lock";

fn snap_err(msg: impl std::fmt::Display) -> StartError {
    StartError::Snapshot(msg.to_string())
}

/// Takes `<data_dir>/server.lock` (creating the folder); the lock lasts as long as the
/// returned file stays open.
pub fn server_lock(data_dir: &Path) -> Result<File, StartError> {
    try_lock(data_dir, "un altro server usa già questa cartella")
}

fn try_lock(data_dir: &Path, busy: &str) -> Result<File, StartError> {
    std::fs::create_dir_all(data_dir).map_err(|source| StartError::DataDir {
        path: data_dir.to_path_buf(),
        source,
    })?;
    let path = data_dir.join(LOCK_FILE);
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|source| StartError::DataDir { path, source })?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(StartError::Locked(busy.to_string())),
        Err(TryLockError::Error(e)) => Err(StartError::DataDir {
            path: data_dir.join(LOCK_FILE),
            source: e,
        }),
    }
}

/// Copies the database to `to` with `VACUUM INTO`, without migrating it. Refuses an
/// existing file. With `keep`, only the newest `keep` `pre-*.sqlite` files of the same
/// folder (by modification time) remain.
pub fn snapshot(data_dir: &Path, to: &Path, keep: Option<usize>) -> Result<PathBuf, StartError> {
    let db = data_dir.join(DB_FILE);
    if !db.is_file() {
        return Err(snap_err(format!(
            "nessun database in {}",
            data_dir.display()
        )));
    }
    if to.exists() {
        return Err(snap_err(format!("{} esiste già", to.display())));
    }
    let dir = match to.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    std::fs::create_dir_all(&dir).map_err(snap_err)?;
    let conn = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| snap_err(format!("database non apribile: {e}")))?;
    conn.execute("VACUUM INTO ?1", [to.to_string_lossy().as_ref()])
        .map_err(|e| snap_err(format!("copia non riuscita: {e}")))?;
    drop(conn);
    if let Some(keep) = keep {
        prune(&dir, keep);
    }
    Ok(to.to_path_buf())
}

fn prune(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(SystemTime, std::ffi::OsString, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name();
            let n = name.to_string_lossy();
            if !(n.starts_with("pre-") && n.ends_with(".sqlite")) {
                return None;
            }
            let meta = e.metadata().ok()?;
            meta.is_file().then(|| {
                (
                    meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    name,
                    e.path(),
                )
            })
        })
        .collect();
    // Newest first; the name breaks ties so the choice is stable.
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    for (_, _, path) in files.into_iter().skip(keep) {
        let _ = std::fs::remove_file(path);
    }
}

/// Puts the copy `from` in place of the database. The copy is checked first, then the
/// server lock is tried (held: the server is on), then the old database files are
/// renamed with `.replaced-<AAAAMMGGThhmmssZ>` and the copy is written.
/// The copy goes to `bookeeper.sqlite.restoring` first, so a failed copy touches nothing.
pub fn restore(data_dir: &Path, from: &Path, now: SystemTime) -> Result<(), StartError> {
    if !from.is_file() {
        return Err(snap_err(format!("{} non esiste", from.display())));
    }
    let conn = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| snap_err(format!("la copia non è apribile: {e}")))?;
    let verdict: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(|e| snap_err(format!("la copia non è valida: {e}")))?;
    drop(conn);
    if verdict != "ok" {
        return Err(snap_err(format!("la copia non è valida: {verdict}")));
    }
    let _lock = try_lock(
        data_dir,
        "il server è acceso: fermalo prima di ripristinare",
    )?;
    // Copy first, next to the live files: a copy that stops halfway (full disk) leaves
    // only the temporary file, which is removed, and the originals stay where they are.
    let tmp = data_dir.join(format!("{DB_FILE}.restoring"));
    if let Err(e) = std::fs::copy(from, &tmp) {
        let _ = std::fs::remove_file(&tmp);
        return Err(snap_err(e));
    }
    let suffix = format!(".replaced-{}", stamp(now));
    for ext in ["", "-wal", "-shm"] {
        let old = data_dir.join(format!("{DB_FILE}{ext}"));
        if old.exists() {
            let renamed = data_dir.join(format!("{DB_FILE}{ext}{suffix}"));
            if let Err(e) = std::fs::rename(&old, renamed) {
                let _ = std::fs::remove_file(&tmp);
                return Err(snap_err(e));
            }
        }
    }
    std::fs::rename(&tmp, data_dir.join(DB_FILE)).map_err(snap_err)?;
    Ok(())
}

/// `AAAAMMGGThhmmssZ`, in UTC.
fn stamp(t: SystemTime) -> String {
    let secs = t
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// The `check-source` line; `None` means no key was given.
pub fn check_source_line(source: &str, check: Option<KeyCheck>) -> String {
    let status = check.map_or("not_configured", KeyCheck::as_str);
    format!("{{\"source\":\"{source}\",\"status\":\"{status}\"}}")
}
