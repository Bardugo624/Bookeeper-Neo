mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bookeeper_core::auth::Role;
use bookeeper_core::lookup::{LookupService, Metadata, Provider, ProviderError};
use common::*;

const ISBN: &str = "9780306406157";
const DAY: i64 = 24 * 3600;

enum Behavior {
    Found(Metadata),
    Nothing,
    Fail,
    Hang,
    Delay(Duration, Metadata),
}

struct Fake {
    name: &'static str,
    behavior: Behavior,
    calls: Arc<AtomicUsize>,
}

#[async_trait::async_trait]
impl Provider for Fake {
    fn name(&self) -> &'static str {
        self.name
    }
    async fn lookup(&self, _isbn: &str) -> Result<Option<Metadata>, ProviderError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        match &self.behavior {
            Behavior::Found(m) => Ok(Some(m.clone())),
            Behavior::Nothing => Ok(None),
            Behavior::Fail => Err(ProviderError("boom".into())),
            Behavior::Hang => std::future::pending().await,
            Behavior::Delay(d, m) => {
                tokio::time::sleep(*d).await;
                Ok(Some(m.clone()))
            }
        }
    }
}

fn fake(name: &'static str, behavior: Behavior) -> (Arc<dyn Provider>, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    (
        Arc::new(Fake {
            name,
            behavior,
            calls: calls.clone(),
        }),
        calls,
    )
}

fn meta(title: &str) -> Metadata {
    Metadata {
        title: Some(title.into()),
        ..Default::default()
    }
}

fn svc(ps: Vec<Arc<dyn Provider>>) -> LookupService {
    LookupService::with_providers(ps)
}

#[tokio::test]
async fn first_non_empty_field_wins_in_provider_order() {
    let (a, _) = fake(
        "a",
        Behavior::Delay(
            Duration::from_millis(60),
            Metadata {
                title: Some("A".into()),
                publisher: Some("".into()),
                ..Default::default()
            },
        ),
    );
    let (b, _) = fake(
        "b",
        Behavior::Found(Metadata {
            title: Some("B".into()),
            publisher: Some("Pub B".into()),
            page_count: Some(100),
            ..Default::default()
        }),
    );
    let m = svc(vec![a, b]).lookup(ISBN, false, 0).await.unwrap();
    assert_eq!(m.title.as_deref(), Some("A"));
    assert_eq!(m.publisher.as_deref(), Some("Pub B"));
    assert_eq!(m.page_count, Some(100));
}

#[tokio::test]
async fn authors_come_from_the_first_non_empty_list() {
    let (a, _) = fake("a", Behavior::Found(meta("T")));
    let (b, _) = fake(
        "b",
        Behavior::Found(Metadata {
            authors: vec!["Bea".into()],
            ..Default::default()
        }),
    );
    let (c, _) = fake(
        "c",
        Behavior::Found(Metadata {
            authors: vec!["Cid".into(), "Dan".into()],
            ..Default::default()
        }),
    );
    let m = svc(vec![a, b, c]).lookup(ISBN, false, 0).await.unwrap();
    assert_eq!(m.authors, vec!["Bea".to_string()]);
}

#[tokio::test]
async fn cover_candidates_are_merged_deduplicated_and_https_only() {
    let (a, _) = fake(
        "a",
        Behavior::Found(Metadata {
            title: Some("T".into()),
            cover_candidates: vec!["https://x/1".into(), "http://x/2".into()],
            ..Default::default()
        }),
    );
    let (b, _) = fake(
        "b",
        Behavior::Found(Metadata {
            cover_candidates: vec!["https://x/3".into(), "https://x/1".into()],
            ..Default::default()
        }),
    );
    let m = svc(vec![a, b]).lookup(ISBN, false, 0).await.unwrap();
    assert_eq!(
        m.cover_candidates,
        vec![
            "https://x/1".to_string(),
            "https://x/3".to_string(),
            format!("https://covers.openlibrary.org/b/isbn/{ISBN}-L.jpg?default=false")
        ]
    );
}

#[tokio::test]
async fn sources_lists_contributors_in_provider_order() {
    let (a, _) = fake("a", Behavior::Found(meta("T")));
    let (b, _) = fake("b", Behavior::Nothing);
    let (c, _) = fake("c", Behavior::Found(meta("T"))); // adds nothing new
    let (d, _) = fake(
        "d",
        Behavior::Found(Metadata {
            genre: Some("Sci".into()),
            ..Default::default()
        }),
    );
    let m = svc(vec![a, b, c, d]).lookup(ISBN, false, 0).await.unwrap();
    assert_eq!(m.sources, vec!["a", "d"]);
}

#[tokio::test]
async fn failing_and_slow_providers_are_skipped() {
    let (a, _) = fake("a", Behavior::Fail);
    let (b, _) = fake("b", Behavior::Hang);
    let (c, _) = fake("c", Behavior::Found(meta("C")));
    let s = svc(vec![a, b, c]).with_timeout(Duration::from_millis(50));
    let m = s.lookup(ISBN, false, 0).await.unwrap();
    assert_eq!(m.title.as_deref(), Some("C"));
    assert_eq!(m.sources, vec!["c"]);
}

#[tokio::test]
async fn no_title_anywhere_is_none() {
    let (a, _) = fake(
        "a",
        Behavior::Found(Metadata {
            publisher: Some("P".into()),
            ..Default::default()
        }),
    );
    let (b, _) = fake("b", Behavior::Nothing);
    assert!(svc(vec![a, b]).lookup(ISBN, false, 0).await.is_none());
}

#[tokio::test]
async fn isbn_10_is_derived_for_978() {
    let (a, _) = fake("a", Behavior::Found(meta("T")));
    let s = svc(vec![a]);
    let m = s.lookup(ISBN, false, 0).await.unwrap();
    assert_eq!(m.isbn_13.as_deref(), Some(ISBN));
    assert_eq!(m.isbn_10.as_deref(), Some("0306406152"));
    let m = s.lookup("9791032305690", false, 0).await.unwrap();
    assert_eq!(m.isbn_13.as_deref(), Some("9791032305690"));
    assert_eq!(m.isbn_10, None);
}

#[tokio::test]
async fn positive_results_are_cached_for_thirty_days() {
    let (a, calls) = fake("a", Behavior::Found(meta("T")));
    let s = svc(vec![a]);
    assert!(s.lookup(ISBN, false, 1000).await.is_some());
    assert!(s.lookup(ISBN, false, 1000 + 30 * DAY - 1).await.is_some());
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(s.lookup(ISBN, false, 1000 + 30 * DAY + 1).await.is_some());
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn negative_results_are_cached_for_a_day() {
    let (a, calls) = fake("a", Behavior::Nothing);
    let s = svc(vec![a]);
    assert!(s.lookup(ISBN, false, 1000).await.is_none());
    assert!(s.lookup(ISBN, false, 1000 + DAY - 1).await.is_none());
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(s.lookup(ISBN, false, 1000 + DAY + 1).await.is_none());
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn fresh_bypasses_and_refreshes_the_cache() {
    let (a, calls) = fake("a", Behavior::Found(meta("T")));
    let s = svc(vec![a]);
    s.lookup(ISBN, false, 0).await;
    s.lookup(ISBN, true, 10).await;
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    // Refreshed entry lives 30 days from the fresh call.
    s.lookup(ISBN, false, 10 + 30 * DAY - 1).await;
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn total_failure_is_not_cached() {
    let (a, ca) = fake("a", Behavior::Fail);
    let (b, cb) = fake("b", Behavior::Fail);
    let s = svc(vec![a, b]);
    assert!(s.lookup(ISBN, false, 0).await.is_none());
    assert!(s.lookup(ISBN, false, 1).await.is_none());
    assert_eq!(ca.load(Ordering::SeqCst), 2);
    assert_eq!(cb.load(Ordering::SeqCst), 2);
    assert_eq!(s.cache_len(), 0);
}

#[tokio::test]
async fn cache_is_bounded() {
    let (a, _) = fake("a", Behavior::Found(meta("T")));
    let s = svc(vec![a]);
    for i in 0..5001u32 {
        // Cache keys need not be valid ISBNs.
        s.lookup(&format!("978{i:010}"), false, i64::from(i)).await;
    }
    assert_eq!(s.cache_len(), 5000);
}

async fn route_state(ps: Vec<Arc<dyn Provider>>) -> Seeded {
    let mut s = seed(Role::Owner, None, None).await;
    s.state.lookup = Arc::new(LookupService::with_providers(ps));
    s
}

#[tokio::test]
async fn route_returns_metadata() {
    let (a, _) = fake("a", Behavior::Found(meta("Dune")));
    let s = route_state(vec![a]).await;
    let (st, _, body) = call(
        &s.state,
        "GET",
        &format!("/api/v1/lookup/isbn/{ISBN}"),
        Some(&s.session.access_token),
        None,
    )
    .await;
    assert_eq!(st, 200);
    assert_eq!(body["title"], "Dune");
    assert_eq!(body["isbn_13"], ISBN);
}

#[tokio::test]
async fn route_accepts_isbn_10_and_hyphens() {
    let (a, _) = fake("a", Behavior::Found(meta("Dune")));
    let s = route_state(vec![a]).await;
    for raw in ["0306406152", "0-306-40615-2", "978-0-306-40615-7"] {
        let (st, _, body) = call(
            &s.state,
            "GET",
            &format!("/api/v1/lookup/isbn/{raw}"),
            Some(&s.session.access_token),
            None,
        )
        .await;
        assert_eq!(st, 200, "{raw}");
        assert_eq!(body["isbn_13"], ISBN, "{raw}");
    }
}

#[tokio::test]
async fn route_rejects_bad_checksums() {
    let (a, calls) = fake("a", Behavior::Found(meta("Dune")));
    let s = route_state(vec![a]).await;
    for raw in ["9780306406158", "0306406153", "abc"] {
        let (st, _, body) = call(
            &s.state,
            "GET",
            &format!("/api/v1/lookup/isbn/{raw}"),
            Some(&s.session.access_token),
            None,
        )
        .await;
        assert_eq!(st, 422, "{raw}");
        assert_eq!(body["error_code"], "validation");
    }
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn route_unknown_isbn_is_isbn_not_found() {
    let (a, _) = fake("a", Behavior::Nothing);
    let s = route_state(vec![a]).await;
    let (st, _, body) = call(
        &s.state,
        "GET",
        &format!("/api/v1/lookup/isbn/{ISBN}"),
        Some(&s.session.access_token),
        None,
    )
    .await;
    assert_eq!(st, 404);
    assert_eq!(body["error_code"], "isbn_not_found");
}

#[tokio::test]
async fn route_rejects_malformed_fresh_with_validation() {
    let (a, _) = fake("a", Behavior::Found(meta("Dune")));
    let s = route_state(vec![a]).await;
    let (st, _, body) = call(
        &s.state,
        "GET",
        &format!("/api/v1/lookup/isbn/{ISBN}?fresh=yes"),
        Some(&s.session.access_token),
        None,
    )
    .await;
    assert_eq!(st, 422);
    assert_eq!(body["error_code"], "validation");
}

#[tokio::test]
async fn route_needs_a_token() {
    let (a, _) = fake("a", Behavior::Found(meta("Dune")));
    let s = route_state(vec![a]).await;
    let (st, _, _) = call(
        &s.state,
        "GET",
        &format!("/api/v1/lookup/isbn/{ISBN}"),
        None,
        None,
    )
    .await;
    assert_eq!(st, 401);
}

#[tokio::test]
async fn guest_can_look_up() {
    let (a, _) = fake("a", Behavior::Found(meta("Dune")));
    let mut s = seed(Role::Guest, None, None).await;
    s.state.lookup = Arc::new(LookupService::with_providers(vec![a]));
    let (st, _, _) = call(
        &s.state,
        "GET",
        &format!("/api/v1/lookup/isbn/{ISBN}"),
        Some(&s.session.access_token),
        None,
    )
    .await;
    assert_eq!(st, 200);
}

#[tokio::test]
async fn report_lists_the_asked_sources_in_contract_order() {
    let (loc, _) = fake("loc", Behavior::Nothing);
    let (ol, _) = fake("open-library", Behavior::Fail);
    let (g, _) = fake("google-books", Behavior::Found(meta("Dune")));
    let (sbn, _) = fake("sbn", Behavior::Hang);
    let (annas, _) = fake("annas-archive", Behavior::Found(meta("Hidden")));
    let mut s = seed(Role::Owner, None, None).await;
    s.state.lookup = Arc::new(
        LookupService::with_providers(vec![g, sbn, ol, loc, annas])
            .with_timeout(Duration::from_millis(50)),
    );
    let (st, _, body) = call(
        &s.state,
        "GET",
        &format!("/api/v1/lookup/isbn/{ISBN}/report"),
        Some(&s.session.access_token),
        None,
    )
    .await;
    assert_eq!(st, 200);
    assert_eq!(body["metadata"]["title"], "Dune");
    let ps: Vec<(String, String)> = body["providers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["id"].as_str().unwrap().to_string(),
                p["status"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    // 9780…: the prefix library (loc) first; Google Books gave a title, so SBN (a library of
    // another prefix, second round) is not asked and not listed.
    let expect = [
        ("loc", "empty"),
        ("google-books", "found"),
        ("open-library", "error"),
    ];
    assert_eq!(
        ps,
        expect
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn report_of_an_unknown_isbn_has_no_metadata_and_the_statuses() {
    let (a, _) = fake("sbn", Behavior::Nothing);
    let (b, _) = fake("loc", Behavior::Nothing);
    let s = route_state(vec![a, b]).await;
    let (st, _, body) = call(
        &s.state,
        "GET",
        &format!("/api/v1/lookup/isbn/{ISBN}/report?fresh=true"),
        Some(&s.session.access_token),
        None,
    )
    .await;
    assert_eq!(st, 200);
    assert!(body["metadata"].is_null());
    assert_eq!(body["providers"][0]["id"], "loc");
    assert_eq!(body["providers"][0]["status"], "empty");
    assert_eq!(body["providers"][1]["id"], "sbn");
    let (st, _, _) = call(
        &s.state,
        "GET",
        "/api/v1/lookup/isbn/abc/report",
        Some(&s.session.access_token),
        None,
    )
    .await;
    assert_eq!(st, 422);
}

#[tokio::test]
async fn the_old_endpoint_is_unchanged() {
    let (a, _) = fake("sbn", Behavior::Nothing);
    let s = route_state(vec![a]).await;
    let (st, _, body) = call(
        &s.state,
        "GET",
        &format!("/api/v1/lookup/isbn/{ISBN}"),
        Some(&s.session.access_token),
        None,
    )
    .await;
    assert_eq!(st, 404);
    assert_eq!(body["error_code"], "isbn_not_found");
    assert!(body.get("providers").is_none());
    let (b, _) = fake("sbn", Behavior::Found(meta("Dune")));
    let s = route_state(vec![b]).await;
    let (st, _, body) = call(
        &s.state,
        "GET",
        &format!("/api/v1/lookup/isbn/{ISBN}"),
        Some(&s.session.access_token),
        None,
    )
    .await;
    assert_eq!(st, 200);
    assert_eq!(body["title"], "Dune");
    assert!(body.get("metadata").is_none());
}

#[tokio::test]
async fn report_without_partial_is_complete() {
    let (a, _) = fake("loc", Behavior::Found(meta("Dune")));
    let s = route_state(vec![a]).await;
    let (st, _, body) = call(
        &s.state,
        "GET",
        &format!("/api/v1/lookup/isbn/{ISBN}/report"),
        Some(&s.session.access_token),
        None,
    )
    .await;
    assert_eq!(st, 200);
    assert_eq!(body["complete"], true);
    assert_eq!(body["metadata"]["title"], "Dune");
}

#[tokio::test]
async fn partial_report_carries_pending_and_complete_false() {
    let (slow, _) = fake("loc", Behavior::Hang);
    let (g, _) = fake("google-books", Behavior::Found(meta("Dune")));
    let mut s = seed(Role::Owner, None, None).await;
    s.state.lookup =
        Arc::new(LookupService::with_providers(vec![g, slow]).with_timeout(Duration::from_secs(5)));
    let (st, _, body) = call(
        &s.state,
        "GET",
        &format!("/api/v1/lookup/isbn/{ISBN}/report?partial=true"),
        Some(&s.session.access_token),
        None,
    )
    .await;
    assert_eq!(st, 200);
    assert_eq!(body["complete"], false);
    assert_eq!(body["metadata"]["title"], "Dune");
    let ps = body["providers"].as_array().unwrap();
    assert_eq!(ps[0]["id"], "loc");
    assert_eq!(ps[0]["status"], "pending");
    assert_eq!(ps[1]["status"], "found");
}

#[tokio::test]
async fn stats_list_the_visible_sources_in_order() {
    let (loc, _) = fake("loc", Behavior::Found(meta("Dune")));
    let (g, _) = fake("google-books", Behavior::Nothing);
    let (sbn, _) = fake("sbn", Behavior::Fail);
    let (annas, _) = fake("annas-archive", Behavior::Nothing);
    let mut s = seed(Role::Member, None, None).await;
    s.state.lookup = Arc::new(LookupService::with_providers(vec![annas, loc, g, sbn]));
    let (st, _, body) = call(
        &s.state,
        "GET",
        "/api/v1/lookup/stats",
        Some(&s.session.access_token),
        None,
    )
    .await;
    assert_eq!(st, 200);
    assert!(body["since"].as_i64().unwrap() > 0);
    let ids: Vec<&str> = body["providers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["sbn", "google-books", "loc"]);
    let p = &body["providers"][0];
    assert_eq!(p["calls"], 0);
    assert!(p["paused_until"].is_null());
    assert!(p["configured"].is_boolean());
}

#[tokio::test]
async fn guests_cannot_read_stats() {
    let (a, _) = fake("sbn", Behavior::Nothing);
    let mut s = seed(Role::Guest, None, None).await;
    s.state.lookup = Arc::new(LookupService::with_providers(vec![a]));
    let (st, _, _) = call(
        &s.state,
        "GET",
        "/api/v1/lookup/stats",
        Some(&s.session.access_token),
        None,
    )
    .await;
    assert_eq!(st, 403);
}
