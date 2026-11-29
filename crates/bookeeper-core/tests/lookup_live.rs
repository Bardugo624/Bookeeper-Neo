//! The report piece by piece, the pause of failing sources and their counters.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bookeeper_core::lookup::{LookupService, Metadata, Provider, ProviderError, SourceStatus};

const ISBN: &str = "9780306406157";

#[derive(Clone, Copy)]
enum B {
    Found,
    Nothing,
    Fail,
    Limited,
}

struct Fake {
    name: &'static str,
    delay: Duration,
    behavior: std::sync::Mutex<B>,
    calls: Arc<AtomicUsize>,
}

impl Fake {
    fn new(name: &'static str, delay_ms: u64, behavior: B) -> (Arc<Self>, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let f = Arc::new(Self {
            name,
            delay: Duration::from_millis(delay_ms),
            behavior: std::sync::Mutex::new(behavior),
            calls: Arc::clone(&calls),
        });
        (f, calls)
    }
    fn set(&self, b: B) {
        *self.behavior.lock().unwrap() = b;
    }
}

struct Shared(Arc<Fake>);

#[async_trait::async_trait]
impl Provider for Shared {
    fn name(&self) -> &'static str {
        self.0.name
    }
    async fn lookup(&self, _isbn: &str) -> Result<Option<Metadata>, ProviderError> {
        self.0.calls.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(self.0.delay).await;
        let b = *self.0.behavior.lock().unwrap();
        match b {
            B::Found => Ok(Some(Metadata {
                title: Some(format!("Title of {}", self.0.name)),
                ..Default::default()
            })),
            B::Nothing => Ok(None),
            B::Fail => Err(ProviderError("boom".into())),
            B::Limited => Err(ProviderError::rate_limited(self.0.name)),
        }
    }
}

fn service(fakes: &[&Arc<Fake>]) -> LookupService {
    LookupService::with_providers(
        fakes
            .iter()
            .map(|f| Arc::new(Shared(Arc::clone(f))) as Arc<dyn Provider>)
            .collect(),
    )
}

fn status(s: &[bookeeper_core::lookup::ProviderStatus], id: &str) -> SourceStatus {
    s.iter().find(|p| p.id == id).unwrap().status
}

#[tokio::test]
async fn partial_returns_the_fast_source_and_pending_for_the_slow_one() {
    let (fast, _) = Fake::new("google-books", 0, B::Found);
    let (slow, _) = Fake::new("open-library", 400, B::Found);
    let svc = service(&[&fast, &slow]);
    let p = svc
        .lookup_partial(ISBN, false, 100, Duration::from_millis(100))
        .await;
    assert!(!p.complete);
    assert_eq!(
        status(&p.report.providers, "google-books"),
        SourceStatus::Found
    );
    assert_eq!(
        status(&p.report.providers, "open-library"),
        SourceStatus::Pending
    );
    assert_eq!(
        p.report.metadata.unwrap().title.as_deref(),
        Some("Title of google-books")
    );
}

#[tokio::test]
async fn partial_completes_and_then_serves_the_cache() {
    let (fast, _) = Fake::new("google-books", 0, B::Found);
    let (slow, calls) = Fake::new("open-library", 150, B::Found);
    let svc = service(&[&fast, &slow]);
    let first = svc
        .lookup_partial(ISBN, false, 100, Duration::from_millis(20))
        .await;
    assert!(!first.complete);
    let done = svc
        .lookup_partial(ISBN, false, 100, Duration::from_secs(5))
        .await;
    assert!(done.complete);
    assert_eq!(
        status(&done.report.providers, "open-library"),
        SourceStatus::Found
    );
    let cached = svc.lookup_partial(ISBN, false, 101, Duration::ZERO).await;
    assert!(cached.complete);
    assert_eq!(cached.report, done.report);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn two_callers_share_one_running_lookup() {
    let (a, ca) = Fake::new("google-books", 100, B::Found);
    let (b, cb) = Fake::new("open-library", 100, B::Found);
    let svc = Arc::new(service(&[&a, &b]));
    let s2 = Arc::clone(&svc);
    let t = tokio::spawn(async move { s2.lookup_report(ISBN, false, 100).await });
    tokio::time::sleep(Duration::from_millis(20)).await;
    let r1 = svc.lookup_report(ISBN, false, 100).await;
    let r2 = t.await.unwrap();
    assert_eq!(r1, r2);
    assert_eq!(ca.load(Ordering::SeqCst), 1);
    assert_eq!(cb.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn three_failures_pause_a_source_for_five_minutes() {
    let (f, calls) = Fake::new("google-books", 0, B::Fail);
    let svc = service(&[&f]);
    for i in 0..3 {
        svc.lookup_report(ISBN, false, 100 + i).await;
    }
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    let r = svc.lookup_report(ISBN, false, 110).await;
    assert_eq!(status(&r.providers, "google-books"), SourceStatus::Error);
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    assert_eq!(svc.stats(110)[0].paused_until, Some(102 + 300));
    // After the pause the source is tried again.
    svc.lookup_report(ISBN, false, 102 + 300).await;
    assert_eq!(calls.load(Ordering::SeqCst), 4);
}

#[tokio::test]
async fn a_paused_source_answers_error_without_being_called() {
    let (f, calls) = Fake::new("google-books", 0, B::Fail);
    let (g, _) = Fake::new("open-library", 0, B::Found);
    let svc = service(&[&f, &g]);
    for i in 0..3 {
        svc.lookup_report(ISBN, true, 100 + i).await;
    }
    let before = calls.load(Ordering::SeqCst);
    let r = svc.lookup_report(ISBN, true, 0).await;
    // `fresh` skips the pause, so use a non-fresh call on another ISBN.
    drop(r);
    let r = svc.lookup_report("9780306406158", false, 110).await;
    assert_eq!(status(&r.providers, "google-books"), SourceStatus::Error);
    assert_eq!(status(&r.providers, "open-library"), SourceStatus::Found);
    assert_eq!(calls.load(Ordering::SeqCst), before + 1);
}

#[tokio::test]
async fn fresh_skips_the_pause() {
    let (f, calls) = Fake::new("google-books", 0, B::Fail);
    let svc = service(&[&f]);
    for i in 0..3 {
        svc.lookup_report(ISBN, false, 100 + i).await;
    }
    svc.lookup_report(ISBN, true, 110).await;
    assert_eq!(calls.load(Ordering::SeqCst), 4);
}

#[tokio::test]
async fn rate_limited_pauses_for_fifteen_minutes() {
    let (f, calls) = Fake::new("google-books", 0, B::Limited);
    let svc = service(&[&f]);
    let r = svc.lookup_report(ISBN, false, 100).await;
    assert_eq!(
        status(&r.providers, "google-books"),
        SourceStatus::RateLimited
    );
    let r = svc.lookup_report(ISBN, false, 100 + 899).await;
    assert_eq!(
        status(&r.providers, "google-books"),
        SourceStatus::RateLimited
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(svc.stats(101)[0].paused_until, Some(1000));
    svc.lookup_report(ISBN, false, 1000).await;
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_success_after_the_pause_resets_the_count() {
    let (f, calls) = Fake::new("google-books", 0, B::Fail);
    let svc = service(&[&f]);
    for i in 0..3 {
        svc.lookup_report(ISBN, false, 100 + i).await;
    }
    f.set(B::Found);
    let r = svc.lookup_report(ISBN, false, 500).await;
    assert_eq!(status(&r.providers, "google-books"), SourceStatus::Found);
    assert_eq!(svc.stats(500)[0].paused_until, None);
    // Two new failures do not pause: the count restarted.
    f.set(B::Fail);
    svc.lookup_report(ISBN, true, 501).await;
    svc.lookup_report(ISBN, true, 502).await;
    let n = calls.load(Ordering::SeqCst);
    svc.lookup_report("9780306406158", false, 503).await;
    assert_eq!(calls.load(Ordering::SeqCst), n + 1);
}

#[tokio::test]
async fn stats_count_calls_found_empty_failed_and_time() {
    let (a, _) = Fake::new("sbn", 30, B::Found);
    let (b, _) = Fake::new("google-books", 0, B::Nothing);
    let (c, _) = Fake::new("open-library", 0, B::Fail);
    let svc = service(&[&b, &c, &a]);
    svc.lookup_report(ISBN, true, 100).await;
    let stats = svc.stats(100);
    let ids: Vec<_> = stats.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["sbn", "google-books", "open-library"]);
    let sbn = &stats[0];
    assert_eq!((sbn.calls, sbn.found, sbn.empty, sbn.failed), (1, 1, 0, 0));
    assert!(sbn.avg_ms >= 25);
    assert!(sbn.configured);
    let g = &stats[1];
    assert_eq!((g.calls, g.found, g.empty, g.failed), (1, 0, 1, 0));
    let o = &stats[2];
    assert_eq!((o.calls, o.found, o.empty, o.failed), (1, 0, 0, 1));
    assert!(svc.since() > 0);
}

#[tokio::test]
async fn was_unsettled_remembers_a_failed_source_for_an_hour() {
    let (a, _) = Fake::new("google-books", 0, B::Found);
    let (b, _) = Fake::new("open-library", 0, B::Fail);
    let svc = service(&[&a, &b]);
    assert!(!svc.was_unsettled(ISBN, 100));
    svc.lookup_report(ISBN, false, 100).await;
    assert!(svc.was_unsettled(ISBN, 100));
    assert!(svc.was_unsettled(ISBN, 100 + 3599));
    assert!(!svc.was_unsettled(ISBN, 100 + 3600));
    b.set(B::Found);
    svc.lookup_report(ISBN, true, 200).await;
    assert!(!svc.was_unsettled(ISBN, 200));
}

#[tokio::test]
async fn a_hidden_source_failure_is_not_unsettled() {
    let (a, _) = Fake::new("google-books", 0, B::Found);
    let (h, _) = Fake::new("annas-archive", 0, B::Fail);
    let svc = service(&[&a, &h]);
    svc.lookup_report(ISBN, false, 100).await;
    assert!(!svc.was_unsettled(ISBN, 100));
    assert!(svc.stats(100).iter().all(|s| s.id != "annas-archive"));
}

/// The first call is slow and fails; every later one is quick and finds the book.
struct SlowThenFast(AtomicUsize);

#[async_trait::async_trait]
impl Provider for SlowThenFast {
    fn name(&self) -> &'static str {
        "google-books"
    }
    async fn lookup(&self, _isbn: &str) -> Result<Option<Metadata>, ProviderError> {
        if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(200)).await;
            Err(ProviderError("late boom".into()))
        } else {
            Ok(Some(Metadata {
                title: Some("Fresh title".into()),
                ..Default::default()
            }))
        }
    }
}

#[tokio::test]
async fn a_stale_search_does_not_overwrite_a_fresh_one() {
    let svc = Arc::new(LookupService::with_providers(vec![
        Arc::new(SlowThenFast(AtomicUsize::new(0))) as Arc<dyn Provider>,
    ]));
    let s2 = Arc::clone(&svc);
    let stale = tokio::spawn(async move { s2.lookup_report(ISBN, false, 100).await });
    tokio::time::sleep(Duration::from_millis(30)).await;
    // The fresh search replaces the running one and ends first.
    let fresh = svc.lookup_report(ISBN, true, 100).await;
    assert_eq!(
        status(&fresh.providers, "google-books"),
        SourceStatus::Found
    );
    // The stale one ends afterwards, with its source in trouble.
    let stale = stale.await.unwrap();
    assert_eq!(
        status(&stale.providers, "google-books"),
        SourceStatus::Error
    );
    // Neither the cache nor the memory of sources shows the stale outcome.
    assert!(!svc.was_unsettled(ISBN, 101));
    assert_eq!(svc.lookup_report(ISBN, false, 102).await, fresh);
}
