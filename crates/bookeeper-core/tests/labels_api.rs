mod common;

use axum::{body::Body, http::Request};
use bookeeper_core::auth::Role;
use bookeeper_core::labels::{
    layout_sheet, render_pdf, FormatId, Label, LabelItem, Lang, Location, SheetOptions,
};
use bookeeper_core::router;
use common::*;
use http_body_util::BodyExt;
use serde_json::json;
use tower::ServiceExt;

fn label(p: i64, title: &str) -> Label {
    Label {
        progressive: p,
        title: title.into(),
        authors: "A. Autore".into(),
        shelf_name: Some("Soggiorno".into()),
        shelf_code: 12,
        row: 3,
        slot: 7,
    }
}

fn pages(pdf: &[u8]) -> usize {
    lopdf::Document::load_mem(pdf).unwrap().get_pages().len()
}

/// The text runs `render_pdf` draws for these labels: `grande`, cell 1, Italian.
fn runs(labels: &[Label]) -> Vec<Vec<String>> {
    let items: Vec<LabelItem> = labels
        .iter()
        .map(|l| LabelItem::Book {
            progressive: l.progressive,
            title: l.title.clone(),
            location: l.shelf_name.as_ref().map(|_| Location {
                label_code: l.shelf_code,
                row: l.row,
            }),
        })
        .collect();
    let o = SheetOptions {
        format: FormatId::Grande,
        first_cell: 1,
        offset_mm: (0.0, 0.0),
        outlines: false,
        lang: Lang::It,
    };
    layout_sheet(&items, &o)
        .unwrap()
        .into_iter()
        .map(|p| p.runs.into_iter().map(|r| r.text).collect())
        .collect()
}

#[test]
fn pdf_starts_with_the_magic_bytes_and_is_deterministic() {
    let ls = vec![label(1, "Dune"), label(2, "Il nome della rosa")];
    let a = render_pdf(&ls).unwrap();
    let b = render_pdf(&ls).unwrap();
    assert!(a.starts_with(b"%PDF-"));
    assert_eq!(a, b);
}

#[test]
fn page_count_follows_the_grid() {
    for (n, expected) in [(1, 1), (44, 1), (45, 2), (100, 3)] {
        let ls: Vec<Label> = (1..=n).map(|i| label(i, "T")).collect();
        let pdf = render_pdf(&ls).unwrap();
        assert_eq!(pages(&pdf), expected, "{n} labels");
    }
}

#[test]
fn long_and_non_latin_titles_do_not_fail() {
    let long = "Lungo ".repeat(50);
    let pdf = render_pdf(&[label(1, &long), label(2, "Война и мир 戦争と平和")]).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    let r = runs(&[label(1, &long), label(2, "Война и мир 戦争と平和")]);
    assert!(r[0][2].ends_with('\u{2026}'), "{:?}", r[0]);
    assert_eq!(r[1][2], "Война и мир 戦争と平和");
}

async fn set_progressive(s: &Seeded, book: &str, n: Option<i64>) {
    let b = book.to_string();
    s.state
        .db
        .run(move |c| {
            c.execute(
                "UPDATE books SET progressive_number = ?1 WHERE id = ?2",
                rusqlite::params![n, b],
            )
        })
        .await
        .unwrap();
}

async fn post_raw(
    s: &Seeded,
    token: Option<&str>,
    body: serde_json::Value,
) -> (u16, axum::http::HeaderMap, Vec<u8>) {
    let mut req = Request::builder()
        .method("POST")
        .uri("/api/v1/labels/pdf")
        .header("content-type", "application/json");
    if let Some(t) = token {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    let resp = router(s.state.clone())
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = resp.status().as_u16();
    let headers = resp.headers().clone();
    let bytes = resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    (status, headers, bytes)
}

async fn pdf_call(s: &Seeded, body: serde_json::Value) -> (u16, axum::http::HeaderMap, Vec<u8>) {
    post_raw(s, Some(&s.session.access_token), body).await
}

#[tokio::test]
async fn route_returns_a_pdf_with_the_skipped_count() {
    let s = seed(Role::Owner, None, None).await;
    let b1 = insert_book(&s.state, &s.library_id, "Dune").await;
    set_progressive(&s, &b1, Some(1)).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Studio", 3, 10).await;
    let (sh, bk) = (shelf, b1.clone());
    s.state
        .db
        .run(move |c| {
            c.execute(
                "INSERT INTO shelf_books (book_id, shelf_id, row_index, slot_index, updated_at)
                 VALUES (?1, ?2, 1, 4, 0)",
                rusqlite::params![bk, sh],
            )
        })
        .await
        .unwrap();
    let (st, h, body) = pdf_call(&s, json!({"book_ids": [b1, "nope"]})).await;
    assert_eq!(st, 200);
    assert_eq!(h["content-type"], "application/pdf");
    assert_eq!(h["x-labels-skipped"], "1");
    let cd = h["content-disposition"].to_str().unwrap();
    assert!(cd.contains("etichette-") && cd.ends_with(".pdf\""), "{cd}");
    assert!(body.starts_with(b"%PDF-"));
    assert_eq!(pages(&body), 1);
    assert_eq!(runs(&[label(1, "Dune")])[0][..2], ["12 \u{b7} 3", "N. 1"]);
}

#[tokio::test]
async fn books_without_progressive_are_skipped() {
    let s = seed(Role::Owner, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "A").await;
    let b = insert_book(&s.state, &s.library_id, "B").await;
    set_progressive(&s, &a, Some(5)).await;
    let (st, h, _) = pdf_call(&s, json!({"book_ids": [b, a]})).await;
    assert_eq!(st, 200);
    assert_eq!(h["x-labels-skipped"], "1");
}

#[tokio::test]
async fn other_library_books_are_skipped() {
    let s = seed(Role::Owner, None, None).await;
    let mine = insert_book(&s.state, &s.library_id, "A").await;
    set_progressive(&s, &mine, Some(1)).await;
    let (other, _) = other_library(&s.state).await;
    let foreign = insert_book(&s.state, &other, "F").await;
    set_progressive(&s, &foreign, Some(1)).await;
    let (st, h, _) = pdf_call(&s, json!({"book_ids": [foreign, mine]})).await;
    assert_eq!(st, 200);
    assert_eq!(h["x-labels-skipped"], "1");
}

#[tokio::test]
async fn duplicates_produce_one_label() {
    let s = seed(Role::Owner, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "A").await;
    set_progressive(&s, &a, Some(9)).await;
    let (st, h, body) = pdf_call(&s, json!({"book_ids": [a, a, a]})).await;
    assert_eq!(st, 200);
    assert_eq!(h["x-labels-skipped"], "0");
    assert_eq!(pages(&body), 1);
    let doc = lopdf::Document::load_mem(&body).unwrap();
    let page = *doc.get_pages().values().next().unwrap();
    let ops = lopdf::content::Content::decode(&doc.get_page_content(page))
        .unwrap()
        .operations;
    // One label, not placed: two text lines (number and title).
    assert_eq!(
        ops.iter()
            .filter(|o| o.operator == "Tj" || o.operator == "TJ")
            .count(),
        2
    );
}

#[tokio::test]
async fn nothing_to_print_is_validation() {
    let s = seed(Role::Owner, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "A").await;
    let (st, _, body) = pdf_call(&s, json!({"book_ids": [a, "x"]})).await;
    assert_eq!(st, 422);
    assert!(String::from_utf8_lossy(&body).contains("validation"));
}

#[tokio::test]
async fn zero_and_2001_ids_are_validation() {
    let s = seed(Role::Owner, None, None).await;
    let many: Vec<String> = (0..2001).map(|i| format!("id{i}")).collect();
    for ids in [json!([]), json!(many)] {
        let (st, _, _) = pdf_call(&s, json!({"book_ids": ids})).await;
        assert_eq!(st, 422);
    }
}

#[tokio::test]
async fn guest_can_print() {
    let s = seed(Role::Owner, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "A").await;
    set_progressive(&s, &a, Some(1)).await;
    let (_, guest) = add_user(&s.state, &s.library_id, Role::Guest, "Ospite").await;
    let (st, _, body) = post_raw(&s, Some(&guest.access_token), json!({"book_ids": [a]})).await;
    assert_eq!(st, 200);
    assert!(body.starts_with(b"%PDF-"));
}

#[tokio::test]
async fn route_needs_a_token() {
    let s = seed(Role::Owner, None, None).await;
    let (st, _, _) = post_raw(&s, None, json!({"book_ids": ["a"]})).await;
    assert_eq!(st, 401);
}
