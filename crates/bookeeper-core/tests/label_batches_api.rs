mod common;

use axum::{body::Body, http::Request};
use bookeeper_core::auth::Role;
use bookeeper_core::router;
use common::*;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

const B: &str = "/api/v1/labels/batches";

fn tok(s: &Seeded) -> &str {
    &s.session.access_token
}

async fn api(s: &Seeded, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
    let (st, _, b) = call(&s.state, method, path, Some(tok(s)), body).await;
    (st, b)
}

async fn pdf(s: &Seeded, path: &str) -> (u16, Vec<u8>) {
    let resp = router(s.state.clone())
        .oneshot(
            Request::builder()
                .uri(path)
                .header("authorization", format!("Bearer {}", tok(s)))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let st = resp.status().as_u16();
    (
        st,
        resp.into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
}

async fn sql(s: &Seeded, q: &'static str, args: Vec<String>) {
    s.state
        .db
        .run(move |c| c.execute(q, rusqlite::params_from_iter(args)))
        .await
        .unwrap();
}

async fn place(s: &Seeded, book: &str, shelf: &str, row: i64, slot: i64) {
    sql(
        s,
        "DELETE FROM shelf_books WHERE book_id = ?1",
        vec![book.into()],
    )
    .await;
    sql(
        s,
        "INSERT INTO shelf_books (book_id, shelf_id, row_index, slot_index, updated_at) \
         VALUES (?1, ?2, ?3, ?4, 1)",
        vec![book.into(), shelf.into(), row.to_string(), slot.to_string()],
    )
    .await;
}

fn new_batch(items: Value) -> Value {
    json!({"format": "dorso", "first_cell": 1, "outlines": false, "lang": "it", "items": items})
}

async fn queue_books(s: &Seeded) -> usize {
    api(s, "GET", "/api/v1/labels/queue", None).await.1["books"]
        .as_array()
        .unwrap()
        .len()
}

async fn next_cell(s: &Seeded, format: &str) -> i64 {
    let (_, b) = api(s, "GET", "/api/v1/labels/sheets", None).await;
    b["sheets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["format"] == format)
        .unwrap()["next_cell"]
        .as_i64()
        .unwrap()
}

#[tokio::test]
async fn sheets_start_at_one_and_remember_who_changed_them() {
    let s = seed(Role::Member, None, None).await;
    let (st, b) = api(&s, "GET", "/api/v1/labels/sheets", None).await;
    assert_eq!(st, 200);
    let sheets = b["sheets"].as_array().unwrap();
    let names: Vec<&str> = sheets
        .iter()
        .map(|x| x["format"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["dorso", "striscia", "grande"]);
    for x in sheets {
        assert_eq!(x["next_cell"], 1);
        assert!(x["updated_at"].is_null() && x["updated_by"].is_null());
    }
    let (st, b) = api(
        &s,
        "PUT",
        "/api/v1/labels/sheets/striscia",
        Some(json!({"next_cell": 7, "only_if_unset": false})),
    )
    .await;
    assert_eq!(st, 200);
    assert_eq!(b["format"], "striscia");
    assert_eq!(b["next_cell"], 7);
    assert_eq!(b["updated_by"], "Ada");
    assert!(b["updated_at"].as_i64().unwrap() > 0);
    assert_eq!(next_cell(&s, "striscia").await, 7);
    assert_eq!(next_cell(&s, "dorso").await, 1);
}

#[tokio::test]
async fn only_if_unset_keeps_the_first_value() {
    let s = seed(Role::Member, None, None).await;
    let put = |n: u32, only: bool| json!({"next_cell": n, "only_if_unset": only});
    let (_, b) = api(&s, "PUT", "/api/v1/labels/sheets/dorso", Some(put(5, true))).await;
    assert_eq!(b["next_cell"], 5);
    let (st, b) = api(&s, "PUT", "/api/v1/labels/sheets/dorso", Some(put(9, true))).await;
    assert_eq!(st, 200);
    assert_eq!(b["next_cell"], 5);
    let (_, b) = api(
        &s,
        "PUT",
        "/api/v1/labels/sheets/dorso",
        Some(put(9, false)),
    )
    .await;
    assert_eq!(b["next_cell"], 9);
    // `only_if_unset` may be left out.
    let (st, b) = api(
        &s,
        "PUT",
        "/api/v1/labels/sheets/dorso",
        Some(json!({"next_cell": 2})),
    )
    .await;
    assert_eq!((st, &b["next_cell"]), (200, &json!(2)));
}

#[tokio::test]
async fn a_cell_outside_the_format_is_422_and_a_format_unknown_404() {
    let s = seed(Role::Member, None, None).await;
    for n in [0, 100_000] {
        let (st, b) = api(
            &s,
            "PUT",
            "/api/v1/labels/sheets/grande",
            Some(json!({"next_cell": n})),
        )
        .await;
        assert_eq!(
            (st, b["error_code"].as_str()),
            (422, Some("validation")),
            "{n}"
        );
    }
    let (st, _) = api(
        &s,
        "PUT",
        "/api/v1/labels/sheets/enorme",
        Some(json!({"next_cell": 1})),
    )
    .await;
    assert_eq!(st, 404);
    assert_eq!(next_cell(&s, "grande").await, 1);
}

#[tokio::test]
async fn a_batch_is_created_listed_answered_and_undone() {
    let s = seed(Role::Member, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Soggiorno", 2, 10).await;
    let mut ids = Vec::new();
    for (i, t) in ["Uno", "Due", "Tre"].iter().enumerate() {
        let id = insert_book(&s.state, &s.library_id, t).await;
        place(&s, &id, &shelf, 0, i as i64).await;
        ids.push(id);
    }
    assert_eq!(queue_books(&s).await, 3);

    let items = json!([{"book": ids[0]}, {"book": ids[1]}, {"book": ids[2]}, {"book": "nope"}]);
    let (st, b) = api(&s, "POST", B, Some(new_batch(items))).await;
    assert_eq!(st, 201, "{b}");
    assert_eq!(b["skipped"], 1);
    let batch = &b["batch"];
    let id = batch["id"].as_str().unwrap().to_string();
    assert_eq!(batch["status"], "pending");
    assert_eq!(
        (batch["count"].as_i64(), batch["books"].as_i64()),
        (Some(3), Some(3))
    );
    assert_eq!(batch["sheets"], 1);
    assert_eq!(batch["last_cell"], 3);
    assert_eq!(batch["created_by"], "Ada");
    assert_eq!(batch["shelf_name"], "Soggiorno");
    // Creating changes neither the queue nor the sheet.
    assert_eq!(queue_books(&s).await, 3);
    assert_eq!(next_cell(&s, "dorso").await, 1);

    let (_, l) = api(&s, "GET", B, None).await;
    assert_eq!(l["batches"].as_array().unwrap().len(), 1);
    assert_eq!(l["batches"][0]["id"], id.as_str());
    let (st, it) = api(&s, "GET", &format!("{B}/{id}/items"), None).await;
    assert_eq!(st, 200);
    let items = it["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0]["kind"], "book");
    assert_eq!(items[0]["title"], "Uno");
    assert_eq!(
        (items[2]["page"].as_i64(), items[2]["cell"].as_i64()),
        (Some(0), Some(3))
    );
    assert!(items.iter().all(|i| i["outcome"].is_null()));
    assert!(items.iter().all(|i| i["progressive"].as_i64().unwrap() > 0));

    // The second label came out badly.
    let (st, a) = api(
        &s,
        "POST",
        &format!("{B}/{id}/answer"),
        Some(json!({"redo": [1], "not_out": []})),
    )
    .await;
    assert_eq!(st, 200, "{a}");
    assert_eq!(a["status"], "answered");
    assert_eq!(
        (
            a["good"].as_i64(),
            a["redo"].as_i64(),
            a["not_out"].as_i64()
        ),
        (Some(2), Some(1), Some(0))
    );
    assert_eq!(a["answered_by"], "Ada");
    assert_eq!(a["can_undo"], true);
    assert_eq!(queue_books(&s).await, 1);
    assert_eq!(next_cell(&s, "dorso").await, 4);
    let (_, it) = api(&s, "GET", &format!("{B}/{id}/items"), None).await;
    let outcomes: Vec<&str> = it["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["outcome"].as_str().unwrap())
        .collect();
    assert_eq!(outcomes, ["good", "redo", "good"]);

    let (st, u) = api(&s, "POST", &format!("{B}/{id}/undo"), None).await;
    assert_eq!(st, 200, "{u}");
    assert_eq!(u["status"], "pending");
    assert_eq!(u["good"], 0);
    assert_eq!(queue_books(&s).await, 3);
    assert_eq!(next_cell(&s, "dorso").await, 1);

    // Answered again with a page that did not come out, then thrown away is refused.
    let (_, a) = api(
        &s,
        "POST",
        &format!("{B}/{id}/answer"),
        Some(json!({"not_out": [0]})),
    )
    .await;
    assert_eq!(a["not_out"], 3);
    assert_eq!(queue_books(&s).await, 3);
    assert_eq!(next_cell(&s, "dorso").await, 1);
    api(&s, "POST", &format!("{B}/{id}/undo"), None).await;

    let (st, _) = api(&s, "DELETE", &format!("{B}/{id}"), None).await;
    assert_eq!(st, 204);
    let (_, l) = api(&s, "GET", B, None).await;
    assert!(l["batches"].as_array().unwrap().is_empty());
    let (st, _) = api(&s, "GET", &format!("{B}/{id}/items"), None).await;
    assert_eq!(st, 404);
}

#[tokio::test]
async fn the_batch_pdf_is_the_same_every_time() {
    let s = seed(Role::Member, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Soggiorno", 3, 10).await;
    let other = insert_shelf(&s.state, &s.library_id, "Studio", 3, 10).await;
    let a = insert_book(&s.state, &s.library_id, "Dune").await;
    let b = insert_book(&s.state, &s.library_id, "Emma").await;
    place(&s, &a, &shelf, 0, 0).await;
    place(&s, &b, &shelf, 1, 0).await;
    let items = json!([{"book": a}, {"book": b}, {"row": {"label_code": 1, "row": 2}}, {"shelf": {"label_code": 1}}]);
    let (st, c) = api(&s, "POST", B, Some(new_batch(items))).await;
    assert_eq!(st, 201, "{c}");
    let id = c["batch"]["id"].as_str().unwrap();
    let path = format!("{B}/{id}/pdf");

    let (st, first) = pdf(&s, &path).await;
    assert_eq!(st, 200);
    assert!(first.starts_with(b"%PDF-"));
    assert_eq!(pdf(&s, &path).await.1, first);
    let (_, zero) = pdf(&s, &format!("{path}?x=0&y=0")).await;
    assert_eq!(zero, first);

    // Another title, another place: the batch still draws what it photographed.
    sql(
        &s,
        "UPDATE books SET title = 'Altro' WHERE id = ?1",
        vec![a.clone()],
    )
    .await;
    place(&s, &b, &other, 2, 4).await;
    sql(
        &s,
        "UPDATE shelves SET name = 'Nuovo' WHERE id = ?1",
        vec![shelf.clone()],
    )
    .await;
    assert_eq!(pdf(&s, &path).await.1, first);

    let (st, moved) = pdf(&s, &format!("{path}?x=1.5&y=-2")).await;
    assert_eq!(st, 200);
    assert_ne!(moved, first);
    assert_eq!(pdf(&s, &format!("{path}?x=1.5&y=-2")).await.1, moved);
    assert_eq!(pdf(&s, &format!("{path}?x=6")).await.0, 422);
    assert_eq!(pdf(&s, &format!("{B}/nope/pdf")).await.0, 404);
}

#[tokio::test]
async fn conflicts_have_their_codes() {
    let s = seed(Role::Member, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "Uno").await;
    let b = insert_book(&s.state, &s.library_id, "Due").await;
    let (_, first) = api(&s, "POST", B, Some(new_batch(json!([{"book": a}])))).await;
    let first = first["batch"]["id"].as_str().unwrap().to_string();

    // One batch waits: no second, no undo of the first.
    let (st, e) = api(&s, "POST", B, Some(new_batch(json!([{"book": b}])))).await;
    assert_eq!(
        (st, e["error_code"].as_str()),
        (409, Some("labels_pending"))
    );
    let (st, e) = api(&s, "POST", &format!("{B}/{first}/undo"), None).await;
    assert_eq!(
        (st, e["error_code"].as_str()),
        (409, Some("labels_not_last"))
    );

    // A position that is not there.
    let (st, e) = api(
        &s,
        "POST",
        &format!("{B}/{first}/answer"),
        Some(json!({"redo": [5]})),
    )
    .await;
    assert_eq!((st, e["error_code"].as_str()), (422, Some("validation")));
    let (st, _) = api(
        &s,
        "POST",
        &format!("{B}/{first}/answer"),
        Some(json!({"not_out": [3]})),
    )
    .await;
    assert_eq!(st, 422);

    api(&s, "POST", &format!("{B}/{first}/answer"), Some(json!({}))).await;
    let (st, e) = api(&s, "POST", &format!("{B}/{first}/answer"), Some(json!({}))).await;
    assert_eq!(
        (st, e["error_code"].as_str()),
        (409, Some("labels_answered"))
    );
    let (st, e) = api(&s, "DELETE", &format!("{B}/{first}"), None).await;
    assert_eq!(
        (st, e["error_code"].as_str()),
        (409, Some("labels_answered"))
    );

    // A newer batch makes the first one no longer the last.
    let (_, second) = api(&s, "POST", B, Some(new_batch(json!([{"book": b}])))).await;
    let second = second["batch"]["id"].as_str().unwrap().to_string();
    api(&s, "POST", &format!("{B}/{second}/answer"), Some(json!({}))).await;
    let (st, e) = api(&s, "POST", &format!("{B}/{first}/undo"), None).await;
    assert_eq!(
        (st, e["error_code"].as_str()),
        (409, Some("labels_not_last"))
    );
    let (st, _) = api(&s, "POST", &format!("{B}/{second}/undo"), None).await;
    assert_eq!(st, 200);

    // Nothing to print, a bad first cell, too many items.
    api(&s, "DELETE", &format!("{B}/{second}"), None).await;
    let (st, _) = api(&s, "POST", B, Some(new_batch(json!([{"book": "nope"}])))).await;
    assert_eq!(st, 422);
    let mut bad = new_batch(json!([{"book": a}]));
    bad["first_cell"] = json!(0);
    assert_eq!(api(&s, "POST", B, Some(bad)).await.0, 422);
    assert_eq!(api(&s, "POST", B, Some(new_batch(json!([])))).await.0, 422);
    let many: Vec<Value> = (0..2001)
        .map(|i| json!({"book": format!("b{i}")}))
        .collect();
    assert_eq!(
        api(&s, "POST", B, Some(new_batch(json!(many)))).await.0,
        422
    );
}

#[tokio::test]
async fn guests_are_refused() {
    let s = seed(Role::Owner, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Soggiorno", 2, 10).await;
    let (_, g) = add_user(&s.state, &s.library_id, Role::Guest, "Gus").await;
    let t = Some(g.access_token.as_str());
    let id = "x";
    let cases: Vec<(&str, String, Option<Value>)> = vec![
        ("GET", "/api/v1/labels/sheets".into(), None),
        (
            "PUT",
            "/api/v1/labels/sheets/dorso".into(),
            Some(json!({"next_cell": 2})),
        ),
        ("POST", B.into(), Some(new_batch(json!([{"book": "x"}])))),
        ("GET", B.into(), None),
        ("GET", format!("{B}/{id}/items"), None),
        ("GET", format!("{B}/{id}/pdf"), None),
        ("POST", format!("{B}/{id}/answer"), Some(json!({}))),
        ("POST", format!("{B}/{id}/undo"), None),
        ("DELETE", format!("{B}/{id}"), None),
        (
            "POST",
            "/api/v1/labels/entries".into(),
            Some(json!({"books": ["x"]})),
        ),
    ];
    for (m, p, b) in cases {
        let (st, _, e) = call(&s.state, m, &p, t, b).await;
        assert_eq!(
            (st, e["error_code"].as_str()),
            (403, Some("forbidden")),
            "{m} {p}"
        );
    }
    // `resolve` stays open.
    let (st, _, b) = call(&s.state, "GET", "/api/v1/labels/resolve?code=SH:1", t, None).await;
    assert_eq!(st, 200);
    assert_eq!(b["kind"], "shelf");
    assert_eq!(b["shelf_id"], shelf.as_str());
    let (st, _, _) = call(&s.state, "GET", "/api/v1/labels/sheets", None, None).await;
    assert_eq!(st, 401);
}

#[tokio::test]
async fn resolve_finds_a_shelf_by_its_code() {
    let s = seed(Role::Member, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Soggiorno", 4, 10).await;
    let a = insert_book(&s.state, &s.library_id, "Uno").await;
    place(&s, &a, &shelf, 1, 0).await;
    let (st, b) = api(&s, "GET", "/api/v1/labels/resolve?code=SH:1", None).await;
    assert_eq!(st, 200);
    assert_eq!(b["kind"], "shelf");
    assert_eq!(b["shelf_name"], "Soggiorno");
    assert_eq!(
        (
            b["label_code"].as_i64(),
            b["rows"].as_i64(),
            b["book_count"].as_i64()
        ),
        (Some(1), Some(4), Some(1))
    );
    assert!(b["room_name"].is_null());
    assert_eq!(
        api(&s, "GET", "/api/v1/labels/resolve?code=SH:9", None)
            .await
            .0,
        404
    );
    let (_, r) = api(&s, "GET", "/api/v1/labels/resolve?code=SH:1.2", None).await;
    assert_eq!(r["kind"], "row");
}

#[tokio::test]
async fn a_batch_can_hold_a_shelf_label() {
    let s = seed(Role::Member, None, None).await;
    insert_shelf(&s.state, &s.library_id, "Soggiorno", 2, 10).await;
    let (st, b) = api(
        &s,
        "POST",
        B,
        Some(new_batch(
            json!([{"shelf": {"label_code": 1}}, {"shelf": {"label_code": 9}}]),
        )),
    )
    .await;
    assert_eq!(st, 201, "{b}");
    assert_eq!(b["skipped"], 1);
    assert_eq!(b["batch"]["shelves"], 1);
    let id = b["batch"]["id"].as_str().unwrap();
    let (_, it) = api(&s, "GET", &format!("{B}/{id}/items"), None).await;
    assert_eq!(it["items"][0]["kind"], "shelf");
    assert_eq!(it["items"][0]["shelf_name"], "Soggiorno");
    let (st, _) = pdf(&s, &format!("{B}/{id}/pdf")).await;
    assert_eq!(st, 200);
}

#[tokio::test]
async fn another_library_gets_404() {
    let s = seed(Role::Member, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "Uno").await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Soggiorno", 2, 10).await;
    let (_, b) = api(&s, "POST", B, Some(new_batch(json!([{"book": a}])))).await;
    let id = b["batch"]["id"].as_str().unwrap().to_string();
    let (_, other) = other_library(&s.state).await;
    let t = Some(other.access_token.as_str());
    let cases: Vec<(&str, String, Option<Value>)> = vec![
        ("GET", format!("{B}/{id}/items"), None),
        ("GET", format!("{B}/{id}/pdf"), None),
        ("POST", format!("{B}/{id}/answer"), Some(json!({}))),
        ("POST", format!("{B}/{id}/undo"), None),
        ("DELETE", format!("{B}/{id}"), None),
        (
            "POST",
            "/api/v1/labels/entries".into(),
            Some(json!({"batch": id})),
        ),
        (
            "POST",
            "/api/v1/labels/entries".into(),
            Some(
                json!({"shelf": {"shelf_id": shelf, "rows": null, "books": true, "row_labels": true, "shelf_label": true}}),
            ),
        ),
    ];
    for (m, p, body) in cases {
        let (st, _, e) = call(&s.state, m, &p, t, body).await;
        assert_eq!(
            (st, e["error_code"].as_str()),
            (404, Some("not_found")),
            "{m} {p}"
        );
    }
    // The batch is still there and still waiting.
    let (_, _, l) = call(&s.state, "GET", B, t, None).await;
    assert!(l["batches"].as_array().unwrap().is_empty());
    assert_eq!(
        api(&s, "GET", B, None).await.1["batches"][0]["status"],
        "pending"
    );
}

fn kinds(b: &Value) -> Vec<String> {
    b["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| match e["kind"].as_str().unwrap() {
            "book" => e["book"]["title"].as_str().unwrap().to_string(),
            "row" => format!("row {}", e["row"]["row"]),
            _ => format!("shelf {}", e["shelf"]["shelf_name"].as_str().unwrap()),
        })
        .collect()
}

fn selection(shelf: &str, rows: Value, books: bool, row_labels: bool, shelf_label: bool) -> Value {
    json!({"shelf": {"shelf_id": shelf, "rows": rows, "books": books,
                      "row_labels": row_labels, "shelf_label": shelf_label}})
}

#[tokio::test]
async fn entries_of_a_shelf_follow_the_shelf_order() {
    let s = seed(Role::Member, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Soggiorno", 3, 10).await;
    let (b2, b1, b3, ebook) = (
        insert_book(&s.state, &s.library_id, "Seconda").await,
        insert_book(&s.state, &s.library_id, "Prima").await,
        insert_book(&s.state, &s.library_id, "Terza").await,
        insert_book(&s.state, &s.library_id, "Digitale").await,
    );
    place(&s, &b2, &shelf, 0, 5).await;
    place(&s, &b1, &shelf, 0, 1).await;
    place(&s, &b3, &shelf, 2, 0).await;
    place(&s, &ebook, &shelf, 0, 3).await;
    sql(
        &s,
        "UPDATE books SET format = 'ebook' WHERE id = ?1",
        vec![ebook.clone()],
    )
    .await;

    let (st, b) = api(
        &s,
        "POST",
        "/api/v1/labels/entries",
        Some(selection(&shelf, Value::Null, true, true, true)),
    )
    .await;
    assert_eq!(st, 200, "{b}");
    assert_eq!(
        kinds(&b),
        [
            "shelf Soggiorno",
            "row 1",
            "Prima",
            "Seconda",
            "row 2",
            "row 3",
            "Terza"
        ]
    );
    assert_eq!(b["missing"], 0);
    assert_eq!(b["shelf_name"], "Soggiorno");
    assert_eq!(b["entries"][0]["shelf"]["rows"], 3);
    assert_eq!(b["entries"][1]["row"]["label_code"], 1);

    let (_, b) = api(
        &s,
        "POST",
        "/api/v1/labels/entries",
        Some(selection(&shelf, json!([3, 1]), true, false, false)),
    )
    .await;
    assert_eq!(kinds(&b), ["Prima", "Seconda", "Terza"]);
    let (_, b) = api(
        &s,
        "POST",
        "/api/v1/labels/entries",
        Some(selection(&shelf, json!([2, 9]), false, true, false)),
    )
    .await;
    assert_eq!(kinds(&b), ["row 2"]);
    assert_eq!(
        api(
            &s,
            "POST",
            "/api/v1/labels/entries",
            Some(selection("nope", Value::Null, true, true, true))
        )
        .await
        .0,
        404
    );
}

#[tokio::test]
async fn entries_of_books_keep_the_order_asked() {
    let s = seed(Role::Member, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "Alfa").await;
    let b = insert_book(&s.state, &s.library_id, "Beta").await;
    let (st, r) = api(
        &s,
        "POST",
        "/api/v1/labels/entries",
        Some(json!({"books": [b, "nope", a]})),
    )
    .await;
    assert_eq!(st, 200);
    assert_eq!(kinds(&r), ["Beta", "Alfa"]);
    assert!(r["shelf_name"].is_null());
    assert_eq!(r["entries"][0]["book"]["reason"], "new");
}

#[tokio::test]
async fn entries_of_a_batch_use_the_place_of_today_and_count_the_missing() {
    let s = seed(Role::Member, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Soggiorno", 2, 10).await;
    let other = insert_shelf(&s.state, &s.library_id, "Studio", 2, 10).await;
    let (a, b) = (
        insert_book(&s.state, &s.library_id, "Alfa").await,
        insert_book(&s.state, &s.library_id, "Beta").await,
    );
    place(&s, &a, &shelf, 0, 0).await;
    place(&s, &b, &shelf, 0, 1).await;
    let items = json!([{"shelf": {"label_code": 1}}, {"row": {"label_code": 1, "row": 2}}, {"book": b}, {"book": a}]);
    let (_, c) = api(&s, "POST", B, Some(new_batch(items))).await;
    let id = c["batch"]["id"].as_str().unwrap().to_string();
    let body = json!({"batch": id});

    let (st, r) = api(&s, "POST", "/api/v1/labels/entries", Some(body.clone())).await;
    assert_eq!(st, 200, "{r}");
    assert_eq!(kinds(&r), ["shelf Soggiorno", "row 2", "Beta", "Alfa"]);
    assert_eq!(r["missing"], 0);
    assert_eq!(
        r["entries"][2]["book"]["location"]["shelf_name"],
        "Soggiorno"
    );

    // Beta moves, Alfa goes away, the cabinet loses its second row.
    place(&s, &b, &other, 1, 3).await;
    sql(
        &s,
        "DELETE FROM shelf_books WHERE book_id = ?1",
        vec![a.clone()],
    )
    .await;
    sql(&s, "DELETE FROM books WHERE id = ?1", vec![a.clone()]).await;
    sql(
        &s,
        "UPDATE shelves SET rows = 1 WHERE id = ?1",
        vec![shelf.clone()],
    )
    .await;
    let (_, r) = api(&s, "POST", "/api/v1/labels/entries", Some(body.clone())).await;
    assert_eq!(kinds(&r), ["shelf Soggiorno", "Beta"]);
    assert_eq!(r["missing"], 2);
    let loc = &r["entries"][1]["book"]["location"];
    assert_eq!(
        (
            loc["shelf_name"].as_str(),
            loc["row"].as_i64(),
            loc["slot"].as_i64()
        ),
        (Some("Studio"), Some(2), Some(4))
    );
    assert_eq!(r["entries"][0]["shelf"]["rows"], 1);

    sql(
        &s,
        "DELETE FROM shelf_books WHERE shelf_id = ?1",
        vec![shelf.clone()],
    )
    .await;
    sql(&s, "DELETE FROM shelves WHERE id = ?1", vec![shelf.clone()]).await;
    let (st, r) = api(&s, "POST", "/api/v1/labels/entries", Some(body)).await;
    assert_eq!(st, 200, "{r}");
    assert_eq!(kinds(&r), ["Beta"]);
    assert_eq!(r["missing"], 3);
    assert_eq!(
        api(
            &s,
            "POST",
            "/api/v1/labels/entries",
            Some(json!({"batch": "nope"}))
        )
        .await
        .0,
        404
    );
}

#[tokio::test]
async fn entries_need_exactly_one_key() {
    let s = seed(Role::Member, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "Alfa").await;
    let sel = selection("x", Value::Null, true, true, true);
    let both = json!({"books": [a], "batch": "x"});
    let mut three = sel.clone();
    three["books"] = json!([a]);
    three["batch"] = json!("x");
    for body in [json!({}), both, three, json!({"books": []})] {
        let (st, e) = api(&s, "POST", "/api/v1/labels/entries", Some(body.clone())).await;
        assert_eq!(
            (st, e["error_code"].as_str()),
            (422, Some("validation")),
            "{body}"
        );
    }
    let many: Vec<String> = (0..2001).map(|i| format!("b{i}")).collect();
    assert_eq!(
        api(
            &s,
            "POST",
            "/api/v1/labels/entries",
            Some(json!({"books": many}))
        )
        .await
        .0,
        422
    );
}

#[tokio::test]
async fn old_apps_still_print() {
    let s = seed(Role::Member, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Soggiorno", 2, 10).await;
    let a = insert_book(&s.state, &s.library_id, "Alfa").await;
    place(&s, &a, &shelf, 0, 0).await;
    let (st, headers, _) = call(
        &s.state,
        "POST",
        "/api/v1/labels/sheet",
        Some(tok(&s)),
        Some(json!({"mode": "print", "format": "dorso", "first_cell": 1,
                    "offset_mm": {"x": 0, "y": 0}, "items": [{"book": a}, {"shelf": {"label_code": 1}}]})),
    )
    .await;
    // The body is a PDF, not JSON: only the headers can be read.
    assert_eq!(st, 200);
    assert_eq!(headers["x-labels-count"], "2");
    assert_eq!(headers["x-labels-numbered"], "1");
    let (st, _, _) = call(
        &s.state,
        "POST",
        "/api/v1/labels/printed",
        Some(tok(&s)),
        Some(json!({"books": [a], "rows": []})),
    )
    .await;
    assert_eq!(st, 204);
    assert_eq!(queue_books(&s).await, 0);
    let (_, l) = api(&s, "GET", B, None).await;
    assert!(l["batches"].as_array().unwrap().is_empty());
    assert_eq!(next_cell(&s, "dorso").await, 1);
}
