//! Google Books provider: parser on fixtures, HTTP against a local server.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use bookeeper_core::lookup::google::parse;
use bookeeper_core::lookup::{GoogleBooks, Provider};

const ISBN: &str = "9788845292613";

fn fixture(name: &str) -> String {
    let dir = std::env::var("CARGO_MANIFEST_DIR")
        .expect("CARGO_MANIFEST_DIR is not set: run the test through `cargo test`");
    let p = format!("{dir}/tests/fixtures/google/{name}");
    std::fs::read_to_string(p).unwrap()
}

/// One-shot local server; returns its base URL and a receiver of the request line.
fn serve(status: &str, body: &str) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    std::thread::spawn(move || {
        if let Ok((mut s, _)) = listener.accept() {
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let _ = tx.send(req.lines().next().unwrap_or("").to_string());
            let _ = s.write_all(response.as_bytes());
        }
    });
    (base, rx)
}

#[test]
fn parses_a_full_volume() {
    let m = parse(&fixture("full.json"), ISBN).unwrap().unwrap();
    assert_eq!(m.title.as_deref(), Some("Il nome della rosa"));
    assert_eq!(m.subtitle.as_deref(), Some("Edizione illustrata"));
    assert_eq!(m.authors, vec!["Umberto Eco", "Altro Autore"]);
    assert_eq!(m.publisher.as_deref(), Some("Bompiani"));
    assert_eq!(m.published_year, Some(1980));
    assert_eq!(m.page_count, Some(512));
    assert_eq!(m.language.as_deref(), Some("it"));
    assert_eq!(m.genre.as_deref(), Some("Fiction › Historical › Medieval"));
    assert_eq!(m.isbn_13.as_deref(), Some(ISBN));
    assert_eq!(m.isbn_10.as_deref(), Some("8845292614"));
    assert!(m.description.is_some());
    assert!(!m.cover_candidates.is_empty());
    assert_eq!(m.sources, vec!["google-books"]);
}

#[test]
fn picks_the_item_matching_the_isbn() {
    let m = parse(&fixture("two_items.json"), ISBN).unwrap().unwrap();
    assert_eq!(m.title.as_deref(), Some("Right Book"));
    // No match: the first one.
    let m = parse(&fixture("two_items.json"), "9781111111111")
        .unwrap()
        .unwrap();
    assert_eq!(m.title.as_deref(), Some("Wrong Book"));
}

#[test]
fn zero_items_is_none() {
    assert_eq!(parse(&fixture("empty.json"), ISBN).unwrap(), None);
    assert_eq!(parse(r#"{"totalItems":1}"#, ISBN).unwrap(), None);
}

#[test]
fn year_is_extracted_from_partial_dates() {
    let year = |d: &str| {
        let body = format!(
            r#"{{"totalItems":1,"items":[{{"volumeInfo":{{"title":"T","publishedDate":"{d}"}}}}]}}"#
        );
        parse(&body, ISBN).unwrap().unwrap().published_year
    };
    assert_eq!(year("1980"), Some(1980));
    assert_eq!(year("1980-05"), Some(1980));
    assert_eq!(year("1980-05-12"), Some(1980));
    assert_eq!(year("n.d."), None);
}

#[test]
fn cover_candidates_prefer_large_and_force_https() {
    let m = parse(&fixture("full.json"), ISBN).unwrap().unwrap();
    let c = &m.cover_candidates;
    assert!(c.iter().all(|u| u.starts_with("https://")));
    assert!(c.iter().all(|u| !u.contains("&edge=curl")));
    // large (zoom=3) comes first, its zoom=0 variant before it.
    assert!(c[0].contains("zoom=0"), "{c:?}");
    assert!(c[1].contains("zoom=3"), "{c:?}");
    let first_thumb = c.iter().position(|u| u.contains("zoom=1")).unwrap();
    assert!(first_thumb > 1);
    let mut dedup = c.clone();
    dedup.sort();
    dedup.dedup();
    assert_eq!(dedup.len(), c.len());
}

#[test]
fn category_becomes_a_breadcrumb() {
    let body = r#"{"totalItems":1,"items":[{"volumeInfo":{"categories":["Fiction / Thrillers / Crime","Other"]}}]}"#;
    let m = parse(body, ISBN).unwrap().unwrap();
    assert_eq!(m.genre.as_deref(), Some("Fiction › Thrillers › Crime"));
}

#[test]
fn html_in_description_is_stripped() {
    let m = parse(&fixture("full.json"), ISBN).unwrap().unwrap();
    let d = m.description.unwrap();
    assert!(!d.contains('<') && !d.contains("&amp;") && !d.contains("&quot;"));
    assert!(d.contains("Un giallo medievale & filosofico."));
    assert!(d.contains("\"paragrafo\""));
}

#[test]
fn missing_volume_info_fields_are_absent() {
    let m = parse(&fixture("sparse.json"), ISBN).unwrap().unwrap();
    assert_eq!(m.title.as_deref(), Some("Solo titolo"));
    assert_eq!(m.subtitle, None);
    assert!(m.authors.is_empty());
    assert_eq!(m.publisher, None);
    assert_eq!(m.page_count, None);
    assert_eq!(m.genre, None);
    assert!(m.cover_candidates.is_empty());
    assert_eq!(m.isbn_13, None);
}

#[tokio::test]
async fn not_found_status_is_none() {
    let (base, _rx) = serve("404 Not Found", "{}");
    let p =
        GoogleBooks::with_base_url(reqwest::Client::new(), &base).with_key(Some("test-key".into()));
    assert_eq!(p.lookup(ISBN).await.unwrap(), None);
}

#[tokio::test]
async fn server_error_is_an_error() {
    let (base, _rx) = serve("503 Service Unavailable", "oops");
    let p =
        GoogleBooks::with_base_url(reqwest::Client::new(), &base).with_key(Some("test-key".into()));
    assert!(p.lookup(ISBN).await.is_err());
    let (base, _rx) = serve("429 Too Many Requests", "{}");
    let p =
        GoogleBooks::with_base_url(reqwest::Client::new(), &base).with_key(Some("test-key".into()));
    assert!(p.lookup(ISBN).await.is_err());
}

#[tokio::test]
async fn request_carries_the_isbn() {
    let (base, rx) = serve("200 OK", &fixture("full.json"));
    let p =
        GoogleBooks::with_base_url(reqwest::Client::new(), &base).with_key(Some("test-key".into()));
    assert_eq!(p.name(), "google-books");
    let m = p.lookup(ISBN).await.unwrap().unwrap();
    assert_eq!(m.title.as_deref(), Some("Il nome della rosa"));
    let line = rx.recv().unwrap();
    assert!(line.starts_with("GET /books/v1/volumes?"), "{line}");
    assert!(line.contains(&format!("isbn:{ISBN}")), "{line}");
    assert!(line.contains("key=test-key"), "{line}");
}

#[tokio::test]
async fn google_without_a_key_is_not_called() {
    use bookeeper_core::lookup::{LookupService, SourceStatus};
    use std::sync::Arc;
    let (base, rx) = serve("200 OK", &fixture("full.json"));
    let g = GoogleBooks::with_base_url(reqwest::Client::new(), &base);
    assert!(!g.configured());
    let svc = LookupService::with_providers(vec![Arc::new(g)]);
    let r = svc.lookup_report(ISBN, true, 0).await;
    assert_eq!(r.metadata, None);
    assert_eq!(r.providers[0].id, "google-books");
    assert_eq!(r.providers[0].status, SourceStatus::NotConfigured);
    assert!(rx
        .recv_timeout(std::time::Duration::from_millis(300))
        .is_err());
}

#[tokio::test]
async fn google_429_is_rate_limited() {
    use bookeeper_core::lookup::{LookupService, SourceStatus};
    use std::sync::Arc;
    let (base, _rx) = serve("429 Too Many Requests", "{}");
    let g = GoogleBooks::with_base_url(reqwest::Client::new(), &base).with_key(Some("k".into()));
    let svc = LookupService::with_providers(vec![Arc::new(g)]);
    let r = svc.lookup_report(ISBN, true, 0).await;
    assert_eq!(r.providers[0].status, SourceStatus::RateLimited);
    assert_eq!(svc.cache_len(), 0);
}

#[tokio::test]
async fn google_400_is_an_error_not_empty() {
    use bookeeper_core::lookup::{LookupService, SourceStatus};
    use std::sync::Arc;
    let (base, _rx) = serve("400 Bad Request", "{}");
    let g = GoogleBooks::with_base_url(reqwest::Client::new(), &base).with_key(Some("k".into()));
    let svc = LookupService::with_providers(vec![Arc::new(g)]);
    let r = svc.lookup_report(ISBN, true, 0).await;
    assert_eq!(r.providers[0].status, SourceStatus::Error);
    assert_eq!(svc.cache_len(), 0);
}

#[tokio::test]
async fn the_key_never_appears_in_errors() {
    let g = GoogleBooks::with_base_url(reqwest::Client::new(), "http://127.0.0.1:1")
        .with_key(Some("SECRET-KEY".into()));
    let e = g.lookup(ISBN).await.unwrap_err();
    assert!(!e.to_string().contains("SECRET-KEY"), "{e}");
}

#[test]
fn malformed_body_is_an_error_not_a_panic() {
    assert!(parse("not json", ISBN).is_err());
    assert!(parse("", ISBN).is_err());
    assert!(parse("[1,2]", ISBN).is_err());
    assert!(parse(r#"{"totalItems":"x","items":[1,null,"s"]}"#, ISBN)
        .unwrap()
        .is_none());
}

#[test]
fn year_needs_exactly_four_digits() {
    let year = |d: &str| {
        let body = format!(
            r#"{{"totalItems":1,"items":[{{"volumeInfo":{{"title":"T","publishedDate":"{d}"}}}}]}}"#
        );
        parse(&body, ISBN).unwrap().unwrap().published_year
    };
    assert_eq!(year("20231"), None);
    assert_eq!(year("120050"), None);
    assert_eq!(year("2005-03-01"), Some(2005));
    assert_eq!(year("c2005"), Some(2005));
    assert_eq!(year("marzo 2005"), Some(2005));
}

#[test]
fn an_item_without_fields_is_no_result() {
    assert_eq!(parse(&fixture("no_volume_info.json"), ISBN).unwrap(), None);
    assert_eq!(
        parse(&fixture("empty_volume_info.json"), ISBN).unwrap(),
        None
    );
}

#[test]
fn description_entities_are_decoded() {
    let m = parse(&fixture("entities.json"), ISBN).unwrap().unwrap();
    assert_eq!(
        m.description.as_deref(),
        Some("Perché è così… «bello» © 2005 &sconosciuta;")
    );
}

#[tokio::test]
async fn an_oversized_body_is_a_provider_error() {
    let body = format!(r#"{{"totalItems":0,"pad":"{}"}}"#, "x".repeat(2 << 20));
    let (base, _rx) = serve("200 OK", &body);
    let p =
        GoogleBooks::with_base_url(reqwest::Client::new(), &base).with_key(Some("test-key".into()));
    assert!(p.lookup(ISBN).await.is_err());
}

mod statuses {
    use std::sync::Arc;
    use std::time::Duration;

    use bookeeper_core::lookup::{LookupService, Metadata, Provider, ProviderError, SourceStatus};

    #[derive(Clone, Copy)]
    enum B {
        Found,
        Nothing,
        Fail,
        Limited,
        Hang,
    }

    struct Fake(&'static str, B);

    #[async_trait::async_trait]
    impl Provider for Fake {
        fn name(&self) -> &'static str {
            self.0
        }
        async fn lookup(&self, _isbn: &str) -> Result<Option<Metadata>, ProviderError> {
            match self.1 {
                B::Found => Ok(Some(Metadata {
                    title: Some("T".into()),
                    ..Default::default()
                })),
                B::Nothing => Ok(None),
                B::Fail => Err(ProviderError("boom".into())),
                B::Limited => Err(ProviderError::rate_limited(self.0)),
                B::Hang => std::future::pending().await,
            }
        }
    }

    fn svc(v: Vec<(&'static str, B)>) -> LookupService {
        LookupService::with_providers(
            v.into_iter()
                .map(|(n, b)| Arc::new(Fake(n, b)) as Arc<dyn Provider>)
                .collect(),
        )
        .with_timeout(Duration::from_millis(50))
    }

    #[tokio::test]
    async fn statuses_follow_each_source() {
        let s = svc(vec![
            ("google-books", B::Limited),
            ("sbn", B::Found),
            ("open-library", B::Hang),
            ("loc", B::Fail),
            ("annas-archive", B::Nothing),
        ]);
        let r = s.lookup_report("9780306406157", false, 0).await;
        assert!(r.metadata.is_some());
        let got: Vec<_> = r
            .providers
            .iter()
            .map(|p| (p.id.as_str(), p.status))
            .collect();
        assert_eq!(
            got,
            vec![
                // 9780…: loc is the prefix library; nobody gave a title in the first round,
                // so sbn is asked in the second.
                ("loc", SourceStatus::Error),
                ("google-books", SourceStatus::RateLimited),
                ("open-library", SourceStatus::Timeout),
                ("sbn", SourceStatus::Found),
            ]
        );
        let j = serde_json::to_value(&r.providers[1]).unwrap();
        assert_eq!(j["status"], "rate_limited");
    }

    #[tokio::test]
    async fn a_failed_source_does_not_cache_not_found() {
        let s = svc(vec![("sbn", B::Nothing), ("loc", B::Fail)]);
        assert_eq!(s.lookup("9780306406157", false, 0).await, None);
        assert_eq!(s.cache_len(), 0);
        let s = svc(vec![("sbn", B::Nothing), ("loc", B::Nothing)]);
        s.lookup("9780306406157", false, 0).await;
        assert_eq!(s.cache_len(), 1);
        let r = s.lookup_report("9780306406157", false, 10).await;
        assert!(r.providers.iter().all(|p| p.status == SourceStatus::Empty));
    }
}
