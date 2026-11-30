//! `servers.json`: the list of servers, in Admin's data folder. No secrets.
//! Writes are atomic (a temporary file, then a rename).

use crate::error::{AdminError, ErrorCode};
use crate::model::{
    now_iso, HistoryEntry, JournalEntry, JournalKind, Param, ServerId, ServerRecord,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

const FILE: &str = "servers.json";
const JOURNAL_MAX: usize = 30;
const HISTORY_MAX: usize = 20;

#[derive(Serialize, Deserialize, Default)]
struct Doc {
    #[serde(default)]
    servers: Vec<ServerRecord>,
}

pub struct Store {
    path: PathBuf,
    servers: Mutex<Vec<ServerRecord>>,
}

impl Store {
    /// Opens `servers.json` in `dir` (created when missing). A file that cannot be read
    /// is an error and is left as it is.
    pub fn open(dir: &Path) -> Result<Store, AdminError> {
        std::fs::create_dir_all(dir).map_err(AdminError::io)?;
        let path = dir.join(FILE);
        let servers = match std::fs::read(&path) {
            Ok(bytes) => {
                serde_json::from_slice::<Doc>(&bytes)
                    .map_err(|e| {
                        AdminError::io(format!(
                            "{FILE} is not readable ({e}); the file was left as it is"
                        ))
                    })?
                    .servers
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(AdminError::io(e)),
        };
        Ok(Store {
            path,
            servers: Mutex::new(servers),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Vec<ServerRecord>> {
        self.servers.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn write(&self, servers: &[ServerRecord]) -> Result<(), AdminError> {
        #[derive(Serialize)]
        struct Out<'a> {
            servers: &'a [ServerRecord],
        }
        let bytes = serde_json::to_vec_pretty(&Out { servers }).map_err(AdminError::io)?;
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, bytes).map_err(AdminError::io)?;
        std::fs::rename(&tmp, &self.path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            AdminError::io(e)
        })
    }

    /// The servers, in the order of the file.
    pub fn list(&self) -> Vec<ServerRecord> {
        self.lock().clone()
    }

    pub fn get(&self, id: &ServerId) -> Option<ServerRecord> {
        self.lock().iter().find(|r| &r.id == id).cloned()
    }

    pub fn insert(&self, r: ServerRecord) -> Result<(), AdminError> {
        let mut all = self.lock();
        if all.iter().any(|x| x.id == r.id) {
            return Err(AdminError::invalid("duplicate server id"));
        }
        all.push(r);
        if let Err(e) = self.write(&all) {
            all.pop();
            return Err(e);
        }
        Ok(())
    }

    /// Changes a record and saves. When the save fails, memory goes back to what it was.
    pub fn update<F: FnOnce(&mut ServerRecord)>(
        &self,
        id: &ServerId,
        f: F,
    ) -> Result<ServerRecord, AdminError> {
        let mut all = self.lock();
        let i = all
            .iter()
            .position(|r| &r.id == id)
            .ok_or_else(|| AdminError::new(ErrorCode::NotFound, None))?;
        let before = all[i].clone();
        f(&mut all[i]);
        if let Err(e) = self.write(&all) {
            all[i] = before;
            return Err(e);
        }
        Ok(all[i].clone())
    }

    pub fn remove(&self, id: &ServerId) -> Result<(), AdminError> {
        let mut all = self.lock();
        let i = all
            .iter()
            .position(|r| &r.id == id)
            .ok_or_else(|| AdminError::new(ErrorCode::NotFound, None))?;
        let removed = all.remove(i);
        if let Err(e) = self.write(&all) {
            all.insert(i, removed);
            return Err(e);
        }
        Ok(())
    }

    /// Adds an entry to the journal of a server: the most recent first, 30 at most.
    pub fn journal(
        &self,
        id: &ServerId,
        kind: JournalKind,
        params: Vec<(&str, String)>,
    ) -> Result<(), AdminError> {
        let entry = JournalEntry {
            at: now_iso(),
            kind,
            params: params
                .into_iter()
                .map(|(k, v)| (k.to_string(), Param::Text(v)))
                .collect(),
        };
        self.update(id, |r| {
            r.journal.insert(0, entry);
            r.journal.truncate(JOURNAL_MAX);
        })
        .map(|_| ())
    }

    /// Adds an entry to the update history: the most recent first, 20 at most.
    pub fn history(&self, id: &ServerId, entry: HistoryEntry) -> Result<(), AdminError> {
        self.update(id, |r| {
            r.history.insert(0, entry);
            r.history.truncate(HISTORY_MAX);
        })
        .map(|_| ())
    }
}
