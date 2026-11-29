use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{mpsc, Arc};

use bookeeper_core::lookup::{LibraryOfCongress, Provider};

const ISBN13: &str = "9780141439518";
const ISBN10: &str = "0141439513";

/// Real SRU/MODS answer of the Library of Congress for 9780141439518.
const RECORD: &str = r##"<?xml version="1.0"?>
<zs:searchRetrieveResponse xmlns:zs="http://www.loc.gov/zing/srw/"><zs:version>1.1</zs:version><zs:numberOfRecords>1</zs:numberOfRecords><zs:records><zs:record><zs:recordSchema>mods</zs:recordSchema><zs:recordPacking>xml</zs:recordPacking><zs:recordData><mods xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns="http://www.loc.gov/mods/v3" version="3.8" xsi:schemaLocation="http://www.loc.gov/mods/v3 http://www.loc.gov/standards/mods/v3/mods-3-8.xsd">
  <titleInfo>
    <title>Pride and prejudice</title>
  </titleInfo>
  <name type="personal" usage="primary">
    <namePart>Austen, Jane,</namePart>
    <namePart type="date">1775-1817</namePart>
  </name>
  <name type="personal">
    <namePart>Jones, Vivien,</namePart>
    <namePart type="date">1952-</namePart>
  </name>
  <typeOfResource>text</typeOfResource>
  <genre authority="marcgt">bibliography</genre>
  <genre authority="rdacontent">text</genre>
  <genre authority="lcsh">Domestic fiction.</genre>
  <genre authority="gsafd">Love stories.</genre>
  <genre authority="lcgft" valueURI="https://id.loc.gov/authorities/genreForms/gf2014026339">Fiction.</genre>
  <originInfo>
    <place>
      <placeTerm type="code" authority="marccountry">enk</placeTerm>
    </place>
    <issuance>monographic</issuance>
    <place>
      <placeTerm type="text">London</placeTerm>
    </place>
    <place>
      <placeTerm type="text">New York</placeTerm>
    </place>
    <agent>
      <namePart>Penguin Books</namePart>
    </agent>
    <dateIssued>2003</dateIssued>
  </originInfo>
  <language>
    <languageTerm authority="iso639-2b" type="code">eng</languageTerm>
  </language>
  <physicalDescription>
    <form authority="marcform">print</form>
    <form type="media" authority="rdamedia">unmediated</form>
    <form type="carrier" authority="rdacarrier">volume</form>
    <extent>xlii, 435 p. ; 20 cm.</extent>
  </physicalDescription>
  <note type="statement of responsibility">Jane Austen ; edited wih an introduction and notes by Vivien Jones ; with the original Penguin Classics introduction by Tony Tanner.</note>
  <note type="bibliography">Includes bibliographical references.</note>
  <subject>
    <geographicCode authority="marcgac">e-uk-en</geographicCode>
  </subject>
  <subject authority="lcsh">
    <topic>Social classes</topic>
    <genre>Fiction</genre>
  </subject>
  <subject authority="lcsh">
    <topic>Young women</topic>
    <genre>Fiction</genre>
  </subject>
  <subject authority="lcsh">
    <topic>Prejudices</topic>
    <genre>Fiction</genre>
  </subject>
  <subject authority="lcsh">
    <topic>Courtship</topic>
    <genre>Fiction</genre>
  </subject>
  <subject authority="lcsh">
    <topic>Sisters</topic>
    <genre>Fiction</genre>
  </subject>
  <subject authority="lcsh">
    <geographic>England</geographic>
    <genre>Fiction</genre>
  </subject>
  <classification authority="lcc">PR4034 .P7 2003b</classification>
  <classification authority="ddc" edition="22">823/.7</classification>
  <location>
    <url displayLabel="Contributor biographical information">http://www.loc.gov/catdir/enhancements/fy0716/2003265779-b.html</url>
  </location>
  <location>
    <url displayLabel="Publisher description">http://www.loc.gov/catdir/enhancements/fy0716/2003265779-d.html</url>
  </location>
  <location>
    <url displayLabel="Sample text" usage="primary display">http://www.loc.gov/catdir/enhancements/fy1204/2003265779-s.html</url>
  </location>
  <relatedItem type="series">
    <titleInfo>
      <title>Penguin classics</title>
    </titleInfo>
  </relatedItem>
  <identifier type="isbn">0141439513</identifier>
  <identifier type="isbn">9780141439518</identifier>
  <identifier type="lccn">2003265779</identifier>
  <relatedItem>
    <location>
      <url displayLabel="Contributor biographical information">http://www.loc.gov/catdir/enhancements/fy0716/2003265779-b.html</url>
    </location>
  </relatedItem>
  <relatedItem>
    <location>
      <url displayLabel="Publisher description">http://www.loc.gov/catdir/enhancements/fy0716/2003265779-d.html</url>
    </location>
  </relatedItem>
  <recordInfo>
    <descriptionStandard>aacr</descriptionStandard>
    <recordContentSource authority="marcorg">DLC</recordContentSource>
    <recordCreationDate encoding="marc">030306</recordCreationDate>
    <recordChangeDate encoding="iso8601">20250606200233.4</recordChangeDate>
    <recordIdentifier>13113436</recordIdentifier>
    <recordOrigin>Converted from MARCXML to MODS version 3.8 using MARC21slim2MODS3-8_XSLT1-0.xsl
				(Revision 1.172 20230208)</recordOrigin>
  </recordInfo>
</mods></zs:recordData><zs:recordPosition>1</zs:recordPosition></zs:record></zs:records><zs:echoedSearchRetrieveRequest><zs:version>1.1</zs:version><zs:query>bath.isbn=9780141439518</zs:query><zs:maximumRecords>1</zs:maximumRecords><zs:recordPacking>xml</zs:recordPacking><zs:recordSchema>mods</zs:recordSchema></zs:echoedSearchRetrieveRequest></zs:searchRetrieveResponse>
"##;

const EMPTY: &str = r#"<?xml version="1.0"?><zs:searchRetrieveResponse xmlns:zs="http://www.loc.gov/zing/srw/"><zs:version>1.1</zs:version><zs:numberOfRecords>0</zs:numberOfRecords></zs:searchRetrieveResponse>"#;

/// Local server: for each request, `answer(request line)` gives the body. Request lines are
/// reported in order.
fn serve(answer: fn(&str) -> &'static str, max: usize) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    let answer = Arc::new(answer);
    std::thread::spawn(move || {
        for _ in 0..max {
            let Ok((mut s, _)) = listener.accept() else {
                return;
            };
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let line = req.lines().next().unwrap_or("").to_string();
            let body = answer(&line);
            let _ = tx.send(line);
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });
    (base, rx)
}

fn only_isbn10(line: &str) -> &'static str {
    if line.contains(ISBN10) {
        RECORD
    } else {
        EMPTY
    }
}

fn always_record(_: &str) -> &'static str {
    RECORD
}

#[tokio::test]
async fn loc_tries_isbn10_when_isbn13_is_unknown() {
    let (base, rx) = serve(only_isbn10, 2);
    let p = LibraryOfCongress::with_base_url(reqwest::Client::new(), &base);
    let m = p.lookup(ISBN13).await.unwrap().unwrap();
    assert_eq!(m.title.as_deref(), Some("Pride and prejudice"));
    let first = rx.recv().unwrap();
    let second = rx.recv().unwrap();
    assert!(
        first.contains(&format!("bath.isbn%3D{ISBN13}"))
            || first.contains(&format!("bath.isbn={ISBN13}")),
        "{first}"
    );
    assert!(second.contains(ISBN10), "{second}");
    assert!(second.contains("recordSchema=mods"), "{second}");
}

#[tokio::test]
async fn loc_stops_at_isbn13_when_it_is_known() {
    let (base, rx) = serve(always_record, 2);
    let p = LibraryOfCongress::with_base_url(reqwest::Client::new(), &base);
    assert!(p.lookup(ISBN13).await.unwrap().is_some());
    rx.recv().unwrap();
    assert!(rx
        .recv_timeout(std::time::Duration::from_millis(200))
        .is_err());
}

#[tokio::test]
async fn loc_without_a_record_is_empty() {
    let (base, _rx) = serve(|_| EMPTY, 2);
    let p = LibraryOfCongress::with_base_url(reqwest::Client::new(), &base);
    assert_eq!(p.lookup(ISBN13).await.unwrap(), None);
}

#[tokio::test]
async fn loc_reads_the_mods_fields() {
    let (base, _rx) = serve(always_record, 1);
    let p = LibraryOfCongress::with_base_url(reqwest::Client::new(), &base);
    let m = p.lookup(ISBN13).await.unwrap().unwrap();
    assert_eq!(m.title.as_deref(), Some("Pride and prejudice"));
    assert_eq!(m.subtitle, None);
    assert_eq!(
        m.authors,
        vec!["Jane Austen".to_string(), "Vivien Jones".to_string()]
    );
    assert_eq!(m.publisher.as_deref(), Some("Penguin Books"));
    assert_eq!(m.published_year, Some(2003));
    assert_eq!(m.page_count, Some(435));
    assert_eq!(m.language.as_deref(), Some("en"));
    assert_eq!(m.isbn_13.as_deref(), Some(ISBN13));
    assert_eq!(m.isbn_10.as_deref(), Some(ISBN10));
    assert!(m.cover_candidates.is_empty());
    assert_eq!(m.sources, vec!["loc".to_string()]);
}

#[tokio::test]
async fn loc_garbage_is_an_error() {
    let (base, _rx) = serve(|_| "<mods><title>", 2);
    let p = LibraryOfCongress::with_base_url(reqwest::Client::new(), &base);
    assert!(p.lookup(ISBN13).await.is_err());
}

#[test]
fn loc_author_with_dates_in_the_same_name_part() {
    let body = RECORD.replace(
        "<namePart>Austen, Jane,</namePart>\n    <namePart type=\"date\">1775-1817</namePart>",
        "<namePart>Austen, Jane, 1775-1817.</namePart>",
    );
    let m = bookeeper_core::lookup::loc::parse(&body, ISBN13)
        .unwrap()
        .unwrap();
    assert_eq!(m.authors[0], "Jane Austen");
}

#[test]
fn loc_author_keeps_the_dot_of_a_final_initial() {
    for (raw, want) in [
        ("Banks, Iain M.", "Iain M. Banks"),
        ("Banks, Iain M.,", "Iain M. Banks"),
        ("Tolkien, J. R. R.,", "J. R. R. Tolkien"),
        ("Tolkien, J.R.R.", "J.R.R. Tolkien"),
        ("Lewis, C.S.", "C.S. Lewis"),
    ] {
        let body = RECORD.replace(
            "<namePart>Austen, Jane,</namePart>\n    <namePart type=\"date\">1775-1817</namePart>",
            &format!("<namePart>{raw}</namePart>"),
        );
        let m = bookeeper_core::lookup::loc::parse(&body, ISBN13)
            .unwrap()
            .unwrap();
        assert_eq!(m.authors[0], want);
    }
}

const DIAGNOSTIC: &str = r#"<?xml version="1.0"?><zs:searchRetrieveResponse xmlns:zs="http://www.loc.gov/zing/srw/"><zs:version>1.1</zs:version><zs:numberOfRecords>0</zs:numberOfRecords><zs:diagnostics xmlns:diag="http://www.loc.gov/zing/srw/diagnostic/"><diag:diagnostic><diag:uri>info:srw/diagnostic/1/1</diag:uri><diag:message>General system error</diag:message></diag:diagnostic></zs:diagnostics></zs:searchRetrieveResponse>"#;

#[test]
fn sru_diagnostics_are_an_error() {
    let err = bookeeper_core::lookup::loc::parse(DIAGNOSTIC, ISBN13).unwrap_err();
    assert!(err.0.contains("General system error"), "{}", err.0);
}

#[test]
fn zero_records_is_still_empty() {
    assert_eq!(
        bookeeper_core::lookup::loc::parse(EMPTY, ISBN13).unwrap(),
        None
    );
}

#[test]
fn names_drop_the_trailing_full_stop() {
    for (raw, want) in [
        ("Austen, Jane.", "Jane Austen"),
        ("Smith, John.", "John Smith"),
        ("Banks, Iain M.", "Iain M. Banks"),
    ] {
        let body = RECORD.replace(
            "<namePart>Austen, Jane,</namePart>\n    <namePart type=\"date\">1775-1817</namePart>",
            &format!("<namePart>{raw}</namePart>"),
        );
        let m = bookeeper_core::lookup::loc::parse(&body, ISBN13)
            .unwrap()
            .unwrap();
        assert_eq!(m.authors[0], want);
    }
}

#[test]
fn deeply_nested_xml_is_an_error() {
    let deep = format!("{}x{}", "<a>".repeat(200), "</a>".repeat(200));
    let body = format!(
        r#"<?xml version="1.0"?><zs:searchRetrieveResponse xmlns:zs="http://www.loc.gov/zing/srw/">{deep}</zs:searchRetrieveResponse>"#
    );
    let err = bookeeper_core::lookup::loc::parse(&body, ISBN13).unwrap_err();
    assert!(err.0.contains("nested"), "{}", err.0);
}
