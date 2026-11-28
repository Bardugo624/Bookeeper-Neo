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
