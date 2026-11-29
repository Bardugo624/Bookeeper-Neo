//! Pause of failing sources and their in-memory performance counters.
//!
//! The clock is passed in (`now`, unix seconds); only the call duration is measured here.

use std::collections::HashMap;
use std::sync::Mutex;

use serde::Serialize;
use utoipa::ToSchema;

use super::SourceStatus;

/// Consecutive failures that pause a source.
const FAILURES_TO_PAUSE: u32 = 3;
/// The failures must fall within this many seconds from the first.
const FAILURE_WINDOW: i64 = 10 * 60;
const PAUSE: i64 = 5 * 60;
const RATE_LIMIT_PAUSE: i64 = 15 * 60;

/// Performance of one visible source since the server started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ProviderStats {
    pub id: String,
    pub configured: bool,
    pub calls: u64,
    pub found: u64,
    pub empty: u64,
    pub failed: u64,
    pub avg_ms: u64,
    /// Unix seconds, only while the source is paused.
    pub paused_until: Option<i64>,
}

#[derive(Default)]
struct Entry {
    failures: u32,
    first_failure_at: i64,
    paused_until: i64,
    /// The pause was entered: one more failure pauses again at once.
    tripped: bool,
    rate_limited: bool,
    calls: u64,
    found: u64,
    empty: u64,
    failed: u64,
    total_ms: u64,
}

#[derive(Default)]
pub(super) struct Breaker {
    map: Mutex<HashMap<&'static str, Entry>>,
}

impl Breaker {
    /// The answer to give without calling the source, while it is paused.
    pub(super) fn paused(&self, name: &'static str, now: i64) -> Option<SourceStatus> {
        let map = self.map.lock().ok()?;
        let e = map.get(name)?;
        (e.paused_until > now).then_some(if e.rate_limited {
            SourceStatus::RateLimited
        } else {
            SourceStatus::Error
        })
    }

    /// Records the outcome of a real call.
    pub(super) fn record(&self, name: &'static str, status: SourceStatus, ms: u64, now: i64) {
        let Ok(mut map) = self.map.lock() else { return };
        let e = map.entry(name).or_default();
        e.calls += 1;
        e.total_ms += ms;
        match status {
            SourceStatus::Found | SourceStatus::Empty => {
                if status == SourceStatus::Found {
                    e.found += 1;
                } else {
                    e.empty += 1;
                }
                // A call that started before the pause does not end it: only the first
                // call after the pause is the probe.
                if e.paused_until <= now {
                    e.failures = 0;
                    e.tripped = false;
                    e.rate_limited = false;
                    e.paused_until = 0;
                }
            }
            SourceStatus::RateLimited => {
                e.failed += 1;
                e.tripped = true;
                e.rate_limited = true;
                e.paused_until = e.paused_until.max(now + RATE_LIMIT_PAUSE);
            }
            SourceStatus::Error | SourceStatus::Timeout => {
                e.failed += 1;
                if e.failures == 0 || now - e.first_failure_at > FAILURE_WINDOW {
                    e.failures = 0;
                    e.first_failure_at = now;
                }
                e.failures += 1;
                if e.tripped || e.failures >= FAILURES_TO_PAUSE {
                    e.tripped = true;
                    // Never shorten a pause already running (nor drop its rate limit).
                    if e.paused_until <= now {
                        e.rate_limited = false;
                        e.paused_until = now + PAUSE;
                    }
                }
            }
            SourceStatus::NotConfigured | SourceStatus::Pending => {
                e.calls -= 1;
                e.total_ms -= ms;
            }
        }
    }

    pub(super) fn stats(&self, id: &str, configured: bool, now: i64) -> ProviderStats {
        let map = self.map.lock().ok();
        let e = map.as_ref().and_then(|m| m.get(id));
        let (calls, found, empty, failed, total) = e.map_or((0, 0, 0, 0, 0), |e| {
            (e.calls, e.found, e.empty, e.failed, e.total_ms)
        });
        ProviderStats {
            id: id.to_string(),
            configured,
            calls,
            found,
            empty,
            failed,
            avg_ms: total.checked_div(calls).unwrap_or(0),
            paused_until: e.map(|e| e.paused_until).filter(|&u| u > now),
        }
    }
}
