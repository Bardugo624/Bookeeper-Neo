use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use bookeeper_core::lookup::{Provider, Sbn};

const ISBN: &str = "9788804739494";

/// Real SBN answer for 9788804739494.
const RECORD: &str = r#"{"numFound":1,"start":0,"rows":20,"briefRecords":[{"progressivoId":0,"codiceIdentificativo":"IT\\ICCU\\PAR\\1275530","isbn":"978-88-04-73949-4","autorePrincipale":"Banks, Iain M.","copertina":"http://covers.librarything.com/devkey/fd11eebee79ccfcfe2f17d34a92e1011/small/isbn/9788804739494","titolo":"Il ciclo della cultura : prima trilogia / Iain M. Banks ; a cura di Franco Forte","pubblicazione":"Milano : Mondadori, 2021","livello":"Monografia","tipo":"Testo a stampa","numeri":[],"note":[],"nomi":[],"luogoNormalizzato":[],"localizzazioni":[],"citazioni":[]}],"facetRecords":[]}"#;

const NOT_FOUND: &str = r#"{"numFound":0,"start":0,"rows":20,"briefRecords":[],"facetRecords":[]}"#;

fn serve(body: &'static str) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        if let Ok((mut s, _)) = listener.accept() {
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let _ = tx.send(req.lines().next().unwrap_or("").to_string());
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });
    (base, rx)
}

#[tokio::test]
async fn sbn_reads_title_subtitle_author_publisher_and_year() {
    let (base, rx) = serve(RECORD);
    let p = Sbn::with_base_url(reqwest::Client::new(), &base);
    let m = p.lookup(ISBN).await.unwrap().unwrap();
    assert_eq!(m.title.as_deref(), Some("Il ciclo della cultura"));
    assert_eq!(m.subtitle.as_deref(), Some("prima trilogia"));
    assert_eq!(m.authors, vec!["Iain M. Banks".to_string()]);
    assert_eq!(m.publisher.as_deref(), Some("Mondadori"));
    assert_eq!(m.published_year, Some(2021));
    assert_eq!(m.isbn_13.as_deref(), Some(ISBN));
    assert!(m.cover_candidates.is_empty());
    assert_eq!(m.sources, vec!["sbn".to_string()]);
    let req = rx.recv().unwrap();
    assert!(
        req.starts_with("GET /opacmobilegw/search.json?isbn=9788804739494 "),
        "{req}"
    );
}

#[tokio::test]
async fn sbn_without_a_record_is_empty() {
    let (base, _rx) = serve(NOT_FOUND);
    let p = Sbn::with_base_url(reqwest::Client::new(), &base);
    assert_eq!(p.lookup(ISBN).await.unwrap(), None);
}

#[tokio::test]
async fn sbn_ignores_a_record_with_another_isbn() {
    let (base, _rx) = serve(RECORD);
    let p = Sbn::with_base_url(reqwest::Client::new(), &base);
    assert_eq!(p.lookup("9780306406157").await.unwrap(), None);
}

#[tokio::test]
async fn sbn_garbage_is_an_error() {
    let (base, _rx) = serve("not json");
    let p = Sbn::with_base_url(reqwest::Client::new(), &base);
    assert!(p.lookup(ISBN).await.is_err());
}

#[test]
fn sbn_matches_a_record_listing_isbn10_or_several_isbns() {
    for field in [
        "88-04-73949-X",
        "9788804739494 8804739495",
        "88-04-73949-5; 978-88-04-73949-4",
    ] {
        let body = RECORD.replace("978-88-04-73949-4", field);
        let m = bookeeper_core::lookup::sbn::parse(&body, "9788804739494").unwrap();
        // 8804739495 is the real ISBN-10 of 9788804739494; the X form is a different book.
        assert_eq!(m.is_some(), !field.contains('X'), "{field}");
    }
}

const ERROR_REPLY: &str = r#"{"error":{"code":0,"msg":"org.apache.solr.client.solrj.SolrServerException: Error executing query"}}"#;

#[test]
fn an_error_reply_is_an_error_not_empty() {
    let err = bookeeper_core::lookup::sbn::parse(ERROR_REPLY, ISBN).unwrap_err();
    assert!(err.0.contains("Error executing query"), "{}", err.0);
    let err = bookeeper_core::lookup::sbn::parse(r#"{"error":{}}"#, ISBN).unwrap_err();
    assert!(err.0.contains("sbn"), "{}", err.0);
}

#[test]
fn no_records_is_still_empty() {
    for body in [NOT_FOUND, r#"{"numFound":0}"#] {
        assert_eq!(
            bookeeper_core::lookup::sbn::parse(body, ISBN).unwrap(),
            None
        );
    }
}

#[tokio::test]
async fn an_sbn_error_is_reported_and_not_cached_as_not_found() {
    use bookeeper_core::lookup::{LookupService, SourceStatus};
    use std::sync::Arc;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for _ in 0..2 {
            let Ok((mut s, _)) = listener.accept() else {
                return;
            };
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            let _ = tx.send(());
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{ERROR_REPLY}",
                ERROR_REPLY.len()
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });
    let p: Arc<dyn Provider> = Arc::new(Sbn::with_base_url(reqwest::Client::new(), &base));
    let svc = LookupService::with_providers(vec![p]);
    let report = svc.lookup_report(ISBN, false, 0).await;
    assert_eq!(report.providers.len(), 1);
    assert_eq!(report.providers[0].id, "sbn");
    assert_eq!(report.providers[0].status, SourceStatus::Error);
    let again = svc.lookup_report(ISBN, false, 1).await;
    assert_eq!(again.providers[0].status, SourceStatus::Error);
    assert!(rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
    assert!(rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
}
