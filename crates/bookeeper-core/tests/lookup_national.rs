use std::io::{Read, Write};
use std::net::TcpListener;

use bookeeper_core::lookup::{bne, bnf, dnb, Bne, Bnf, Dnb, Provider};

const DNB_ISBN: &str = "9783446264199";
const BNF_ISBN: &str = "9782070408504";
const BNE_ISBN: &str = "9788420412146";

fn fixture(path: &str) -> String {
    let p = format!("{}/tests/fixtures/{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"))
}

fn serve(status: &'static str, body: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        if let Ok((mut s, _)) = listener.accept() {
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });
    base
}

const DIAGNOSTIC: &str = r#"<?xml version="1.0"?><searchRetrieveResponse xmlns="http://www.loc.gov/zing/srw/"><version>1.1</version><numberOfRecords>0</numberOfRecords><diagnostics><diagnostic xmlns="http://www.loc.gov/zing/srw/diagnostic/"><uri>info:srw/diagnostic/1/10</uri><message>Query syntax error</message></diagnostic></diagnostics></searchRetrieveResponse>"#;

#[test]
fn dnb_reads_the_marc_record() {
    let m = dnb::parse(&fixture("dnb/9783446264199.xml"), DNB_ISBN)
        .unwrap()
        .unwrap();
    assert_eq!(m.title.as_deref(), Some("Der Gesang der Flusskrebse"));
    assert_eq!(m.subtitle.as_deref(), Some("Roman"));
    assert_eq!(m.authors, vec!["Delia Owens".to_string()]);
    assert_eq!(m.publisher.as_deref(), Some("hanserblau"));
    assert_eq!(m.published_year, Some(2019));
    assert_eq!(m.page_count, Some(459));
    assert_eq!(m.language.as_deref(), Some("de"));
    assert_eq!(m.isbn_13.as_deref(), Some(DNB_ISBN));
    assert_eq!(m.sources, vec!["dnb".to_string()]);
}

#[test]
fn dnb_zero_records_is_empty() {
    assert_eq!(
        dnb::parse(&fixture("dnb/none.xml"), "9791299999991").unwrap(),
        None
    );
}

#[test]
fn bne_reads_the_marc_record() {
    let m = bne::parse(&fixture("bne/9788420412146.xml"), BNE_ISBN)
        .unwrap()
        .unwrap();
    assert_eq!(m.title.as_deref(), Some("Don Quijote de la Mancha"));
    assert_eq!(
        m.subtitle.as_deref(),
        Some("edición conmemorativa IV centenario Cervantes")
    );
    assert_eq!(m.authors, vec!["Miguel de Cervantes Saavedra".to_string()]);
    assert_eq!(m.publisher.as_deref(), Some("Real Academia Española"));
    assert_eq!(m.published_year, Some(2015));
    assert_eq!(m.page_count, Some(1249));
    assert_eq!(m.language.as_deref(), Some("es"));
}

#[test]
fn bne_zero_records_is_empty() {
    assert_eq!(
        bne::parse(&fixture("bne/none.xml"), "9791299999991").unwrap(),
        None
    );
}

#[test]
fn bnf_reads_dublin_core() {
    let m = bnf::parse(&fixture("bnf/9782070408504.xml"), BNF_ISBN)
        .unwrap()
        .unwrap();
    assert_eq!(m.title.as_deref(), Some("Le petit prince"));
    assert_eq!(m.subtitle, None);
    assert_eq!(m.authors, vec!["Antoine de Saint-Exupéry".to_string()]);
    assert_eq!(m.publisher.as_deref(), Some("Gallimard"));
    assert_eq!(m.published_year, Some(1999));
    assert_eq!(m.page_count, Some(97));
    assert_eq!(m.language.as_deref(), Some("fr"));
    assert_eq!(m.series.as_deref(), Some("Collection Folio"));
}

#[test]
fn bnf_zero_records_is_empty() {
    assert_eq!(
        bnf::parse(&fixture("bnf/none.xml"), "9791299999991").unwrap(),
        None
    );
}

#[test]
fn a_diagnostic_is_an_error() {
    assert!(dnb::parse(DIAGNOSTIC, DNB_ISBN).is_err());
    assert!(bne::parse(DIAGNOSTIC, BNE_ISBN).is_err());
    assert!(bnf::parse(DIAGNOSTIC, BNF_ISBN).is_err());
    assert!(dnb::parse("not xml at all", DNB_ISBN).is_err());
}

#[tokio::test]
async fn a_server_error_is_an_error() {
    let http = reqwest::Client::new();
    let base = serve("503 Service Unavailable", String::new());
    assert!(Dnb::with_base_url(http.clone(), &base)
        .lookup(DNB_ISBN)
        .await
        .is_err());
    let base = serve("500 Internal Server Error", String::new());
    assert!(Bnf::with_base_url(http.clone(), &base)
        .lookup(BNF_ISBN)
        .await
        .is_err());
    let base = serve("502 Bad Gateway", String::new());
    assert!(Bne::with_base_url(http, &base)
        .lookup(BNE_ISBN)
        .await
        .is_err());
}

#[tokio::test]
async fn lookup_reads_the_answer_over_http() {
    let base = serve("200 OK", fixture("dnb/9783446264199.xml"));
    let m = Dnb::with_base_url(reqwest::Client::new(), &base)
        .lookup(DNB_ISBN)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(m.publisher.as_deref(), Some("hanserblau"));
}

#[test]
fn regions_match_the_contract() {
    let http = reqwest::Client::new();
    assert_eq!(Dnb::new(http.clone()).regions(), &["9783"]);
    assert_eq!(Bnf::new(http.clone()).regions(), &["9782", "97910"]);
    assert_eq!(Bne::new(http).regions(), &["97884"]);
}

fn marc_with(fields: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><searchRetrieveResponse xmlns="http://www.loc.gov/zing/srw/"><numberOfRecords>1</numberOfRecords><records><record><recordData><record xmlns="http://www.loc.gov/MARC21/slim"><datafield tag="245" ind1="1" ind2="0"><subfield code="a">Titolo</subfield></datafield>{fields}</record></recordData></record></records></searchRetrieveResponse>"#
    )
}

#[test]
fn a_700_with_aut_among_several_codes_counts() {
    let body = marc_with(
        r#"<datafield tag="100" ind1="1" ind2=" "><subfield code="a">Rossi, Mario</subfield></datafield>
<datafield tag="700" ind1="1" ind2=" "><subfield code="a">Bianchi, Anna</subfield><subfield code="4">edt</subfield><subfield code="4">aut</subfield></datafield>
<datafield tag="700" ind1="1" ind2=" "><subfield code="a">Verdi, Luca</subfield><subfield code="4">trl</subfield></datafield>"#,
    );
    let m = dnb::parse(&body, DNB_ISBN).unwrap().unwrap();
    assert_eq!(
        m.authors,
        vec!["Mario Rossi".to_string(), "Anna Bianchi".to_string()]
    );
}

#[test]
fn a_creator_without_dates_loses_its_role() {
    let body = r#"<?xml version="1.0"?><searchRetrieveResponse xmlns="http://www.loc.gov/zing/srw/"><numberOfRecords>1</numberOfRecords><records><record><recordData><dc xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Guide</dc:title><dc:creator>Michelin. Auteur du texte</dc:creator><dc:creator>Dupont, Jean. Éditeur scientifique</dc:creator></dc></recordData></record></records></searchRetrieveResponse>"#;
    let m = bnf::parse(body, BNF_ISBN).unwrap().unwrap();
    assert_eq!(m.authors, vec!["Michelin".to_string()]);
}

#[test]
fn deeply_nested_xml_is_an_error() {
    let deep = format!("{}x{}", "<a>".repeat(200), "</a>".repeat(200));
    let body = format!(
        r#"<?xml version="1.0"?><searchRetrieveResponse xmlns="http://www.loc.gov/zing/srw/">{deep}</searchRetrieveResponse>"#
    );
    let err = dnb::parse(&body, DNB_ISBN).unwrap_err();
    assert!(err.0.contains("nested"), "{}", err.0);
}
