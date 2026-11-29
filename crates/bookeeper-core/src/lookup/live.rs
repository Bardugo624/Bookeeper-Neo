//! The report that arrives piece by piece: one running search per ISBN, shared by every
//! caller, plus the memory of searches that ended with a source in trouble.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::watch;

use super::{
    breaker::ProviderStats, routing, Inner, LookupReport, LookupService, Metadata, SourceStatus,
    NEGATIVE_TTL, POSITIVE_TTL,
};

/// How long a search that ended with a failed source is remembered.
const UNSETTLED_MEMORY: i64 = 3600;
const MAX_UNSETTLED: usize = 5_000;

/// The report at one moment; `complete` once every source has answered.
#[derive(Debug, Clone, PartialEq)]
pub struct PartialReport {
    pub report: LookupReport,
    pub complete: bool,
}

type Answer = (usize, SourceStatus, Option<Metadata>);

#[derive(Default)]
pub(super) struct Progress {
    asked: Vec<usize>,
    answers: Vec<Answer>,
    done: Option<LookupReport>,
}

/// A running search.
#[derive(Clone)]
pub(super) struct Flight {
    tx: Arc<watch::Sender<Progress>>,
    fresh: bool,
}

impl LookupService {
    /// The report as it is after at most `wait`: the cache, or the running search (started
    /// here when there is none). Callers for the same ISBN share one search.
    pub async fn lookup_partial(
        &self,
        isbn_13: &str,
        fresh: bool,
        now: i64,
        wait: Duration,
    ) -> PartialReport {
        let inner = &self.inner;
        if !fresh {
            if let Some(report) = inner.cached(isbn_13, now) {
                return PartialReport {
                    report,
                    complete: true,
                };
            }
        }
        let mut rx = {
            let Ok(mut flights) = inner.flights.lock() else {
                return PartialReport {
                    report: LookupReport {
                        metadata: None,
                        providers: Vec::new(),
                    },
                    complete: false,
                };
            };
            // A search may have ended between the first look and the lock.
            if !fresh && !flights.contains_key(isbn_13) {
                if let Some(report) = inner.cached(isbn_13, now) {
                    return PartialReport {
                        report,
                        complete: true,
                    };
                }
            }
            // A fresh caller does not join a search that honours the pauses.
            match flights.get(isbn_13).filter(|f| f.fresh || !fresh) {
                Some(f) => f.tx.subscribe(),
                None => {
                    let (tx, rx) = watch::channel(Progress::default());
                    let tx = Arc::new(tx);
                    flights.insert(
                        isbn_13.to_string(),
                        Flight {
                            tx: Arc::clone(&tx),
                            fresh,
                        },
                    );
                    tokio::spawn(Arc::clone(inner).run(isbn_13.to_string(), fresh, now, tx));
                    rx
                }
            }
        };
        let finished = async { rx.wait_for(|p| p.done.is_some()).await.is_ok() };
        if wait == Duration::MAX {
            finished.await;
        } else {
            let _ = tokio::time::timeout(wait, finished).await;
        }
        let p = rx.borrow();
        match &p.done {
            Some(report) => PartialReport {
                report: report.clone(),
                complete: true,
            },
            None => PartialReport {
                report: inner.build_report(isbn_13, &p.asked, &p.answers).0,
                complete: false,
            },
        }
    }

    /// True when the last search for the ISBN, in the last hour, left a visible source in
    /// `error`, `timeout` or `rate_limited`.
    pub fn was_unsettled(&self, isbn_13: &str, now: i64) -> bool {
        let Ok(map) = self.inner.unsettled.lock() else {
            return false;
        };
        map.get(isbn_13)
            .is_some_and(|&(at, unsettled)| unsettled && now - at < UNSETTLED_MEMORY)
    }

    /// Calls and results of every visible source since the server started.
    pub fn stats(&self, now: i64) -> Vec<ProviderStats> {
        const ORDER: [&str; 7] = [
            "sbn",
            "google-books",
            "open-library",
            "loc",
            "dnb",
            "bnf",
            "bne",
        ];
        let inner = &self.inner;
        let mut visible: Vec<usize> = (0..inner.providers.len())
            .filter(|&i| inner.sources[i].name != super::HIDDEN_PROVIDER)
            .collect();
        visible.sort_by_key(|&i| {
            let name = inner.sources[i].name;
            (
                ORDER.iter().position(|n| *n == name).unwrap_or(ORDER.len()),
                i,
            )
        });
        visible
            .into_iter()
            .map(|i| {
                let p = &inner.providers[i];
                inner.breaker.stats(p.name(), p.configured(), now)
            })
            .collect()
    }
}

impl Inner {
    /// One search: the first round, the second only without a title, then the end.
    async fn run(
        self: Arc<Self>,
        isbn_13: String,
        fresh: bool,
        now: i64,
        tx: Arc<watch::Sender<Progress>>,
    ) {
        let guard = FlightGuard {
            inner: Arc::clone(&self),
            isbn: isbn_13.clone(),
            tx: Arc::clone(&tx),
        };
        let first = routing::first_round(&isbn_13, &self.sources);
        self.round(&isbn_13, &first, fresh, now, &tx).await;
        let has_title =
            super::merge_answers(&isbn_13, &self.sources, &tx.borrow().answers).is_some();
        if !has_title {
            let second = routing::second_round(&isbn_13, &self.sources);
            self.round(&isbn_13, &second, fresh, now, &tx).await;
        }

        let (report, all_settled, unsettled) = {
            let p = tx.borrow();
            let (report, all_settled) = self.build_report(&isbn_13, &p.asked, &p.answers);
            let unsettled = report.providers.iter().any(|s| {
                matches!(
                    s.status,
                    SourceStatus::Error | SourceStatus::Timeout | SourceStatus::RateLimited
                )
            });
            (report, all_settled, unsettled)
        };
        // A search that a fresh one has replaced leaves the cache and the memory alone: the
        // flights table is held while writing, so the replacement cannot slip in between.
        let flights = self.flights.lock();
        let current = flights.as_ref().map_or(true, |f| {
            f.get(&isbn_13).is_some_and(|f| Arc::ptr_eq(&f.tx, &tx))
        });
        if current {
            if report.metadata.is_some() {
                self.store(
                    &isbn_13,
                    report.metadata.clone(),
                    &report.providers,
                    now,
                    POSITIVE_TTL,
                );
            } else if all_settled {
                self.store(&isbn_13, None, &report.providers, now, NEGATIVE_TTL);
            }
            self.remember(&isbn_13, now, unsettled);
        }
        drop(flights);
        tx.send_modify(|p| p.done = Some(report));
        drop(guard);
    }

    /// Asks the given providers in parallel, publishing each answer as it arrives.
    async fn round(
        self: &Arc<Self>,
        isbn_13: &str,
        which: &[usize],
        fresh: bool,
        now: i64,
        tx: &Arc<watch::Sender<Progress>>,
    ) {
        tx.send_modify(|p| p.asked.extend_from_slice(which));
        let mut tasks = Vec::with_capacity(which.len());
        for &i in which {
            let inner = Arc::clone(self);
            let tx = Arc::clone(tx);
            let isbn = isbn_13.to_string();
            tasks.push(tokio::spawn(async move {
                let (status, m) = inner.call(i, &isbn, fresh, now).await;
                tx.send_modify(|p| p.answers.push((i, status, m)));
            }));
        }
        for (&i, t) in which.iter().zip(tasks) {
            if t.await.is_err() {
                tx.send_modify(|p| {
                    if !p.answers.iter().any(|(j, _, _)| *j == i) {
                        p.answers.push((i, SourceStatus::Error, None));
                    }
                });
            }
        }
    }

    /// One call to one source, through its pause.
    async fn call(
        &self,
        i: usize,
        isbn: &str,
        fresh: bool,
        now: i64,
    ) -> (SourceStatus, Option<Metadata>) {
        let p = &self.providers[i];
        let name = p.name();
        if !p.configured() {
            return (SourceStatus::NotConfigured, None);
        }
        if !fresh {
            if let Some(status) = self.breaker.paused(name, now) {
                return (status, None);
            }
        }
        let started = Instant::now();
        let (status, m) = match tokio::time::timeout(self.timeout, p.lookup(isbn)).await {
            Ok(Ok(Some(m))) => (SourceStatus::Found, Some(m)),
            Ok(Ok(None)) => (SourceStatus::Empty, None),
            Ok(Err(e)) => {
                tracing::debug!(provider = name, "lookup failed");
                let st = if e.is_rate_limited() {
                    SourceStatus::RateLimited
                } else {
                    SourceStatus::Error
                };
                (st, None)
            }
            Err(_) => {
                tracing::debug!(provider = name, "lookup timed out");
                (SourceStatus::Timeout, None)
            }
        };
        let ms = started.elapsed().as_millis() as u64;
        self.breaker.record(name, status, ms, now);
        (status, m)
    }

    fn remember(&self, isbn_13: &str, now: i64, unsettled: bool) {
        let Ok(mut map) = self.unsettled.lock() else {
            return;
        };
        if map.len() >= MAX_UNSETTLED {
            map.retain(|_, (at, _)| now - *at < UNSETTLED_MEMORY);
        }
        if map.len() < MAX_UNSETTLED || map.contains_key(isbn_13) {
            map.insert(isbn_13.to_string(), (now, unsettled));
        }
    }
}

/// Leaves the in-progress table when the search ends, even if its task panicked; in that
/// case the waiting callers get the report as it was.
struct FlightGuard {
    inner: Arc<Inner>,
    isbn: String,
    tx: Arc<watch::Sender<Progress>>,
}

impl Drop for FlightGuard {
    fn drop(&mut self) {
        self.tx.send_modify(|p| {
            if p.done.is_none() {
                p.done = Some(self.inner.build_report(&self.isbn, &p.asked, &p.answers).0);
            }
        });
        if let Ok(mut flights) = self.inner.flights.lock() {
            // A newer (fresh) search for the same ISBN may have replaced this one.
            if flights
                .get(&self.isbn)
                .is_some_and(|f| Arc::ptr_eq(&f.tx, &self.tx))
            {
                flights.remove(&self.isbn);
            }
        }
    }
}
