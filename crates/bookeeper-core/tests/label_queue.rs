mod common;

use bookeeper_core::auth::Role;
use bookeeper_core::label_queue::{self as lq, Queue, Reason};
use common::*;

async fn q(s: &Seeded) -> Queue {
    let lib = s.library_id.clone();
    s.state.db.run(move |c| lq::queue(c, &lib)).await.unwrap()
}

async fn place(s: &Seeded, book: &str, shelf: &str, row: i64, slot: i64) {
    let (b, sh) = (book.to_string(), shelf.to_string());
    s.state
        .db
        .run(move |c| {
            c.execute("DELETE FROM shelf_books WHERE book_id = ?1", [&b])?;
            c.execute(
                "INSERT INTO shelf_books (book_id, shelf_id, row_index, slot_index, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, 1)",
                rusqlite::params![b, sh, row, slot],
            )
        })
        .await
        .unwrap();
}

async fn unplace(s: &Seeded, book: &str) {
    let b = book.to_string();
    s.state
        .db
        .run(move |c| c.execute("DELETE FROM shelf_books WHERE book_id = ?1", [&b]))
        .await
        .unwrap();
}

async fn printed(s: &Seeded, books: &[&str], rows: &[(i64, i64)], now: i64) {
    let lib = s.library_id.clone();
    let ids: Vec<String> = books.iter().map(|b| b.to_string()).collect();
    let rows = rows.to_vec();
    s.state
        .db
        .run(move |c| lq::record_printed(c, &lib, &ids, &rows, now))
        .await
        .unwrap();
}

async fn exec(s: &Seeded, sql: &'static str) {
    s.state.db.run(move |c| c.execute(sql, [])).await.unwrap();
}

/// One library, a one-row shelf, with every row already printed.
async fn calm() -> (Seeded, String) {
    let s = seed(Role::Owner, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Salotto", 2, 10).await;
    printed(&s, &[], &[(1, 1), (1, 2)], 5).await;
    (s, shelf)
}

fn ids(q: &Queue) -> Vec<&str> {
    q.books.iter().map(|b| b.book_id.as_str()).collect()
}

#[tokio::test]
async fn a_new_book_is_in_the_queue() {
    let (s, shelf) = calm().await;
    let book = insert_book(&s.state, &s.library_id, "Dune").await;
    place(&s, &book, &shelf, 1, 0).await;
    let queue = q(&s).await;
    assert_eq!(queue.books.len(), 1);
    let b = &queue.books[0];
    assert_eq!(b.reason, Reason::New);
    assert!(b.printed.is_none());
    let loc = b.location.as_ref().unwrap();
    assert_eq!((loc.label_code, loc.row, loc.slot), (1, 2, 1));
    assert_eq!(loc.shelf_name, "Salotto");
}

#[tokio::test]
async fn a_printed_book_leaves_the_queue() {
    let (s, shelf) = calm().await;
    let book = insert_book(&s.state, &s.library_id, "Dune").await;
    place(&s, &book, &shelf, 0, 0).await;
    printed(&s, &[&book], &[], 100).await;
    assert!(q(&s).await.books.is_empty());
}

#[tokio::test]
async fn a_book_moved_to_another_row_comes_back_as_moved() {
    let (s, shelf) = calm().await;
    let book = insert_book(&s.state, &s.library_id, "Dune").await;
    place(&s, &book, &shelf, 0, 0).await;
    printed(&s, &[&book], &[], 100).await;
    place(&s, &book, &shelf, 1, 0).await;
    let queue = q(&s).await;
    assert_eq!(queue.books.len(), 1);
    assert_eq!(queue.books[0].reason, Reason::Moved);
    let p = queue.books[0].printed.as_ref().unwrap();
    assert_eq!((p.label_code, p.row, p.printed_at), (Some(1), Some(1), 100));
}

#[tokio::test]
async fn moving_within_the_same_row_keeps_the_label() {
    let (s, shelf) = calm().await;
    let book = insert_book(&s.state, &s.library_id, "Dune").await;
    place(&s, &book, &shelf, 0, 0).await;
    printed(&s, &[&book], &[], 100).await;
    place(&s, &book, &shelf, 0, 7).await;
    assert!(q(&s).await.books.is_empty());
}

#[tokio::test]
async fn unplacing_a_printed_book_marks_it_moved() {
    let (s, shelf) = calm().await;
    let book = insert_book(&s.state, &s.library_id, "Dune").await;
    place(&s, &book, &shelf, 0, 0).await;
    printed(&s, &[&book], &[], 100).await;
    unplace(&s, &book).await;
    let queue = q(&s).await;
    assert_eq!(queue.books[0].reason, Reason::Moved);
    assert!(queue.books[0].location.is_none());
    // Printing it unplaced stores NULLs, and then it is current.
    printed(&s, &[&book], &[], 200).await;
    assert!(q(&s).await.books.is_empty());
    let lib = s.library_id.clone();
    let b = book.clone();
    let books = s
        .state
        .db
        .run(move |c| lq::books_for_labels(c, &lib, &[b]))
        .await
        .unwrap();
    let p = books[0].printed.as_ref().unwrap();
    assert_eq!((p.label_code, p.row), (None, None));
    assert_eq!(books[0].reason, Reason::Current);
}

#[tokio::test]
async fn ebooks_and_audiobooks_are_left_out() {
    let (s, _) = calm().await;
    let a = insert_book(&s.state, &s.library_id, "Carta").await;
    let e = insert_book(&s.state, &s.library_id, "Digitale").await;
    let u = insert_book(&s.state, &s.library_id, "Voce").await;
    let (e2, u2) = (e.clone(), u.clone());
    s.state
        .db
        .run(move |c| {
            c.execute("UPDATE books SET format = 'ebook' WHERE id = ?1", [&e2])?;
            c.execute("UPDATE books SET format = 'audiobook' WHERE id = ?1", [&u2])
        })
        .await
        .unwrap();
    assert_eq!(ids(&q(&s).await), vec![a.as_str()]);
}

#[tokio::test]
async fn new_rows_are_listed_until_printed() {
    let s = seed(Role::Owner, None, None).await;
    insert_shelf(&s.state, &s.library_id, "Studio", 3, 10).await;
    let queue = q(&s).await;
    let rows: Vec<(i64, i64)> = queue.rows.iter().map(|r| (r.label_code, r.row)).collect();
    assert_eq!(rows, vec![(1, 1), (1, 2), (1, 3)]);
    printed(&s, &[], &[(1, 2), (1, 9), (7, 1)], 50).await;
    let rows: Vec<i64> = q(&s).await.rows.iter().map(|r| r.row).collect();
    assert_eq!(rows, vec![1, 3]);
}

#[tokio::test]
async fn deleting_a_shelf_forgets_its_row_prints() {
    let s = seed(Role::Owner, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Studio", 2, 10).await;
    printed(&s, &[], &[(1, 1), (1, 2)], 50).await;
    assert!(q(&s).await.rows.is_empty());
    let sh = shelf.clone();
    s.state
        .db
        .run(move |c| c.execute("DELETE FROM shelves WHERE id = ?1", [&sh]))
        .await
        .unwrap();
    insert_shelf(&s.state, &s.library_id, "Nuovo", 2, 10).await;
    assert_eq!(q(&s).await.rows.len(), 2);
}

#[tokio::test]
async fn queue_order_follows_the_shelves() {
    let s = seed(Role::Owner, None, None).await;
    let s1 = insert_shelf(&s.state, &s.library_id, "Uno", 2, 10).await;
    let s2 = insert_shelf(&s.state, &s.library_id, "Due", 2, 10).await;
    printed(&s, &[], &[(1, 1), (1, 2), (2, 1), (2, 2)], 1).await;
    let loose_b = insert_book(&s.state, &s.library_id, "bravo").await;
    let loose_a = insert_book(&s.state, &s.library_id, "Alfa").await;
    let b1 = insert_book(&s.state, &s.library_id, "z").await;
    let b2 = insert_book(&s.state, &s.library_id, "y").await;
    let b3 = insert_book(&s.state, &s.library_id, "x").await;
    place(&s, &b1, &s2, 0, 3).await;
    place(&s, &b2, &s1, 1, 0).await;
    place(&s, &b3, &s1, 0, 5).await;
    let queue = q(&s).await;
    assert_eq!(
        ids(&queue),
        vec![&b3, &b2, &b1, &loose_a, &loose_b]
            .into_iter()
            .map(|x| x.as_str())
            .collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn count_matches_the_queue() {
    let s = seed(Role::Owner, None, None).await;
    insert_shelf(&s.state, &s.library_id, "Uno", 3, 10).await;
    insert_book(&s.state, &s.library_id, "A").await;
    insert_book(&s.state, &s.library_id, "B").await;
    let lib = s.library_id.clone();
    let n = s
        .state
        .db
        .run(move |c| lq::queue_count(c, &lib))
        .await
        .unwrap();
    let queue = q(&s).await;
    assert_eq!((n.books, n.rows), (2, 3));
    assert_eq!(
        (n.books, n.rows),
        (queue.books.len() as i64, queue.rows.len() as i64)
    );
}

#[tokio::test]
async fn books_for_labels_keeps_the_order_and_drops_strangers() {
    let s = seed(Role::Owner, None, None).await;
    let (other, _) = other_library(&s.state).await;
    let a = insert_book(&s.state, &s.library_id, "A").await;
    let b = insert_book(&s.state, &s.library_id, "B").await;
    let foreign = insert_book(&s.state, &other, "F").await;
    printed(&s, &[&a], &[], 9).await;
    let lib = s.library_id.clone();
    let ask = vec![b.clone(), foreign, "nope".to_string(), a.clone()];
    let got = s
        .state
        .db
        .run(move |c| lq::books_for_labels(c, &lib, &ask))
        .await
        .unwrap();
    let got_ids: Vec<&str> = got.iter().map(|x| x.book_id.as_str()).collect();
    assert_eq!(got_ids, vec![b.as_str(), a.as_str()]);
    assert_eq!(got[0].reason, Reason::New);
    assert_eq!(got[1].reason, Reason::Current);
}

async fn number(s: &Seeded, ids: Vec<String>, save: bool) -> Vec<(String, i64)> {
    let lib = s.library_id.clone();
    s.state
        .db
        .run(move |c| lq::number_books(c, &lib, &ids, save))
        .await
        .unwrap()
}

#[tokio::test]
async fn number_books_starts_after_the_max() {
    let s = seed(Role::Owner, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "A").await;
    let b = insert_book(&s.state, &s.library_id, "B").await;
    let c = insert_book(&s.state, &s.library_id, "C").await;
    let a2 = a.clone();
    s.state
        .db
        .run(move |c| {
            c.execute(
                "UPDATE books SET progressive_number = 41 WHERE id = ?1",
                [&a2],
            )
        })
        .await
        .unwrap();
    let ask = vec![c.clone(), b.clone()];
    let dry = number(&s, ask.clone(), false).await;
    assert_eq!(dry, vec![(c.clone(), 42), (b.clone(), 43)]);
    exec(&s, "UPDATE books SET updated_at = updated_at").await;
    let unchanged = number(&s, ask.clone(), false).await;
    assert_eq!(unchanged, dry);
    let saved = number(&s, ask, true).await;
    assert_eq!(saved, dry);
    // The numbers stay: nothing is left to number.
    assert!(number(&s, vec![b.clone(), c.clone()], true)
        .await
        .is_empty());
    let lib = s.library_id.clone();
    let b2 = b.clone();
    let n: i64 = s
        .state
        .db
        .run(move |c| {
            c.query_row(
                "SELECT progressive_number FROM books WHERE id = ?1 AND library_id = ?2",
                rusqlite::params![b2, lib],
                |r| r.get(0),
            )
        })
        .await
        .unwrap();
    assert_eq!(n, 43);
}

#[tokio::test]
async fn numbers_do_not_touch_numbered_books() {
    let s = seed(Role::Owner, None, None).await;
    let a = insert_book(&s.state, &s.library_id, "A").await;
    let b = insert_book(&s.state, &s.library_id, "B").await;
    let a2 = a.clone();
    s.state
        .db
        .run(move |c| {
            c.execute(
                "UPDATE books SET progressive_number = 5 WHERE id = ?1",
                [&a2],
            )
        })
        .await
        .unwrap();
    let got = number(&s, vec![a.clone(), b.clone(), b.clone(), "zz".into()], true).await;
    assert_eq!(got, vec![(b, 6)]);
    let lib = s.library_id.clone();
    let n: i64 = s
        .state
        .db
        .run(move |c| {
            c.query_row(
                "SELECT progressive_number FROM books WHERE id = ?1 AND library_id = ?2",
                rusqlite::params![a, lib],
                |r| r.get(0),
            )
        })
        .await
        .unwrap();
    assert_eq!(n, 5);
}

#[tokio::test]
async fn resolve_finds_books_and_rows_of_this_library_only() {
    let s = seed(Role::Owner, None, None).await;
    let (other, _) = other_library(&s.state).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Uno", 2, 10).await;
    insert_shelf(&s.state, &other, "Altrove", 2, 10).await;
    let book = insert_book(&s.state, &s.library_id, "Dune").await;
    let foreign = insert_book(&s.state, &other, "Altro").await;
    place(&s, &book, &shelf, 1, 0).await;
    let (b2, f2) = (book.clone(), foreign.clone());
    s.state
        .db
        .run(move |c| {
            c.execute(
                "UPDATE books SET progressive_number = 412 WHERE id = ?1",
                [&b2],
            )?;
            c.execute(
                "UPDATE books SET progressive_number = 413 WHERE id = ?1",
                [&f2],
            )
        })
        .await
        .unwrap();
    let lib = s.library_id.clone();
    let (found, missing, row, row2, row3, row4) = s
        .state
        .db
        .run(move |c| {
            Ok((
                lq::resolve_book(c, &lib, 412)?,
                lq::resolve_book(c, &lib, 413)?,
                lq::resolve_row(c, &lib, 1, 2)?,
                lq::resolve_row(c, &lib, 1, 1)?,
                lq::resolve_row(c, &lib, 1, 3)?,
                lq::resolve_row(c, &lib, 9, 1)?,
            ))
        })
        .await
        .unwrap();
    assert_eq!(found, Some((book, "Dune".to_string())));
    assert!(missing.is_none());
    let row = row.unwrap();
    assert_eq!(
        (row.shelf_id.as_str(), row.book_count, row.row),
        (shelf.as_str(), 1, 2)
    );
    assert_eq!(row2.unwrap().book_count, 0);
    assert!(row3.is_none() && row4.is_none());
}

#[tokio::test]
async fn last_printed_at_is_the_latest_print() {
    let s = seed(Role::Owner, None, None).await;
    insert_shelf(&s.state, &s.library_id, "Uno", 2, 10).await;
    let book = insert_book(&s.state, &s.library_id, "A").await;
    assert_eq!(q(&s).await.last_printed_at, None);
    printed(&s, &[&book], &[], 30).await;
    printed(&s, &[], &[(1, 1)], 20).await;
    assert_eq!(q(&s).await.last_printed_at, Some(30));
    printed(&s, &[], &[(1, 2)], 60).await;
    assert_eq!(q(&s).await.last_printed_at, Some(60));
    // A reprint overwrites.
    printed(&s, &[&book], &[], 70).await;
    assert_eq!(q(&s).await.last_printed_at, Some(70));
}

#[tokio::test]
async fn resolve_shelf_finds_the_shelf_by_its_code() {
    let (s, shelf) = calm().await;
    let book = insert_book(&s.state, &s.library_id, "Dune").await;
    place(&s, &book, &shelf, 0, 0).await;
    let lib = s.library_id.clone();
    let found = s
        .state
        .db
        .run(move |c| {
            Ok((
                lq::resolve_shelf(c, &lib, 1)?,
                lq::resolve_shelf(c, &lib, 2)?,
            ))
        })
        .await
        .unwrap();
    let shelf_found = found.0.unwrap();
    assert_eq!(shelf_found.shelf_id, shelf);
    assert_eq!(
        (shelf_found.shelf_name.as_str(), shelf_found.label_code),
        ("Salotto", 1)
    );
    assert_eq!((shelf_found.rows, shelf_found.book_count), (2, 1));
    assert!(shelf_found.room_name.is_none());
    assert!(found.1.is_none());
}
