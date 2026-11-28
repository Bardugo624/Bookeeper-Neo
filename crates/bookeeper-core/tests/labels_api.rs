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
    // The book sits on shelf 1, row index 1 (shelf row 2), slot index 4 (slot 5).
    let placed = Label {
        shelf_code: 1,
        shelf_name: Some("Studio".into()),
        row: 2,
        slot: 5,
        ..label(1, "Dune")
    };
    assert_eq!(runs(&[placed])[0][..2], ["1 \u{b7} 2", "N. 1"]);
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

// ---- queue, sheet, printed, resolve ----

use bookeeper_core::labels::render_sheet;

async fn place(s: &Seeded, book: &str, shelf: &str, row: i64, slot: i64) {
    let (b, sh) = (book.to_string(), shelf.to_string());
    s.state
        .db
        .run(move |c| {
            c.execute("DELETE FROM shelf_books WHERE book_id = ?1", [&b])?;
            c.execute(
                "INSERT INTO shelf_books (book_id, shelf_id, row_index, slot_index, updated_at)
                 VALUES (?1, ?2, ?3, ?4, 1)",
                rusqlite::params![b, sh, row, slot],
            )
        })
        .await
        .unwrap();
}

async fn progressive_of(s: &Seeded, book: &str) -> Option<i64> {
    let b = book.to_string();
    s.state
        .db
        .run(move |c| {
            c.query_row(
                "SELECT progressive_number FROM books WHERE id = ?1",
                [b],
                |r| r.get(0),
            )
        })
        .await
        .unwrap()
}

fn tok(s: &Seeded) -> &str {
    &s.session.access_token
}

async fn get(s: &Seeded, path: &str) -> (u16, serde_json::Value) {
    let (st, _, b) = call(&s.state, "GET", path, Some(tok(s)), None).await;
    (st, b)
}

async fn sheet(s: &Seeded, body: serde_json::Value) -> (u16, axum::http::HeaderMap, Vec<u8>) {
    let resp = router(s.state.clone())
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/labels/sheet")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {}", tok(s)))
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let st = resp.status().as_u16();
    let h = resp.headers().clone();
    let b = resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    (st, h, b)
}

fn req(mode: &str, items: serde_json::Value) -> serde_json::Value {
    json!({"mode": mode, "format": "dorso", "first_cell": 1,
           "offset_mm": {"x": 0, "y": 0}, "outlines": false, "lang": "it", "items": items})
}

fn opts(first_cell: u32) -> SheetOptions {
    SheetOptions {
        format: FormatId::Dorso,
        first_cell,
        offset_mm: (0.0, 0.0),
        outlines: false,
        lang: Lang::It,
    }
}

fn book_item(p: i64, title: &str) -> LabelItem {
    LabelItem::Book {
        progressive: p,
        title: title.into(),
        location: None,
    }
}

#[tokio::test]
async fn queue_lists_new_books_moved_books_and_rows() {
    let s = seed(Role::Owner, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Studio", 2, 10).await;
    let a = insert_book(&s.state, &s.library_id, "Alfa").await;
    let b = insert_book(&s.state, &s.library_id, "Beta").await;
    place(&s, &a, &shelf, 0, 0).await;
    let (st, _, _) = call(
        &s.state,
        "POST",
        "/api/v1/labels/printed",
        Some(tok(&s)),
        Some(json!({"books": [b]})),
    )
    .await;
    assert_eq!(st, 204);
    place(&s, &b, &shelf, 1, 2).await;
    let (st, q) = get(&s, "/api/v1/labels/queue").await;
    assert_eq!(st, 200);
    let books = q["books"].as_array().unwrap();
    assert_eq!(books.len(), 2);
    assert_eq!(books[0]["book_id"], a);
    assert_eq!(books[0]["reason"], "new");
    assert_eq!(books[0]["location"]["row"], 1);
    assert_eq!(books[0]["location"]["slot"], 1);
    assert_eq!(books[1]["reason"], "moved");
    assert!(books[1]["printed"]["printed_at"].is_i64());
    assert!(books[1]["printed"]["label_code"].is_null());
    assert_eq!(q["rows"].as_array().unwrap().len(), 2);
    assert_eq!(q["rows"][0]["shelf_name"], "Studio");
    assert!(q["last_printed_at"].is_i64());
}

#[tokio::test]
async fn count_matches_the_queue() {
    let s = seed(Role::Owner, None, None).await;
    insert_shelf(&s.state, &s.library_id, "Studio", 3, 10).await;
    insert_book(&s.state, &s.library_id, "Alfa").await;
    insert_book(&s.state, &s.library_id, "Beta").await;
    let (_, q) = get(&s, "/api/v1/labels/queue").await;
    let (st, c) = get(&s, "/api/v1/labels/count").await;
    assert_eq!(st, 200);
    assert_eq!(c["books"], q["books"].as_array().unwrap().len());
    assert_eq!(c["rows"], q["rows"].as_array().unwrap().len());
    assert_eq!(c["total"], 5);
}

#[tokio::test]
async fn guests_cannot_see_the_queue() {
    let s = seed(Role::Owner, None, None).await;
    let (_, guest) = add_user(&s.state, &s.library_id, Role::Guest, "Ospite").await;
    for (m, p, b) in [
        ("GET", "/api/v1/labels/queue", None),
        ("GET", "/api/v1/labels/count", None),
        (
            "POST",
            "/api/v1/labels/books",
            Some(json!({"book_ids": ["a"]})),
        ),
        ("POST", "/api/v1/labels/sheet", Some(req("test", json!([])))),
        ("POST", "/api/v1/labels/printed", Some(json!({"books": []}))),
    ] {
        let (st, _, _) = call(&s.state, m, p, Some(&guest.access_token), b).await;
        assert_eq!(st, 403, "{m} {p}");
    }
}

#[tokio::test]
async fn books_route_keeps_order_and_drops_unknown() {
    let s = seed(Role::Owner, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "Alfa").await;
    let b = insert_book(&s.state, &s.library_id, "Beta").await;
    let (st, _, v) = call(
        &s.state,
        "POST",
        "/api/v1/labels/books",
        Some(tok(&s)),
        Some(json!({"book_ids": [b, "nope", a]})),
    )
    .await;
    assert_eq!(st, 200);
    assert_eq!(v["books"][0]["book_id"], b);
    assert_eq!(v["books"][1]["book_id"], a);
    assert_eq!(v["books"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn sheet_preview_does_not_number_books() {
    let s = seed(Role::Owner, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "Alfa").await;
    let (st, h, body) = sheet(&s, req("preview", json!([{"book": a}]))).await;
    assert_eq!(st, 200);
    assert_eq!(h["content-type"], "application/pdf");
    assert_eq!(h["x-labels-count"], "1");
    assert_eq!(h["x-labels-numbered"], "0");
    assert_eq!(h["x-labels-skipped"], "0");
    assert_eq!(progressive_of(&s, &a).await, None);
    let want = render_sheet(&[book_item(1, "Alfa")], &opts(1)).unwrap();
    assert_eq!(body, want);
}

#[tokio::test]
async fn sheet_print_numbers_books_and_reports_it() {
    let s = seed(Role::Owner, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "Alfa").await;
    let b = insert_book(&s.state, &s.library_id, "Beta").await;
    let c = insert_book(&s.state, &s.library_id, "Gamma").await;
    set_progressive(&s, &c, Some(7)).await;
    let (st, h, body) = sheet(
        &s,
        req("print", json!([{"book": b}, {"book": c}, {"book": a}])),
    )
    .await;
    assert_eq!(st, 200);
    assert_eq!(h["x-labels-count"], "3");
    assert_eq!(h["x-labels-numbered"], "2");
    assert_eq!(progressive_of(&s, &b).await, Some(8));
    assert_eq!(progressive_of(&s, &a).await, Some(9));
    let want = render_sheet(
        &[
            book_item(8, "Beta"),
            book_item(7, "Gamma"),
            book_item(9, "Alfa"),
        ],
        &opts(1),
    )
    .unwrap();
    assert_eq!(body, want);
}

#[tokio::test]
async fn sheet_keeps_the_item_order() {
    let s = seed(Role::Owner, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Studio", 3, 10).await;
    let a = insert_book(&s.state, &s.library_id, "Alfa").await;
    set_progressive(&s, &a, Some(1)).await;
    let items = json!([{"row": {"label_code": 1, "row": 2}}, {"book": a}]);
    let (st, _, body) = sheet(&s, req("preview", items)).await;
    assert_eq!(st, 200);
    let want = render_sheet(
        &[
            LabelItem::Row {
                label_code: 1,
                row: 2,
                shelf_name: "Studio".into(),
            },
            book_item(1, "Alfa"),
        ],
        &opts(1),
    )
    .unwrap();
    assert_eq!(body, want);
    let _ = shelf;
}

#[tokio::test]
async fn sheet_rejects_a_bad_first_cell_or_offset() {
    let s = seed(Role::Owner, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "Alfa").await;
    let mut cases = Vec::new();
    for fc in [0, 66] {
        let mut b = req("preview", json!([{"book": a}]));
        b["first_cell"] = json!(fc);
        cases.push(b);
    }
    let mut b = req("preview", json!([{"book": a}]));
    b["offset_mm"] = json!({"x": 5.5, "y": 0});
    cases.push(b);
    let mut b = req("print", json!([{"book": a}]));
    b["offset_mm"] = json!({"x": 0, "y": -5.1});
    cases.push(b);
    cases.push(req("preview", json!([])));
    for b in cases {
        let (st, _, _) = sheet(&s, b).await;
        assert_eq!(st, 422);
    }
    let mut ok = req("preview", json!([{"book": a}]));
    ok["first_cell"] = json!(65);
    assert_eq!(sheet(&s, ok).await.0, 200);
    assert_eq!(progressive_of(&s, &a).await, None);
}

#[tokio::test]
async fn sheet_skips_unknown_items() {
    let s = seed(Role::Owner, None, None).await;
    insert_shelf(&s.state, &s.library_id, "Studio", 2, 10).await;
    let a = insert_book(&s.state, &s.library_id, "Alfa").await;
    let items = json!([{"book": "nope"}, {"row": {"label_code": 9, "row": 1}},
                       {"row": {"label_code": 1, "row": 3}}, {"book": a}]);
    let (st, h, _) = sheet(&s, req("preview", items)).await;
    assert_eq!(st, 200);
    assert_eq!(h["x-labels-count"], "1");
    assert_eq!(h["x-labels-skipped"], "3");
    let (st, _, _) = sheet(&s, req("preview", json!([{"book": "nope"}]))).await;
    assert_eq!(st, 422);
}

#[tokio::test]
async fn test_page_ignores_items() {
    let s = seed(Role::Owner, None, None).await;
    let (st, h, body) = sheet(&s, req("test", json!([{"book": "nope"}]))).await;
    assert_eq!(st, 200);
    assert!(body.starts_with(b"%PDF-"));
    assert_eq!(h["x-labels-count"], "0");
    let (st2, _, body2) = sheet(&s, req("test", json!([]))).await;
    assert_eq!(st2, 200);
    assert_eq!(body, body2);
}

#[tokio::test]
async fn printed_takes_books_and_rows_off_the_queue() {
    let s = seed(Role::Owner, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Studio", 2, 10).await;
    let a = insert_book(&s.state, &s.library_id, "Alfa").await;
    place(&s, &a, &shelf, 0, 0).await;
    let (st, _, _) = call(
        &s.state,
        "POST",
        "/api/v1/labels/printed",
        Some(tok(&s)),
        Some(json!({"books": [a, "nope"],
                    "rows": [{"label_code": 1, "row": 1}, {"label_code": 1, "row": 3}, {"label_code": 9, "row": 1}]})),
    )
    .await;
    assert_eq!(st, 204);
    let (_, q) = get(&s, "/api/v1/labels/queue").await;
    assert!(q["books"].as_array().unwrap().is_empty());
    assert_eq!(q["rows"].as_array().unwrap().len(), 1);
    assert_eq!(q["rows"][0]["row"], 2);
    // A reprint overwrites without error.
    let (st, _, _) = call(
        &s.state,
        "POST",
        "/api/v1/labels/printed",
        Some(tok(&s)),
        Some(json!({"books": [a], "rows": [{"label_code": 1, "row": 1}]})),
    )
    .await;
    assert_eq!(st, 204);
}

#[tokio::test]
async fn resolve_book_and_row_codes() {
    let s = seed(Role::Owner, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Studio", 2, 10).await;
    let a = insert_book(&s.state, &s.library_id, "Alfa").await;
    set_progressive(&s, &a, Some(412)).await;
    place(&s, &a, &shelf, 1, 0).await;
    let (st, v) = get(&s, "/api/v1/labels/resolve?code=BK:412").await;
    assert_eq!(st, 200);
    assert_eq!(v, json!({"kind": "book", "book_id": a, "title": "Alfa"}));
    let (st, v) = get(&s, "/api/v1/labels/resolve?code=SH:1.2").await;
    assert_eq!(st, 200);
    assert_eq!(v["kind"], "row");
    assert_eq!(v["shelf_id"], shelf);
    assert_eq!(v["shelf_name"], "Studio");
    assert!(v["room_name"].is_null());
    assert_eq!(
        (v["label_code"].as_i64(), v["row"].as_i64()),
        (Some(1), Some(2))
    );
    assert_eq!(v["book_count"], 1);
    // Open to guests.
    let (_, guest) = add_user(&s.state, &s.library_id, Role::Guest, "Ospite").await;
    let (st, _, _) = call(
        &s.state,
        "GET",
        "/api/v1/labels/resolve?code=BK:412",
        Some(&guest.access_token),
        None,
    )
    .await;
    assert_eq!(st, 200);
}

#[tokio::test]
async fn resolve_unknown_is_404() {
    let s = seed(Role::Owner, None, None).await;
    insert_shelf(&s.state, &s.library_id, "Studio", 2, 10).await;
    for code in ["BK:999", "SH:9.1", "SH:1.3"] {
        let (st, _) = get(&s, &format!("/api/v1/labels/resolve?code={code}")).await;
        assert_eq!(st, 404, "{code}");
    }
}

#[tokio::test]
async fn resolve_text_is_422() {
    let s = seed(Role::Owner, None, None).await;
    for code in ["hello", "BK:0", "SH:1.13", "9788804668237", ""] {
        let (st, _) = get(&s, &format!("/api/v1/labels/resolve?code={code}")).await;
        assert_eq!(st, 422, "{code}");
    }
    let (st, _) = get(&s, "/api/v1/labels/resolve").await;
    assert_eq!(st, 422);
}

#[tokio::test]
async fn old_pdf_route_still_works() {
    let s = seed(Role::Owner, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "Alfa").await;
    set_progressive(&s, &a, Some(3)).await;
    let (st, h, body) = pdf_call(&s, json!({"book_ids": [a, "nope"]})).await;
    assert_eq!(st, 200);
    assert_eq!(h["x-labels-skipped"], "1");
    assert!(body.starts_with(b"%PDF-"));
}

#[tokio::test]
async fn resolve_code_is_a_query_parameter() {
    let s = seed(Role::Owner, None, None).await;
    let (st, doc) = get(&s, "/api/v1/openapi.json").await;
    assert_eq!(st, 200);
    let params = doc["paths"]["/api/v1/labels/resolve"]["get"]["parameters"]
        .as_array()
        .expect("parameters");
    let code = params
        .iter()
        .find(|p| p["name"] == "code")
        .expect("code parameter");
    assert_eq!(code["in"], "query");
    assert_eq!(code["required"], true);
}
