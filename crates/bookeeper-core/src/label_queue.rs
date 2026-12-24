//! The label queue: which books and shelf rows still need a printed label, what was
//! printed for each, and the inventory numbers the labels carry.
use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    New,
    Moved,
    Current,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueLocation {
    pub shelf_id: String,
    pub shelf_name: String,
    pub room_name: Option<String>,
    pub label_code: i64,
    /// Row, counted from 1.
    pub row: i64,
    /// Slot, counted from 1.
    pub slot: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Printed {
    pub label_code: Option<i64>,
    pub row: Option<i64>,
    pub printed_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueBook {
    pub book_id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub progressive_number: Option<i64>,
    pub location: Option<QueueLocation>,
    pub printed: Option<Printed>,
    pub reason: Reason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueRow {
    pub shelf_id: String,
    pub shelf_name: String,
    pub room_name: Option<String>,
    pub label_code: i64,
    pub row: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    pub books: Vec<QueueBook>,
    pub rows: Vec<QueueRow>,
    pub last_printed_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueCount {
    pub books: i64,
    pub rows: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedRow {
    pub shelf_id: String,
    pub shelf_name: String,
    pub room_name: Option<String>,
    pub label_code: i64,
    pub row: i64,
    pub book_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedShelf {
    pub shelf_id: String,
    pub shelf_name: String,
    pub room_name: Option<String>,
    pub label_code: i64,
    pub rows: i64,
    pub book_count: i64,
}

/// Columns shared by every book query; `reason` is 0 new, 1 moved, 2 current.
const BOOK_SELECT: &str = "SELECT b.id, b.title, b.authors_json, b.progressive_number, \
     sb.shelf_id, s.name, r.name, s.label_code, sb.row_index + 1, sb.slot_index + 1, \
     p.book_id, p.label_code, p.shelf_row, p.printed_at, \
     CASE WHEN p.book_id IS NULL THEN 0 \
          WHEN p.label_code IS NOT s.label_code OR p.shelf_row IS NOT sb.row_index + 1 THEN 1 \
          ELSE 2 END \
     FROM books b \
     LEFT JOIN shelf_books sb ON sb.book_id = b.id \
     LEFT JOIN shelves s ON s.id = sb.shelf_id \
     LEFT JOIN rooms r ON r.id = s.room_id \
     LEFT JOIN book_label_prints p ON p.book_id = b.id \
     WHERE b.library_id = ?1";

/// Books that are not in the label queue because they have no spine.
const PAPER_ONLY: &str = "COALESCE(b.format, '') NOT IN ('ebook', 'audiobook')";

const BOOK_ORDER: &str = "ORDER BY s.label_code IS NULL, s.label_code, sb.row_index, \
     sb.slot_index, ulower(b.title), b.id";

fn queue_book(r: &Row<'_>) -> rusqlite::Result<QueueBook> {
    let authors_json: String = r.get(2)?;
    let authors = serde_json::from_str(&authors_json).unwrap_or_default();
    let location = match r.get::<_, Option<String>>(4)? {
        Some(shelf_id) => Some(QueueLocation {
            shelf_id,
            shelf_name: r.get(5)?,
            room_name: r.get(6)?,
            label_code: r.get(7)?,
            row: r.get(8)?,
            slot: r.get(9)?,
        }),
        None => None,
    };
    let printed = match r.get::<_, Option<String>>(10)? {
        Some(_) => Some(Printed {
            label_code: r.get(11)?,
            row: r.get(12)?,
            printed_at: r.get(13)?,
        }),
        None => None,
    };
    let reason = match r.get::<_, i64>(14)? {
        0 => Reason::New,
        1 => Reason::Moved,
        _ => Reason::Current,
    };
    Ok(QueueBook {
        book_id: r.get(0)?,
        title: r.get(1)?,
        authors,
        progressive_number: r.get(3)?,
        location,
        printed,
        reason,
    })
}

fn queue_books(conn: &Connection, library_id: &str) -> rusqlite::Result<Vec<QueueBook>> {
    let sql = format!(
        "{BOOK_SELECT} AND {PAPER_ONLY} AND NOT (p.book_id IS NOT NULL \
         AND p.label_code IS s.label_code AND p.shelf_row IS sb.row_index + 1) {BOOK_ORDER}"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([library_id], queue_book)?;
    rows.collect()
}

fn queue_rows(conn: &Connection, library_id: &str) -> rusqlite::Result<Vec<QueueRow>> {
    let printed: HashSet<(String, i64)> = {
        let mut stmt = conn.prepare(
            "SELECT p.shelf_id, p.shelf_row FROM row_label_prints p \
             JOIN shelves s ON s.id = p.shelf_id WHERE s.library_id = ?1",
        )?;
        let rows = stmt.query_map([library_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let mut stmt = conn.prepare(
        "SELECT s.id, s.name, r.name, s.label_code, s.rows FROM shelves s \
         LEFT JOIN rooms r ON r.id = s.room_id WHERE s.library_id = ?1 ORDER BY s.label_code",
    )?;
    let shelves = stmt.query_map([library_id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, i64>(4)?,
        ))
    })?;
    let mut out = Vec::new();
    for shelf in shelves {
        let (shelf_id, shelf_name, room_name, label_code, rows) = shelf?;
        for row in 1..=rows {
            if printed.contains(&(shelf_id.clone(), row)) {
                continue;
            }
            out.push(QueueRow {
                shelf_id: shelf_id.clone(),
                shelf_name: shelf_name.clone(),
                room_name: room_name.clone(),
                label_code,
                row,
            });
        }
    }
    Ok(out)
}

fn last_printed_at(conn: &Connection, library_id: &str) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT MAX(t) FROM (\
           SELECT MAX(p.printed_at) AS t FROM book_label_prints p \
             JOIN books b ON b.id = p.book_id WHERE b.library_id = ?1 \
           UNION ALL \
           SELECT MAX(p.printed_at) FROM row_label_prints p \
             JOIN shelves s ON s.id = p.shelf_id WHERE s.library_id = ?1)",
        [library_id],
        |r| r.get(0),
    )
}

/// Everything that still needs a label: new and moved books, and unprinted shelf rows.
pub fn queue(conn: &Connection, library_id: &str) -> rusqlite::Result<Queue> {
    Ok(Queue {
        books: queue_books(conn, library_id)?,
        rows: queue_rows(conn, library_id)?,
        last_printed_at: last_printed_at(conn, library_id)?,
    })
}

pub fn queue_count(conn: &Connection, library_id: &str) -> rusqlite::Result<QueueCount> {
    let q = queue(conn, library_id)?;
    Ok(QueueCount {
        books: q.books.len() as i64,
        rows: q.rows.len() as i64,
    })
}

/// The given books in the given order; unknown ids and ids of other libraries are dropped.
pub fn books_for_labels(
    conn: &Connection,
    library_id: &str,
    book_ids: &[String],
) -> rusqlite::Result<Vec<QueueBook>> {
    let mut stmt = conn.prepare(&format!("{BOOK_SELECT} AND b.id = ?2"))?;
    let mut out = Vec::new();
    for id in book_ids {
        if let Some(book) = stmt
            .query_row(params![library_id, id], queue_book)
            .optional()?
        {
            out.push(book);
        }
    }
    Ok(out)
}

/// Gives a number to the books that have none, in list order, starting after the
/// library's highest. With `save` the numbers are written in one transaction.
pub fn number_books(
    conn: &Connection,
    library_id: &str,
    book_ids: &[String],
    save: bool,
) -> rusqlite::Result<Vec<(String, i64)>> {
    let tx = conn.unchecked_transaction()?;
    let out = number_books_in(&tx, library_id, book_ids, save)?;
    if save {
        tx.commit()?;
    }
    Ok(out)
}

/// The work of [`number_books`] inside a transaction the caller owns and commits.
pub(crate) fn number_books_in(
    tx: &Connection,
    library_id: &str,
    book_ids: &[String],
    save: bool,
) -> rusqlite::Result<Vec<(String, i64)>> {
    let mut next: i64 = tx.query_row(
        "SELECT COALESCE(MAX(progressive_number), 0) + 1 FROM books WHERE library_id = ?1",
        [library_id],
        |r| r.get(0),
    )?;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for id in book_ids {
        if !seen.insert(id.as_str()) {
            continue;
        }
        let unnumbered: Option<bool> = tx
            .query_row(
                "SELECT progressive_number IS NULL FROM books WHERE id = ?1 AND library_id = ?2",
                params![id, library_id],
                |r| r.get(0),
            )
            .optional()?;
        if unnumbered == Some(true) {
            out.push((id.clone(), next));
            next += 1;
        }
    }
    if save {
        for (id, n) in &out {
            tx.execute(
                "UPDATE books SET progressive_number = ?1 WHERE id = ?2",
                params![n, id],
            )?;
        }
    }
    Ok(out)
}

/// Records what was printed: for books the placement of now, for rows the shelf found
/// by its label code. Unknown books, shelves and rows beyond `rows` are skipped.
pub fn record_printed(
    conn: &Connection,
    library_id: &str,
    book_ids: &[String],
    rows: &[(i64, i64)],
    now: i64,
) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    for id in book_ids {
        tx.execute(
            "INSERT OR REPLACE INTO book_label_prints (book_id, label_code, shelf_row, printed_at) \
             SELECT b.id, s.label_code, sb.row_index + 1, ?3 FROM books b \
             LEFT JOIN shelf_books sb ON sb.book_id = b.id \
             LEFT JOIN shelves s ON s.id = sb.shelf_id \
             WHERE b.id = ?1 AND b.library_id = ?2",
            params![id, library_id, now],
        )?;
    }
    for (label_code, row) in rows {
        tx.execute(
            "INSERT OR REPLACE INTO row_label_prints (shelf_id, shelf_row, printed_at) \
             SELECT s.id, ?3, ?4 FROM shelves s \
             WHERE s.library_id = ?1 AND s.label_code = ?2 AND ?3 BETWEEN 1 AND s.rows",
            params![library_id, label_code, row, now],
        )?;
    }
    tx.commit()
}

/// The book with this inventory number: (id, title).
pub fn resolve_book(
    conn: &Connection,
    library_id: &str,
    progressive: i64,
) -> rusqlite::Result<Option<(String, String)>> {
    conn.query_row(
        "SELECT id, title FROM books WHERE library_id = ?1 AND progressive_number = ?2",
        params![library_id, progressive],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

/// The shelf row with this label code, with the number of books on it.
pub fn resolve_row(
    conn: &Connection,
    library_id: &str,
    label_code: i64,
    row: i64,
) -> rusqlite::Result<Option<ResolvedRow>> {
    conn.query_row(
        "SELECT s.id, s.name, r.name, s.label_code, \
           (SELECT COUNT(*) FROM shelf_books sb WHERE sb.shelf_id = s.id AND sb.row_index = ?3 - 1) \
         FROM shelves s LEFT JOIN rooms r ON r.id = s.room_id \
         WHERE s.library_id = ?1 AND s.label_code = ?2 AND ?3 BETWEEN 1 AND s.rows",
        params![library_id, label_code, row],
        |r| {
            Ok(ResolvedRow {
                shelf_id: r.get(0)?,
                shelf_name: r.get(1)?,
                room_name: r.get(2)?,
                label_code: r.get(3)?,
                row,
                book_count: r.get(4)?,
            })
        },
    )
    .optional()
}

/// The shelf with this label code, with its rows and the number of books on it.
pub fn resolve_shelf(
    conn: &Connection,
    library_id: &str,
    label_code: i64,
) -> rusqlite::Result<Option<ResolvedShelf>> {
    conn.query_row(
        "SELECT s.id, s.name, r.name, s.label_code, s.rows, \
           (SELECT COUNT(*) FROM shelf_books sb WHERE sb.shelf_id = s.id) \
         FROM shelves s LEFT JOIN rooms r ON r.id = s.room_id \
         WHERE s.library_id = ?1 AND s.label_code = ?2",
        params![library_id, label_code],
        |r| {
            Ok(ResolvedShelf {
                shelf_id: r.get(0)?,
                shelf_name: r.get(1)?,
                room_name: r.get(2)?,
                label_code: r.get(3)?,
                rows: r.get(4)?,
                book_count: r.get(5)?,
            })
        },
    )
    .optional()
}
