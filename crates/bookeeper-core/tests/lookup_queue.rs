//! The queue of books to complete later, with fake sources.
mod common;

use std::sync::{Arc, Mutex};

use bookeeper_core::auth::Role;
use bookeeper_core::lookup::{LookupService, Metadata, Provider, ProviderError};
use bookeeper_core::lookup_queue;
use common::*;
use serde_json::json;

const ISBN: &str = "9780306406157";

#[derive(Clone, Copy)]
enum B {
    Found,
    Fail,
}

struct Fake(Arc<Mutex<B>>);

#[async_trait::async_trait]
impl Provider for Fake {
    fn name(&self) -> &'static str {
        "google-books"
    }
    async fn lookup(&self, _isbn: &str) -> Result<Option<Metadata>, ProviderError> {
        match *self.0.lock().unwrap() {
            B::Found => Ok(Some(Metadata {
                title: Some("Other title".into()),
                subtitle: Some("Sub".into()),
                authors: vec!["Ann Author".into()],
                publisher: Some("Publisher".into()),
                published_year: Some(1999),
                page_count: Some(321),
                language: Some("it".into()),
                description: Some("Desc".into()),
                ..Default::default()
            })),
            B::Fail => Err(ProviderError("down".into())),
        }
    }
}

async fn setup(initial: B) -> (Seeded, Arc<Mutex<B>>) {
    let mode = Arc::new(Mutex::new(initial));
    let mut s = seed(Role::Member, None, None).await;
    s.state.lookup = Arc::new(LookupService::with_providers(vec![Arc::new(Fake(
        mode.clone(),
    ))]));
    (s, mode)
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

async fn create(s: &Seeded, body: serde_json::Value) -> String {
    let (st, _, b) = call(
        &s.state,
        "POST",
        "/api/v1/books",
        Some(&s.session.access_token),
        Some(body),
    )
    .await;
    assert_eq!(st, 201, "{b}");
    b["id"].as_str().unwrap().to_string()
}

async fn rows(s: &Seeded) -> Vec<(String, i64, i64)> {
    s.state
        .db
        .run(|c| {
            let mut st = c.prepare(
                "SELECT book_id, attempts, next_at FROM lookup_retries ORDER BY book_id",
            )?;
            let r = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            r.collect::<rusqlite::Result<Vec<_>>>()
        })
        .await
        .unwrap()
}

/// Queued book after an unsettled report.
async fn queued(initial: B) -> (Seeded, Arc<Mutex<B>>, String) {
    let (s, mode) = setup(initial).await;
    s.state.lookup.lookup_report(ISBN, true, now()).await;
    let id = create(&s, json!({ "title": "Mio", "isbn_13": ISBN })).await;
    (s, mode, id)
}

#[tokio::test]
async fn a_book_created_after_an_unsettled_report_is_queued() {
    let (s, _, id) = queued(B::Fail).await;
    let r = rows(&s).await;
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].0, id);
    assert_eq!(r[0].1, 0);
    assert!((r[0].2 - (now() + 1800)).abs() <= 5);
}

#[tokio::test]
async fn a_book_created_after_a_clean_report_is_not() {
    let (s, _, _) = queued(B::Found).await;
    assert!(rows(&s).await.is_empty());
}

#[tokio::test]
async fn a_due_row_fills_only_empty_fields() {
    let (s, mode, id) = setup_with_book().await;
    *mode.lock().unwrap() = B::Found;
    let n = lookup_queue::tick(&s.state, now() + 3600).await;
    assert_eq!(n, 1);
    let b: (
        String,
        Option<String>,
        String,
        Option<String>,
        Option<i64>,
        Option<i64>,
    ) =
        s.state
            .db
            .run(move |c| {
                c.query_row(
                "SELECT title, description, authors_json, publisher, published_year, page_count \
                 FROM books WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            })
            .await
            .unwrap();
    assert_eq!(b.0, "Mio");
    assert_eq!(b.1.as_deref(), Some("Mia descrizione"));
    assert_eq!(b.2, r#"["Scritto Io"]"#);
    assert_eq!(b.3.as_deref(), Some("Publisher"));
    assert_eq!(b.4, Some(1999));
    assert_eq!(b.5, Some(321));
}

async fn setup_with_book() -> (Seeded, Arc<Mutex<B>>, String) {
    let (s, mode) = setup(B::Fail).await;
    s.state.lookup.lookup_report(ISBN, true, now()).await;
    let id = create(
        &s,
        json!({ "title": "Mio", "isbn_13": ISBN, "description": "Mia descrizione", "authors": ["Scritto Io"] }),
    )
    .await;
    (s, mode, id)
}

#[tokio::test]
async fn a_completed_book_leaves_the_queue_and_is_audited() {
    let (s, mode, id) = queued(B::Fail).await;
    *mode.lock().unwrap() = B::Found;
    lookup_queue::tick(&s.state, now() + 3600).await;
    assert!(rows(&s).await.is_empty());
    let audit = audit_rows(&s.state, &s.library_id).await;
    assert!(audit.contains(&("book.completed".into(), "book".into(), id)));
}

#[tokio::test]
async fn a_still_failing_source_backs_off() {
    let (s, _, _) = queued(B::Fail).await;
    let mut t = now() + 3600;
    for (attempts, delay) in [(1, 1800), (2, 7200), (3, 21600), (4, 86400)] {
        lookup_queue::tick(&s.state, t).await;
        let r = rows(&s).await;
        assert_eq!((r[0].1, r[0].2), (attempts, t + delay));
        t = r[0].2;
    }
}

#[tokio::test]
async fn the_seventh_attempt_gives_up() {
    let (s, _, _) = queued(B::Fail).await;
    let mut t = now() + 3600;
    for i in 1..=6 {
        lookup_queue::tick(&s.state, t).await;
        let r = rows(&s).await;
        assert_eq!(r[0].1, i);
        t = r[0].2;
    }
    lookup_queue::tick(&s.state, t).await;
    assert!(rows(&s).await.is_empty());
}

#[tokio::test]
async fn deleting_the_book_removes_the_row() {
    let (s, _, id) = queued(B::Fail).await;
    let (st, _, _) = call(
        &s.state,
        "DELETE",
        &format!("/api/v1/books/{id}"),
        Some(&s.session.access_token),
        None,
    )
    .await;
    assert_eq!(st, 204);
    assert!(rows(&s).await.is_empty());
}

#[tokio::test]
async fn at_most_five_rows_per_tick() {
    let (s, _) = setup(B::Fail).await;
    for i in 0..8 {
        let id = insert_book(&s.state, &s.library_id, &format!("Libro {i}")).await;
        s.state
            .db
            .run(move |c| lookup_queue::enqueue(c, &id, ISBN, 0))
            .await
            .unwrap();
    }
    lookup_queue::tick(&s.state, 10_000).await;
    let touched = rows(&s).await.iter().filter(|r| r.1 == 1).count();
    assert_eq!(touched, 5);
}
