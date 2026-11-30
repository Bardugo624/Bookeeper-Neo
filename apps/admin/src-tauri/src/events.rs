//! The events of the page (`CONTRATTO.md` §4), sent through Tauri.

use bookeeper_admin_core::model::{ProgressEvent, StatusEvent, TechLine};
use bookeeper_admin_core::progress::Sink;
use tauri::{AppHandle, Emitter};

pub const PROGRESS: &str = "admin://progress";
pub const TECH: &str = "admin://tech";
pub const STATUS: &str = "admin://status";

/// The `Sink` of the app: every event goes to the page.
pub struct TauriSink {
    app: AppHandle,
}

impl TauriSink {
    pub fn new(app: AppHandle) -> Self {
        TauriSink { app }
    }

    pub fn status(&self, e: &StatusEvent) {
        let _ = self.app.emit(STATUS, e);
    }
}

impl Sink for TauriSink {
    fn progress(&self, e: ProgressEvent) {
        let _ = self.app.emit(PROGRESS, e);
    }

    fn tech(&self, l: TechLine) {
        let _ = self.app.emit(TECH, l);
    }
}
