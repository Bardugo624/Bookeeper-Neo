mod common;

use bookeeper_core::auth::Role;
use bookeeper_core::label_batches::{
    self as lb, Answer, Batch, BatchError, ItemKind, NewBatch, NewItem, Outcome,
};
use bookeeper_core::label_queue::{self as lq, Queue, Reason};
use bookeeper_core::labels::{FormatId, Lang};
use bookeeper_core::Db;
use common::*;
use rusqlite::Connection;

async fn db<R: Send + 'static>(
    s: &Seeded,
    f: impl FnOnce(&Connection, &str, &str) -> R + Send + 'static,
) -> R {
    let (l, u) = (s.library_id.clone(), s.user_id.clone());
    s.state.db.run(move |c| Ok(f(c, &l, &u))).await.unwrap()
}

async fn exec(s: &Seeded, sql: &'static str) {
    s.state.db.run(move |c| c.execute(sql, [])).await.unwrap();
}

fn batch(format: FormatId, first_cell: u32, items: Vec<NewItem>) -> NewBatch {
    NewBatch {
        format,
        first_cell,
        outlines: false,
        lang: Lang::It,
        items,
    }
}

fn books(ids: &[String]) -> Vec<NewItem> {
    ids.iter().map(|i| NewItem::Book(i.clone())).collect()
}

async fn create(s: &Seeded, nb: NewBatch, now: i64) -> Result<(Batch, usize), BatchError> {
    db(s, move |c, l, u| lb::create(c, l, u, &nb, now)).await
}

async fn answer(s: &Seeded, id: &str, a: Answer, now: i64) -> Result<Batch, BatchError> {
    let id = id.to_string();
    db(s, move |c, l, u| lb::answer(c, l, u, &id, &a, now)).await
}

async fn undo(s: &Seeded, id: &str, now: i64) -> Result<Batch, BatchError> {
    let id = id.to_string();
    db(s, move |c, l, u| lb::undo(c, l, u, &id, now)).await
}

async fn get(s: &Seeded, id: &str) -> Batch {
    let id = id.to_string();
    db(s, move |c, l, _| lb::get(c, l, &id)).await.unwrap()
}

async fn items(s: &Seeded, id: &str) -> Vec<lb::BatchItem> {
    let id = id.to_string();
    db(s, move |c, l, _| lb::items(c, l, &id)).await.unwrap()
}

/// The queue, without inventory numbers: creating a batch numbers its books for good.
async fn queue(s: &Seeded) -> Queue {
    let mut q = db(s, |c, l, _| lq::queue(c, l)).await.unwrap();
    for b in &mut q.books {
        b.progressive_number = None;
    }
    q
}

async fn next_cell(s: &Seeded, format: FormatId) -> u32 {
    let sheets = db(s, |c, l, _| lb::sheets(c, l)).await.unwrap();
    sheets
        .iter()
        .find(|x| x.format == format)
        .unwrap()
        .next_cell
}

async fn set_sheet(s: &Seeded, format: FormatId, cell: u32) {
    db(s, move |c, l, u| {
        lb::set_sheet(c, l, u, format, cell, false, 5).unwrap()
    })
    .await;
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

async fn print(s: &Seeded, books: &[&str], rows: &[(i64, i64)], now: i64) {
    let ids: Vec<String> = books.iter().map(|b| b.to_string()).collect();
    let rows = rows.to_vec();
    db(s, move |c, l, _| lq::record_printed(c, l, &ids, &rows, now))
        .await
        .unwrap();
}

/// What is registered as printed: (book, code, row, at) and (shelf, row, at).
type Prints = (
    Vec<(String, Option<i64>, Option<i64>, i64)>,
    Vec<(String, i64, i64)>,
);

async fn prints(s: &Seeded) -> Prints {
    s.state
        .db
        .run(|c| {
            let mut a = c.prepare(
                "SELECT book_id, label_code, shelf_row, printed_at FROM book_label_prints ORDER BY book_id",
            )?;
            let a = a
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut b = c.prepare(
                "SELECT shelf_id, shelf_row, printed_at FROM row_label_prints ORDER BY shelf_id, shelf_row",
            )?;
            let b = b
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok((a, b))
        })
        .await
        .unwrap()
}

/// A library with a shelf of 3 rows, and `n` books placed on it, one per slot.
async fn shelf_with(n: usize) -> (Seeded, String, Vec<String>) {
    let s = seed(Role::Owner, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Salotto", 3, 20).await;
    let mut ids = Vec::new();
    for i in 0..n {
        let b = insert_book(&s.state, &s.library_id, &format!("Libro {i}")).await;
        place(&s, &b, &shelf, 0, i as i64).await;
        ids.push(b);
    }
    (s, shelf, ids)
}

fn no_answer() -> Answer {
    Answer::default()
}

#[tokio::test]
async fn a_batch_waits_until_answered() {
    let (s, _, ids) = shelf_with(2).await;
    let (b, skipped) = create(&s, batch(FormatId::Dorso, 3, books(&ids)), 10)
        .await
        .unwrap();
    assert_eq!(skipped, 0);
    assert!(b.pending && !b.can_undo);
    assert_eq!((b.count, b.books, b.rows, b.shelves), (2, 2, 0, 0));
    assert_eq!((b.sheets, b.first_cell, b.last_cell), (1, 3, 4));
    assert_eq!((b.good, b.redo, b.not_out), (0, 0, 0));
    assert_eq!(b.created_by.as_deref(), Some("Ada"));
    assert_eq!(b.shelf_name.as_deref(), Some("Salotto"));
    let its = items(&s, &b.id).await;
    assert_eq!(its.iter().map(|i| i.cell).collect::<Vec<_>>(), [3, 4]);
    assert!(its.iter().all(|i| i.outcome.is_none() && i.page == 0));
    // The books were numbered, and nothing else moved.
    assert_eq!(
        its.iter().map(|i| i.progressive).collect::<Vec<_>>(),
        [Some(1), Some(2)]
    );
    assert_eq!(queue(&s).await.books.len(), 2);
    assert!(prints(&s).await.0.is_empty());
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 1);
    assert_eq!(db(&s, |c, l, _| lb::list(c, l)).await.unwrap().len(), 1);
    let a = answer(&s, &b.id, no_answer(), 20).await.unwrap();
    assert!(!a.pending && a.answered_at == Some(20) && a.answered_by.as_deref() == Some("Ada"));
    assert_eq!((a.good, a.redo, a.not_out), (2, 0, 0));
}

#[tokio::test]
async fn only_one_batch_waits() {
    let (s, _, ids) = shelf_with(2).await;
    create(&s, batch(FormatId::Dorso, 1, books(&ids[..1])), 10)
        .await
        .unwrap();
    let again = create(&s, batch(FormatId::Striscia, 1, books(&ids[1..])), 11).await;
    assert!(matches!(again, Err(BatchError::Pending)));
    // The refused batch numbered nothing.
    let unnumbered: i64 = db(&s, |c, _, _| {
        c.query_row(
            "SELECT COUNT(*) FROM books WHERE progressive_number IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap()
    })
    .await;
    assert_eq!(unnumbered, 1);
}

#[test]
fn only_one_batch_waits_from_two_connections() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bookeeper.sqlite");
    let first = Db::open(&path).unwrap();
    first
        .with(|c| {
            c.execute_batch(
                "INSERT INTO libraries (id, name, created_at) VALUES ('L', 'Casa', 0);
                 INSERT INTO users (id, library_id, display_name, role, created_at)
                   VALUES ('U', 'L', 'Ada', 'owner', 0);
                 INSERT INTO books (id, library_id, title, created_at, updated_at)
                   VALUES ('B1', 'L', 'Uno', 0, 0), ('B2', 'L', 'Due', 0, 0);",
            )
        })
        .unwrap();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let handles: Vec<_> = ["B1", "B2"]
        .into_iter()
        .map(|book| {
            let (path, barrier) = (path.clone(), barrier.clone());
            std::thread::spawn(move || {
                let db = Db::open(&path).unwrap();
                barrier.wait();
                db.with(|c| {
                    Ok(lb::create(
                        c,
                        "L",
                        "U",
                        &batch(FormatId::Dorso, 1, vec![NewItem::Book(book.into())]),
                        10,
                    ))
                })
                .unwrap()
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| matches!(r, Err(BatchError::Pending)))
            .count(),
        1
    );
}

#[tokio::test]
async fn a_failed_create_leaves_no_numbers() {
    let (s, _, ids) = shelf_with(2).await;
    exec(
        &s,
        "CREATE TRIGGER boom BEFORE INSERT ON label_batch_items \
         BEGIN SELECT RAISE(ABORT, 'no'); END",
    )
    .await;
    let r = create(&s, batch(FormatId::Dorso, 1, books(&ids)), 10).await;
    assert!(matches!(r, Err(BatchError::Db(_))));
    let numbered: i64 = db(&s, |c, _, _| {
        c.query_row(
            "SELECT COUNT(*) FROM books WHERE progressive_number IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .unwrap()
    })
    .await;
    assert_eq!(numbered, 0);
    assert!(db(&s, |c, l, _| lb::list(c, l)).await.unwrap().is_empty());
    // Nothing is left half open: the next batch works once the fault is gone.
    exec(&s, "DROP TRIGGER boom").await;
    create(&s, batch(FormatId::Dorso, 1, books(&ids)), 11)
        .await
        .unwrap();
}

#[tokio::test]
async fn items_keep_what_was_printed_after_the_book_changes() {
    let (s, shelf, ids) = shelf_with(2).await;
    exec(&s, "INSERT INTO rooms (id, library_id, name, created_at) SELECT 'R', library_id, 'Studio', 0 FROM shelves").await;
    exec(&s, "UPDATE shelves SET room_id = 'R'").await;
    let (b, _) = create(
        &s,
        batch(
            FormatId::Dorso,
            1,
            vec![
                NewItem::Book(ids[0].clone()),
                NewItem::Book(ids[1].clone()),
                NewItem::Row {
                    label_code: 1,
                    row: 2,
                },
                NewItem::Shelf { label_code: 1 },
            ],
        ),
        10,
    )
    .await
    .unwrap();
    let before = items(&s, &b.id).await;
    assert_eq!(before[0].title.as_deref(), Some("Libro 0"));
    assert_eq!(
        (before[0].label_code, before[0].shelf_row),
        (Some(1), Some(1))
    );
    assert_eq!(before[0].room_name.as_deref(), Some("Studio"));
    assert_eq!(before[2].kind, ItemKind::Row);
    assert_eq!(before[2].shelf_row, Some(2));
    assert_eq!(before[3].kind, ItemKind::Shelf);

    exec(&s, "UPDATE books SET title = 'Altro'").await;
    exec(&s, "UPDATE shelves SET name = 'Camera', label_code = 9").await;
    place(&s, &ids[0], &shelf, 2, 0).await;
    let after = items(&s, &b.id).await;
    assert_eq!(before, after);

    // A deleted book and a deleted shelf leave the printed words behind.
    exec(&s, "DELETE FROM books WHERE title = 'Altro'").await;
    let gone = items(&s, &b.id).await;
    assert!(gone[0].book_id.is_none() && gone[1].book_id.is_none());
    assert_eq!(gone[0].title.as_deref(), Some("Libro 0"));
    assert_eq!(gone[1].title.as_deref(), Some("Libro 1"));
    exec(&s, "DELETE FROM shelves").await;
    let gone = items(&s, &b.id).await;
    assert!(gone.iter().all(|i| i.shelf_id.is_none()));
    assert_eq!(gone[0].shelf_name.as_deref(), Some("Salotto"));
    assert_eq!(gone[3].shelf_name.as_deref(), Some("Salotto"));
    assert_eq!(gone[3].label_code, Some(1));
    // And the batch can still be answered.
    let a = answer(&s, &b.id, no_answer(), 20).await.unwrap();
    assert_eq!(a.good, 4);
    assert!(prints(&s).await.0.is_empty());
}

#[tokio::test]
async fn a_book_moved_before_the_answer_comes_back_as_moved() {
    let (s, shelf, ids) = shelf_with(1).await;
    print(&s, &[], &[(1, 1), (1, 2), (1, 3)], 1).await;
    assert_eq!(queue(&s).await.books[0].reason, Reason::New);
    let (b, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids)), 10)
        .await
        .unwrap();
    place(&s, &ids[0], &shelf, 1, 0).await;
    answer(&s, &b.id, no_answer(), 20).await.unwrap();
    let q = queue(&s).await;
    assert_eq!(q.books.len(), 1);
    assert_eq!(q.books[0].reason, Reason::Moved);
    let p = q.books[0].printed.as_ref().unwrap();
    // What was printed was the place of the creation.
    assert_eq!((p.label_code, p.row, p.printed_at), (Some(1), Some(1), 20));
    assert_eq!(q.books[0].location.as_ref().unwrap().row, 2);
}

#[tokio::test]
async fn redo_puts_a_label_in_order_back_in_the_queue() {
    let (s, _, ids) = shelf_with(2).await;
    print(&s, &[&ids[0], &ids[1]], &[(1, 1), (1, 2), (1, 3)], 5).await;
    assert!(queue(&s).await.books.is_empty());
    let (b, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids)), 10)
        .await
        .unwrap();
    let a = answer(
        &s,
        &b.id,
        Answer {
            redo: vec![1],
            not_out: vec![],
        },
        20,
    )
    .await
    .unwrap();
    assert_eq!((a.good, a.redo), (1, 1));
    let q = queue(&s).await;
    assert_eq!(q.books.len(), 1);
    assert_eq!(q.books[0].book_id, ids[1]);
    assert_eq!(q.books[0].reason, Reason::New);
    let its = items(&s, &b.id).await;
    assert_eq!(its[0].outcome, Some(Outcome::Good));
    assert_eq!(its[1].outcome, Some(Outcome::Redo));
}

#[tokio::test]
async fn redo_leaves_new_and_moved_books_in_the_queue() {
    let (s, shelf, ids) = shelf_with(2).await;
    print(&s, &[], &[(1, 1), (1, 2), (1, 3)], 5).await;
    // ids[1] was printed on row 1 and then moved to row 2; ids[0] never printed.
    print(&s, &[&ids[1]], &[], 6).await;
    place(&s, &ids[1], &shelf, 1, 0).await;
    let before = prints(&s).await;
    let (b, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids)), 10)
        .await
        .unwrap();
    answer(
        &s,
        &b.id,
        Answer {
            redo: vec![0, 1],
            not_out: vec![],
        },
        20,
    )
    .await
    .unwrap();
    let q = queue(&s).await;
    assert_eq!(q.books.len(), 2);
    assert_eq!(q.books[0].reason, Reason::New);
    assert_eq!(q.books[1].reason, Reason::Moved);
    assert_eq!(prints(&s).await, before);
}

#[tokio::test]
async fn redo_of_a_row_puts_it_back() {
    let (s, _, _) = shelf_with(0).await;
    print(&s, &[], &[(1, 1), (1, 2), (1, 3)], 5).await;
    assert!(queue(&s).await.rows.is_empty());
    let rows = vec![
        NewItem::Row {
            label_code: 1,
            row: 1,
        },
        NewItem::Row {
            label_code: 1,
            row: 2,
        },
    ];
    let (b, _) = create(&s, batch(FormatId::Dorso, 1, rows), 10)
        .await
        .unwrap();
    answer(
        &s,
        &b.id,
        Answer {
            redo: vec![1],
            not_out: vec![],
        },
        20,
    )
    .await
    .unwrap();
    let q = queue(&s).await;
    assert_eq!(q.rows.len(), 1);
    assert_eq!(q.rows[0].row, 2);
}

#[tokio::test]
async fn a_sheet_that_never_came_out_changes_nothing_for_its_labels() {
    let (s, _, ids) = shelf_with(3).await;
    print(&s, &[&ids[2]], &[(1, 1), (1, 2), (1, 3)], 5).await;
    let before = (queue(&s).await, prints(&s).await);
    let (b, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids)), 10)
        .await
        .unwrap();
    // A label to redo on a page that did not come out is "not out".
    let a = answer(
        &s,
        &b.id,
        Answer {
            redo: vec![2],
            not_out: vec![0],
        },
        20,
    )
    .await
    .unwrap();
    assert_eq!((a.good, a.redo, a.not_out), (0, 0, 3));
    assert_eq!((queue(&s).await, prints(&s).await), before);
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 1);
    let sheets = db(&s, |c, l, _| lb::sheets(c, l)).await.unwrap();
    assert!(sheets.iter().all(|x| x.updated_at.is_none()));
    assert!(items(&s, &b.id)
        .await
        .iter()
        .all(|i| i.outcome == Some(Outcome::NotOut)));
}

/// Prints `n` labels from `first_cell` on a big-label sheet (44 cells), answers with
/// the pages in `not_out`, and tells where the sheet is.
async fn sheet_after(n: usize, first_cell: u32, not_out: Vec<u32>) -> u32 {
    let (s, _, ids) = shelf_with(n).await;
    let (b, _) = create(&s, batch(FormatId::Grande, first_cell, books(&ids)), 10)
        .await
        .unwrap();
    answer(
        &s,
        &b.id,
        Answer {
            redo: vec![],
            not_out,
        },
        20,
    )
    .await
    .unwrap();
    next_cell(&s, FormatId::Grande).await
}

#[tokio::test]
async fn the_sheet_moves_to_the_last_page_that_came_out() {
    // 5 labels on page 0 (cells 40..44), 44 on page 1, 3 on page 2.
    assert_eq!(sheet_after(52, 40, vec![]).await, 4);
    // The last page did not come out: the one before was full.
    assert_eq!(sheet_after(52, 40, vec![2]).await, 1);
    // The first page did not come out but the second did (cells 1..3).
    assert_eq!(sheet_after(8, 40, vec![0]).await, 4);
    // None came out.
    assert_eq!(sheet_after(8, 40, vec![0, 1]).await, 1);
    // The last cell was used.
    assert_eq!(sheet_after(44, 1, vec![]).await, 1);
    assert_eq!(sheet_after(5, 40, vec![]).await, 1);
    assert_eq!(sheet_after(3, 10, vec![]).await, 13);
}

#[tokio::test]
async fn a_sheet_changed_by_hand_is_left_alone() {
    let (s, _, ids) = shelf_with(2).await;
    let (b, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids)), 10)
        .await
        .unwrap();
    set_sheet(&s, FormatId::Dorso, 20).await;
    let a = answer(&s, &b.id, no_answer(), 30).await.unwrap();
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 20);
    assert!(a.can_undo);
    // Undoing does not touch it either.
    undo(&s, &b.id, 40).await.unwrap();
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 20);
}

#[tokio::test]
async fn undo_restores_prints_queue_and_sheet() {
    let (s, shelf, ids) = shelf_with(3).await;
    let extra = insert_book(&s.state, &s.library_id, "Altrove").await;
    place(&s, &extra, &shelf, 2, 0).await;
    print(&s, &[], &[(1, 1)], 3).await;
    // ids[1]: printed and moved; ids[2]: printed and in order; ids[0]: new.
    print(&s, &[&ids[1], &ids[2]], &[], 4).await;
    place(&s, &ids[1], &shelf, 1, 0).await;
    set_sheet(&s, FormatId::Dorso, 7).await;
    let queue_before = queue(&s).await;
    let prints_before = prints(&s).await;
    let all: Vec<NewItem> = vec![
        NewItem::Book(ids[0].clone()),
        NewItem::Book(ids[1].clone()),
        NewItem::Book(ids[2].clone()),
        NewItem::Book(extra.clone()),
        NewItem::Row {
            label_code: 1,
            row: 1,
        },
        NewItem::Row {
            label_code: 1,
            row: 2,
        },
        NewItem::Shelf { label_code: 1 },
    ];
    let (b, _) = create(&s, batch(FormatId::Dorso, 7, all), 10)
        .await
        .unwrap();
    let numbered_before = prints(&s).await;
    assert_eq!(numbered_before, prints_before);
    let a = answer(
        &s,
        &b.id,
        Answer {
            redo: vec![2, 5],
            not_out: vec![],
        },
        20,
    )
    .await
    .unwrap();
    assert!(a.can_undo);
    assert_ne!(queue(&s).await, queue_before);
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 14);
    let u = undo(&s, &b.id, 30).await.unwrap();
    assert!(u.pending && !u.can_undo);
    assert!(u.answered_at.is_none() && u.answered_by.is_none());
    assert_eq!((u.good, u.redo, u.not_out), (0, 0, 0));
    assert_eq!(queue(&s).await, queue_before);
    assert_eq!(prints(&s).await, prints_before);
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 7);
    assert!(items(&s, &b.id).await.iter().all(|i| i.outcome.is_none()));
    // It can be answered again, and then the sheet moves again.
    answer(&s, &b.id, no_answer(), 40).await.unwrap();
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 14);
}

#[tokio::test]
async fn undo_of_a_sheet_that_had_no_row_goes_back_to_one() {
    let (s, _, ids) = shelf_with(2).await;
    let (b, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids)), 10)
        .await
        .unwrap();
    answer(&s, &b.id, no_answer(), 20).await.unwrap();
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 3);
    undo(&s, &b.id, 30).await.unwrap();
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 1);
}

#[tokio::test]
async fn undo_leaves_a_sheet_changed_since() {
    let (s, _, ids) = shelf_with(2).await;
    let (b, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids)), 10)
        .await
        .unwrap();
    answer(&s, &b.id, no_answer(), 20).await.unwrap();
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 3);
    set_sheet(&s, FormatId::Dorso, 30).await;
    undo(&s, &b.id, 40).await.unwrap();
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 30);
    assert_eq!(queue(&s).await.books.len(), 2);
    // Answering again leaves it alone too: it is another sheet by now.
    answer(&s, &b.id, no_answer(), 50).await.unwrap();
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 30);
}

#[tokio::test]
async fn answering_again_after_an_undo_moves_the_sheet_again() {
    let (s, _, ids) = shelf_with(2).await;
    let (b, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids)), 10)
        .await
        .unwrap();
    for at in [20, 40] {
        answer(&s, &b.id, no_answer(), at).await.unwrap();
        assert_eq!(next_cell(&s, FormatId::Dorso).await, 3);
        undo(&s, &b.id, at + 10).await.unwrap();
        assert_eq!(next_cell(&s, FormatId::Dorso).await, 1);
    }
}

#[tokio::test]
async fn undo_is_only_for_the_latest_batch() {
    let (s, _, ids) = shelf_with(2).await;
    let (b1, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids[..1])), 10)
        .await
        .unwrap();
    answer(&s, &b1.id, no_answer(), 11).await.unwrap();
    let (b2, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids[1..])), 20)
        .await
        .unwrap();
    // The newer one waits: nothing can be taken back.
    assert!(matches!(
        undo(&s, &b1.id, 21).await,
        Err(BatchError::NotLast)
    ));
    assert!(matches!(
        undo(&s, &b2.id, 21).await,
        Err(BatchError::NotLast)
    ));
    answer(&s, &b2.id, no_answer(), 22).await.unwrap();
    assert!(matches!(
        undo(&s, &b1.id, 23).await,
        Err(BatchError::NotLast)
    ));
    assert!(undo(&s, &b2.id, 23).await.is_ok());
    assert!(matches!(
        undo(&s, "nope", 24).await,
        Err(BatchError::NotFound)
    ));
}

#[tokio::test]
async fn can_undo_says_the_same() {
    let (s, _, ids) = shelf_with(2).await;
    let (b1, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids[..1])), 10)
        .await
        .unwrap();
    assert!(!b1.can_undo);
    answer(&s, &b1.id, no_answer(), 11).await.unwrap();
    assert!(get(&s, &b1.id).await.can_undo);
    let (b2, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids[1..])), 20)
        .await
        .unwrap();
    assert!(!get(&s, &b1.id).await.can_undo);
    assert!(!get(&s, &b2.id).await.can_undo);
    answer(&s, &b2.id, no_answer(), 21).await.unwrap();
    let all = db(&s, |c, l, _| lb::list(c, l)).await.unwrap();
    assert_eq!(
        all.iter()
            .map(|b| (b.id.clone(), b.can_undo))
            .collect::<Vec<_>>(),
        [(b2.id.clone(), true), (b1.id.clone(), false)]
    );
    undo(&s, &b2.id, 22).await.unwrap();
    assert!(!get(&s, &b2.id).await.can_undo);
    assert!(!get(&s, &b1.id).await.can_undo);
}

#[tokio::test]
async fn answering_twice_is_refused() {
    let (s, _, ids) = shelf_with(2).await;
    let (b, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids)), 10)
        .await
        .unwrap();
    answer(&s, &b.id, no_answer(), 20).await.unwrap();
    let state = (
        queue(&s).await,
        prints(&s).await,
        next_cell(&s, FormatId::Dorso).await,
    );
    let again = answer(
        &s,
        &b.id,
        Answer {
            redo: vec![0],
            not_out: vec![],
        },
        30,
    )
    .await;
    assert!(matches!(again, Err(BatchError::Answered)));
    assert_eq!(
        state,
        (
            queue(&s).await,
            prints(&s).await,
            next_cell(&s, FormatId::Dorso).await
        )
    );
    assert_eq!(get(&s, &b.id).await.answered_at, Some(20));
}

#[tokio::test]
async fn bad_positions_and_pages_are_refused() {
    let (s, _, ids) = shelf_with(2).await;
    let (b, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids)), 10)
        .await
        .unwrap();
    let before = (queue(&s).await, prints(&s).await);
    for bad in [
        Answer {
            redo: vec![2],
            not_out: vec![],
        },
        Answer {
            redo: vec![-1],
            not_out: vec![],
        },
        Answer {
            redo: vec![],
            not_out: vec![1],
        },
        Answer {
            redo: vec![0],
            not_out: vec![9],
        },
    ] {
        assert!(matches!(
            answer(&s, &b.id, bad, 20).await,
            Err(BatchError::BadAnswer)
        ));
    }
    assert!(get(&s, &b.id).await.pending);
    assert_eq!((queue(&s).await, prints(&s).await), before);
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 1);
    assert!(items(&s, &b.id).await.iter().all(|i| i.outcome.is_none()));
    // A first cell off the sheet is refused as well, and numbers nothing.
    discard(&s, &b.id).await.unwrap();
    for cell in [0, 66] {
        let r = create(&s, batch(FormatId::Dorso, cell, books(&ids)), 30).await;
        assert!(matches!(r, Err(BatchError::BadAnswer)));
    }
    assert!(db(&s, |c, l, _| lb::list(c, l)).await.unwrap().is_empty());
}

async fn discard(s: &Seeded, id: &str) -> Result<(), BatchError> {
    let id = id.to_string();
    db(s, move |c, l, _| lb::discard(c, l, &id)).await
}

#[tokio::test]
async fn discard_touches_neither_queue_nor_sheet() {
    let (s, _, ids) = shelf_with(2).await;
    set_sheet(&s, FormatId::Dorso, 9).await;
    let before = (queue(&s).await, prints(&s).await);
    let (b, _) = create(&s, batch(FormatId::Dorso, 9, books(&ids)), 10)
        .await
        .unwrap();
    discard(&s, &b.id).await.unwrap();
    assert!(db(&s, |c, l, _| lb::list(c, l)).await.unwrap().is_empty());
    assert_eq!(prints(&s).await, before.1);
    assert_eq!(queue(&s).await.books, before.0.books);
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 9);
    let left: i64 = db(&s, |c, _, _| {
        c.query_row("SELECT COUNT(*) FROM label_batch_items", [], |r| r.get(0))
            .unwrap()
    })
    .await;
    assert_eq!(left, 0);
    // An answered batch cannot be thrown away; an unknown one is not found.
    let (b, _) = create(&s, batch(FormatId::Dorso, 9, books(&ids)), 11)
        .await
        .unwrap();
    answer(&s, &b.id, no_answer(), 12).await.unwrap();
    assert!(matches!(
        discard(&s, &b.id).await,
        Err(BatchError::Answered)
    ));
    assert!(matches!(
        discard(&s, "nope").await,
        Err(BatchError::NotFound)
    ));
}

#[tokio::test]
async fn fifty_batches_are_kept() {
    let (s, _, ids) = shelf_with(1).await;
    let mut made = Vec::new();
    for i in 0..55 {
        let (b, _) = create(&s, batch(FormatId::Dorso, 1, books(&ids)), 100 + i)
            .await
            .unwrap();
        answer(&s, &b.id, no_answer(), 100 + i).await.unwrap();
        made.push(b.id);
    }
    let all = db(&s, |c, l, _| lb::list(c, l)).await.unwrap();
    assert_eq!(all.len(), 50);
    assert_eq!(all[0].id, made[54]);
    assert_eq!(all[49].id, made[5]);
    let left: i64 = db(&s, |c, _, _| {
        c.query_row("SELECT COUNT(*) FROM label_batch_items", [], |r| r.get(0))
            .unwrap()
    })
    .await;
    assert_eq!(left, 50);
}

#[tokio::test]
async fn another_library_sees_nothing() {
    let (s, _, ids) = shelf_with(2).await;
    let (other, _) = other_library(&s.state).await;
    let (b, _) = create(&s, batch(FormatId::Dorso, 5, books(&ids)), 10)
        .await
        .unwrap();
    let (o, bid) = (other.clone(), b.id.clone());
    s.state
        .db
        .run(move |c| {
            assert!(lb::list(c, &o)?.is_empty());
            assert!(matches!(lb::get(c, &o, &bid), Err(BatchError::NotFound)));
            assert!(matches!(lb::items(c, &o, &bid), Err(BatchError::NotFound)));
            assert!(matches!(
                lb::answer(c, &o, "x", &bid, &Answer::default(), 1),
                Err(BatchError::NotFound)
            ));
            assert!(matches!(
                lb::undo(c, &o, "x", &bid, 1),
                Err(BatchError::NotFound)
            ));
            assert!(matches!(
                lb::discard(c, &o, &bid),
                Err(BatchError::NotFound)
            ));
            assert!(lb::sheets(c, &o)?.iter().all(|x| x.next_cell == 1));
            Ok(())
        })
        .await
        .unwrap();
    // Our pending batch does not block theirs, and our books are unknown to them.
    let (o, books_of_ours) = (other.clone(), ids.clone());
    let r = s
        .state
        .db
        .run(move |c| {
            Ok(lb::create(
                c,
                &o,
                &c.query_row("SELECT id FROM users WHERE library_id = ?1", [&o], |r| {
                    r.get::<_, String>(0)
                })?,
                &batch(FormatId::Dorso, 1, books(&books_of_ours)),
                11,
            ))
        })
        .await
        .unwrap();
    assert!(matches!(r, Err(BatchError::Empty)));
    assert!(get(&s, &b.id).await.pending);
    assert_eq!(next_cell(&s, FormatId::Dorso).await, 1);
}

#[tokio::test]
async fn duplicates_are_printed_once() {
    let (s, _, ids) = shelf_with(2).await;
    let row = |n| NewItem::Row {
        label_code: 1,
        row: n,
    };
    let list = vec![
        NewItem::Book(ids[0].clone()),
        NewItem::Book("unknown".into()),
        NewItem::Book(ids[0].clone()),
        row(1),
        row(1),
        row(9),
        NewItem::Shelf { label_code: 1 },
        NewItem::Shelf { label_code: 1 },
        NewItem::Shelf { label_code: 77 },
        NewItem::Book(ids[1].clone()),
    ];
    let (b, skipped) = create(&s, batch(FormatId::Dorso, 1, list), 10)
        .await
        .unwrap();
    assert_eq!(skipped, 3);
    assert_eq!((b.count, b.books, b.rows, b.shelves), (4, 2, 1, 1));
    let its = items(&s, &b.id).await;
    assert_eq!(
        its.iter().map(|i| i.kind).collect::<Vec<_>>(),
        [
            ItemKind::Book,
            ItemKind::Row,
            ItemKind::Shelf,
            ItemKind::Book
        ]
    );
    assert_eq!(its[0].book_id.as_deref(), Some(ids[0].as_str()));
    assert_eq!(its[3].progressive, Some(2));
    // Nothing printable at all is refused.
    answer(&s, &b.id, no_answer(), 20).await.unwrap();
    let r = create(
        &s,
        batch(FormatId::Dorso, 1, vec![NewItem::Book("x".into())]),
        30,
    )
    .await;
    assert!(matches!(r, Err(BatchError::Empty)));
}

#[tokio::test]
async fn set_sheet_counts_every_write() {
    let (s, _, _) = shelf_with(0).await;
    let a = db(&s, |c, l, u| {
        lb::set_sheet(c, l, u, FormatId::Striscia, 12, true, 5).unwrap()
    })
    .await;
    assert_eq!((a.next_cell, a.updated_at), (12, Some(5)));
    assert_eq!(a.updated_by.as_deref(), Some("Ada"));
    // Only if unset: the existing row stays.
    let b = db(&s, |c, l, u| {
        lb::set_sheet(c, l, u, FormatId::Striscia, 30, true, 6).unwrap()
    })
    .await;
    assert_eq!((b.next_cell, b.updated_at), (12, Some(5)));
    let c = db(&s, |c, l, u| {
        lb::set_sheet(c, l, u, FormatId::Striscia, 30, false, 7).unwrap()
    })
    .await;
    assert_eq!(c.next_cell, 30);
    let order: Vec<FormatId> = db(&s, |c, l, _| lb::sheets(c, l))
        .await
        .unwrap()
        .iter()
        .map(|x| x.format)
        .collect();
    assert_eq!(
        order,
        [FormatId::Dorso, FormatId::Striscia, FormatId::Grande]
    );
    let off = db(&s, |c, l, u| {
        lb::set_sheet(c, l, u, FormatId::Grande, 45, false, 8).is_err()
    })
    .await;
    assert!(off);
}
