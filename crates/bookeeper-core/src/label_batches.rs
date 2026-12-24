//! Label batches: every PDF created, with what is printed in it, and the started sheet
//! (the next free cell, one per format and library).
//!
//! A batch waits (`pending`) until somebody says what came out; then it is `answered`
//! and the answer is written to the printed registrations and to the sheet. Only the
//! latest batch can be taken back.
use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::label_queue::number_books_in;
use crate::labels::{sheet_format, FormatId, Lang};

/// Batches kept for each library.
const KEEP: i64 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    pub format: FormatId,
    pub next_cell: u32,
    pub updated_at: Option<i64>,
    /// The name of the user.
    pub updated_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewItem {
    Book(String),
    Row { label_code: i64, row: i64 },
    Shelf { label_code: i64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBatch {
    pub format: FormatId,
    pub first_cell: u32,
    pub outlines: bool,
    pub lang: Lang,
    pub items: Vec<NewItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Good,
    Redo,
    NotOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Book,
    Row,
    Shelf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchItem {
    pub pos: i64,
    pub page: u32,
    pub cell: u32,
    pub kind: ItemKind,
    pub book_id: Option<String>,
    pub shelf_id: Option<String>,
    pub progressive: Option<i64>,
    pub title: Option<String>,
    pub label_code: Option<i64>,
    pub shelf_row: Option<i64>,
    pub shelf_name: Option<String>,
    pub room_name: Option<String>,
    pub outcome: Option<Outcome>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Batch {
    pub id: String,
    pub created_at: i64,
    pub created_by: Option<String>,
    pub format: FormatId,
    pub first_cell: u32,
    pub outlines: bool,
    pub lang: Lang,
    pub count: i64,
    pub books: i64,
    pub rows: i64,
    pub shelves: i64,
    pub sheets: u32,
    pub last_cell: u32,
    pub pending: bool,
    pub answered_at: Option<i64>,
    pub answered_by: Option<String>,
    pub good: i64,
    pub redo: i64,
    pub not_out: i64,
    pub can_undo: bool,
    pub shelf_name: Option<String>,
}

/// Positions of the labels that came out badly, pages that did not come out.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Answer {
    pub redo: Vec<i64>,
    pub not_out: Vec<u32>,
}

#[derive(Debug, thiserror::Error)]
pub enum BatchError {
    /// Another batch of the library is still waiting for its answer.
    #[error("a batch is waiting for its answer")]
    Pending,
    #[error("the batch has been answered already")]
    Answered,
    #[error("only the latest batch can be taken back")]
    NotLast,
    #[error("no such batch")]
    NotFound,
    #[error("nothing to print")]
    Empty,
    /// A position, a page or a first cell that does not exist.
    #[error("bad position, page or cell")]
    BadAnswer,
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
}

fn format_str(f: FormatId) -> &'static str {
    match f {
        FormatId::Dorso => "dorso",
        FormatId::Striscia => "striscia",
        FormatId::Grande => "grande",
    }
}

fn format_of(s: &str) -> rusqlite::Result<FormatId> {
    match s {
        "dorso" => Ok(FormatId::Dorso),
        "striscia" => Ok(FormatId::Striscia),
        "grande" => Ok(FormatId::Grande),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}

fn lang_str(l: Lang) -> &'static str {
    match l {
        Lang::It => "it",
        Lang::En => "en",
    }
}

fn lang_of(s: &str) -> rusqlite::Result<Lang> {
    match s {
        "it" => Ok(Lang::It),
        "en" => Ok(Lang::En),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}

fn cells_of(f: FormatId) -> u32 {
    sheet_format(f).cells()
}

/// (page, cell) of the i-th label: the first page starts at `first_cell`, the next ones at 1.
fn slot(i: i64, first_cell: u32, cells: u32) -> (u32, u32) {
    let i = i as u32;
    let first_page = cells - first_cell + 1;
    if i < first_page {
        (0, first_cell + i)
    } else {
        let j = i - first_page;
        (1 + j / cells, 1 + j % cells)
    }
}

fn immediate(conn: &Connection) -> rusqlite::Result<Transaction<'_>> {
    Transaction::new_unchecked(conn, TransactionBehavior::Immediate)
}

// ------------------------------------------------------------------ the sheet

fn sheet_row(conn: &Connection, library_id: &str, format: FormatId) -> rusqlite::Result<Sheet> {
    let found = conn
        .query_row(
            "SELECT s.next_cell, s.updated_at, u.display_name FROM label_sheets s \
             LEFT JOIN users u ON u.id = s.updated_by \
             WHERE s.library_id = ?1 AND s.format = ?2",
            params![library_id, format_str(format)],
            |r| Ok((r.get::<_, u32>(0)?, r.get::<_, i64>(1)?, r.get(2)?)),
        )
        .optional()?;
    Ok(match found {
        Some((next_cell, at, by)) => Sheet {
            format,
            next_cell,
            updated_at: Some(at),
            updated_by: by,
        },
        None => Sheet {
            format,
            next_cell: 1,
            updated_at: None,
            updated_by: None,
        },
    })
}

/// The three sheets of a library, in the order dorso, striscia, grande.
pub fn sheets(conn: &Connection, library_id: &str) -> rusqlite::Result<Vec<Sheet>> {
    [FormatId::Dorso, FormatId::Striscia, FormatId::Grande]
        .into_iter()
        .map(|f| sheet_row(conn, library_id, f))
        .collect()
}

/// The sheet's revision; 0 when it has no row.
fn sheet_rev(conn: &Connection, library_id: &str, format: FormatId) -> rusqlite::Result<i64> {
    Ok(conn
        .query_row(
            "SELECT rev FROM label_sheets WHERE library_id = ?1 AND format = ?2",
            params![library_id, format_str(format)],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

/// Writes the next free cell; the revision grows at every write. With `only_if_unset`
/// a row that exists is left alone and returned.
pub fn set_sheet(
    conn: &Connection,
    library_id: &str,
    user_id: &str,
    format: FormatId,
    next_cell: u32,
    only_if_unset: bool,
    now: i64,
) -> rusqlite::Result<Sheet> {
    if next_cell < 1 || next_cell > cells_of(format) {
        return Err(rusqlite::Error::ToSqlConversionFailure(
            "the cell is not on the sheet".into(),
        ));
    }
    let tx = immediate(conn)?;
    write_sheet(
        &tx,
        library_id,
        Some(user_id),
        format,
        next_cell,
        only_if_unset,
        now,
    )?;
    let sheet = sheet_row(&tx, library_id, format)?;
    tx.commit()?;
    Ok(sheet)
}

fn write_sheet(
    conn: &Connection,
    library_id: &str,
    user_id: Option<&str>,
    format: FormatId,
    next_cell: u32,
    only_if_unset: bool,
    now: i64,
) -> rusqlite::Result<()> {
    if only_if_unset && sheet_rev(conn, library_id, format)? > 0 {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO label_sheets (library_id, format, next_cell, rev, updated_at, updated_by) \
         VALUES (?1, ?2, ?3, 1, ?4, ?5) \
         ON CONFLICT (library_id, format) DO UPDATE SET next_cell = excluded.next_cell, \
           rev = label_sheets.rev + 1, updated_at = excluded.updated_at, \
           updated_by = excluded.updated_by",
        params![library_id, format_str(format), next_cell, now, user_id],
    )?;
    Ok(())
}

// ------------------------------------------------------------------ reading batches

const BATCH_SELECT: &str = "SELECT b.id, b.created_at, cu.display_name, b.format, b.first_cell, \
    b.outlines, b.lang, b.status, b.answered_at, au.display_name, \
    (SELECT COUNT(*) FROM label_batch_items i WHERE i.batch_id = b.id), \
    (SELECT COUNT(*) FROM label_batch_items i WHERE i.batch_id = b.id AND i.kind = 'book'), \
    (SELECT COUNT(*) FROM label_batch_items i WHERE i.batch_id = b.id AND i.kind = 'row'), \
    (SELECT COUNT(*) FROM label_batch_items i WHERE i.batch_id = b.id AND i.kind = 'shelf'), \
    (SELECT COUNT(*) FROM label_batch_items i WHERE i.batch_id = b.id AND i.outcome = 'good'), \
    (SELECT COUNT(*) FROM label_batch_items i WHERE i.batch_id = b.id AND i.outcome = 'redo'), \
    (SELECT COUNT(*) FROM label_batch_items i WHERE i.batch_id = b.id AND i.outcome = 'not_out'), \
    (SELECT CASE WHEN COUNT(*) = COUNT(i.shelf_name) \
        AND COUNT(DISTINCT COALESCE(i.shelf_id, '') || '|' || i.shelf_name) = 1 \
        THEN MIN(i.shelf_name) END FROM label_batch_items i WHERE i.batch_id = b.id) \
    FROM label_batches b \
    LEFT JOIN users cu ON cu.id = b.created_by \
    LEFT JOIN users au ON au.id = b.answered_by \
    WHERE b.library_id = ?1 \
    ORDER BY b.created_at DESC, b.rowid DESC";

fn read_batches(conn: &Connection, library_id: &str) -> rusqlite::Result<Vec<Batch>> {
    let mut stmt = conn.prepare(BATCH_SELECT)?;
    let mut rows = stmt.query([library_id])?;
    let mut out: Vec<Batch> = Vec::new();
    while let Some(r) = rows.next()? {
        let format = format_of(&r.get::<_, String>(3)?)?;
        let first_cell: u32 = r.get(4)?;
        let count: i64 = r.get(10)?;
        let (page, last_cell) = if count > 0 {
            slot(count - 1, first_cell, cells_of(format))
        } else {
            (0, first_cell)
        };
        let pending = r.get::<_, String>(7)? == "pending";
        // Rows come newest first: only the first one can be taken back.
        let can_undo = !pending && out.is_empty();
        out.push(Batch {
            id: r.get(0)?,
            created_at: r.get(1)?,
            created_by: r.get(2)?,
            format,
            first_cell,
            outlines: r.get::<_, i64>(5)? != 0,
            lang: lang_of(&r.get::<_, String>(6)?)?,
            count,
            books: r.get(11)?,
            rows: r.get(12)?,
            shelves: r.get(13)?,
            sheets: page + 1,
            last_cell,
            pending,
            answered_at: r.get(8)?,
            answered_by: r.get(9)?,
            good: r.get(14)?,
            redo: r.get(15)?,
            not_out: r.get(16)?,
            can_undo,
            shelf_name: r.get(17)?,
        });
    }
    Ok(out)
}

/// The batches of a library, the most recent first.
pub fn list(conn: &Connection, library_id: &str) -> rusqlite::Result<Vec<Batch>> {
    read_batches(conn, library_id)
}

pub fn get(conn: &Connection, library_id: &str, id: &str) -> Result<Batch, BatchError> {
    read_batches(conn, library_id)?
        .into_iter()
        .find(|b| b.id == id)
        .ok_or(BatchError::NotFound)
}

/// What is printed in a batch, in printing order.
pub fn items(conn: &Connection, library_id: &str, id: &str) -> Result<Vec<BatchItem>, BatchError> {
    let batch = get(conn, library_id, id)?;
    let cells = cells_of(batch.format);
    let mut stmt = conn.prepare(
        "SELECT pos, kind, book_id, shelf_id, progressive, title, label_code, shelf_row, \
           shelf_name, room_name, outcome FROM label_batch_items WHERE batch_id = ?1 ORDER BY pos",
    )?;
    let rows = stmt.query_map([id], |r| {
        let pos: i64 = r.get(0)?;
        let (page, cell) = slot(pos, batch.first_cell, cells);
        let kind = match r.get::<_, String>(1)?.as_str() {
            "book" => ItemKind::Book,
            "row" => ItemKind::Row,
            _ => ItemKind::Shelf,
        };
        let outcome = r.get::<_, Option<String>>(10)?.map(|o| match o.as_str() {
            "good" => Outcome::Good,
            "redo" => Outcome::Redo,
            _ => Outcome::NotOut,
        });
        Ok(BatchItem {
            pos,
            page,
            cell,
            kind,
            book_id: r.get(2)?,
            shelf_id: r.get(3)?,
            progressive: r.get(4)?,
            title: r.get(5)?,
            label_code: r.get(6)?,
            shelf_row: r.get(7)?,
            shelf_name: r.get(8)?,
            room_name: r.get(9)?,
            outcome,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

// ------------------------------------------------------------------ creating

#[derive(Default)]
struct Snap {
    kind: &'static str,
    book_id: Option<String>,
    shelf_id: Option<String>,
    progressive: Option<i64>,
    title: Option<String>,
    label_code: Option<i64>,
    shelf_row: Option<i64>,
    shelf_name: Option<String>,
    room_name: Option<String>,
}

fn snap_book(conn: &Connection, library_id: &str, id: &str) -> rusqlite::Result<Option<Snap>> {
    conn.query_row(
        "SELECT b.id, b.title, b.progressive_number, s.id, s.label_code, sb.row_index + 1, \
           s.name, r.name FROM books b \
         LEFT JOIN shelf_books sb ON sb.book_id = b.id \
         LEFT JOIN shelves s ON s.id = sb.shelf_id \
         LEFT JOIN rooms r ON r.id = s.room_id \
         WHERE b.id = ?1 AND b.library_id = ?2",
        params![id, library_id],
        |r| {
            Ok(Snap {
                kind: "book",
                book_id: r.get(0)?,
                title: r.get(1)?,
                progressive: r.get(2)?,
                shelf_id: r.get(3)?,
                label_code: r.get(4)?,
                shelf_row: r.get(5)?,
                shelf_name: r.get(6)?,
                room_name: r.get(7)?,
            })
        },
    )
    .optional()
}

/// A shelf by its label code; with `row` the row must exist.
fn snap_shelf(
    conn: &Connection,
    library_id: &str,
    label_code: i64,
    row: Option<i64>,
) -> rusqlite::Result<Option<Snap>> {
    let shelf = conn
        .query_row(
            "SELECT s.id, s.name, r.name, s.rows FROM shelves s \
             LEFT JOIN rooms r ON r.id = s.room_id \
             WHERE s.library_id = ?1 AND s.label_code = ?2",
            params![library_id, label_code],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            },
        )
        .optional()?;
    Ok(match shelf {
        Some((id, name, room, rows)) if row.is_none_or(|n| (1..=rows).contains(&n)) => Some(Snap {
            kind: if row.is_some() { "row" } else { "shelf" },
            shelf_id: Some(id),
            label_code: Some(label_code),
            shelf_row: row,
            shelf_name: Some(name),
            room_name: room,
            ..Snap::default()
        }),
        _ => None,
    })
}

/// Creates a batch waiting for its answer. Books without a number get one, in the same
/// transaction. Duplicates are printed once; unknown things are skipped and counted.
/// The sheet is not touched.
pub fn create(
    conn: &Connection,
    library_id: &str,
    user_id: &str,
    new: &NewBatch,
    now: i64,
) -> Result<(Batch, usize), BatchError> {
    if new.first_cell < 1 || new.first_cell > cells_of(new.format) {
        return Err(BatchError::BadAnswer);
    }
    let tx = immediate(conn)?;
    if has_pending(&tx, library_id)? {
        return Err(BatchError::Pending);
    }
    let book_ids: Vec<String> = new
        .items
        .iter()
        .filter_map(|i| match i {
            NewItem::Book(id) => Some(id.clone()),
            _ => None,
        })
        .collect();
    number_books_in(&tx, library_id, &book_ids, true)?;

    let mut snaps: Vec<Snap> = Vec::new();
    let mut seen: HashSet<(&'static str, String, i64)> = HashSet::new();
    let mut skipped = 0;
    for item in &new.items {
        let snap = match item {
            NewItem::Book(id) => snap_book(&tx, library_id, id)?,
            NewItem::Row { label_code, row } => {
                snap_shelf(&tx, library_id, *label_code, Some(*row))?
            }
            NewItem::Shelf { label_code } => snap_shelf(&tx, library_id, *label_code, None)?,
        };
        let Some(snap) = snap else {
            skipped += 1;
            continue;
        };
        let key = (
            snap.kind,
            snap.book_id
                .clone()
                .or_else(|| snap.shelf_id.clone())
                .unwrap_or_default(),
            snap.shelf_row.unwrap_or(0),
        );
        if seen.insert(key) {
            snaps.push(snap);
        }
    }
    if snaps.is_empty() {
        return Err(BatchError::Empty);
    }

    let id = uuid::Uuid::now_v7().to_string();
    let rev = sheet_rev(&tx, library_id, new.format)?;
    tx.execute(
        "INSERT INTO label_batches (id, library_id, created_at, created_by, format, first_cell, \
           outlines, lang, status, sheet_rev) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending', ?9)",
        params![
            id,
            library_id,
            now,
            user_id,
            format_str(new.format),
            new.first_cell,
            new.outlines,
            lang_str(new.lang),
            rev
        ],
    )
    .map_err(pending_or_db)?;
    {
        let mut ins = tx.prepare(
            "INSERT INTO label_batch_items (batch_id, pos, kind, book_id, shelf_id, progressive, \
               title, label_code, shelf_row, shelf_name, room_name) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )?;
        for (pos, s) in snaps.iter().enumerate() {
            ins.execute(params![
                id,
                pos as i64,
                s.kind,
                s.book_id,
                s.shelf_id,
                s.progressive,
                s.title,
                s.label_code,
                s.shelf_row,
                s.shelf_name,
                s.room_name
            ])?;
        }
    }
    // Only the most recent batches are kept.
    tx.execute(
        "DELETE FROM label_batch_items WHERE batch_id IN (SELECT id FROM label_batches \
           WHERE library_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT -1 OFFSET ?2)",
        params![library_id, KEEP],
    )?;
    tx.execute(
        "DELETE FROM label_batches WHERE id IN (SELECT id FROM label_batches \
           WHERE library_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT -1 OFFSET ?2)",
        params![library_id, KEEP],
    )?;
    tx.commit()?;
    Ok((get(conn, library_id, &id)?, skipped))
}

fn has_pending(conn: &Connection, library_id: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM label_batches WHERE library_id = ?1 AND status = 'pending')",
        [library_id],
        |r| r.get(0),
    )
}

fn pending_or_db(e: rusqlite::Error) -> BatchError {
    match &e {
        rusqlite::Error::SqliteFailure(f, _)
            if f.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            BatchError::Pending
        }
        _ => BatchError::Db(e),
    }
}

// ------------------------------------------------------------------ answering

struct Row {
    pos: i64,
    kind: String,
    book_id: Option<String>,
    shelf_id: Option<String>,
    label_code: Option<i64>,
    shelf_row: Option<i64>,
    outcome: Option<String>,
    had_print: Option<i64>,
    prev_code: Option<i64>,
    prev_row: Option<i64>,
    prev_at: Option<i64>,
}

fn raw_items(conn: &Connection, id: &str) -> rusqlite::Result<Vec<Row>> {
    let mut stmt = conn.prepare(
        "SELECT pos, kind, book_id, shelf_id, label_code, shelf_row, outcome, had_print, \
           prev_code, prev_row, prev_at FROM label_batch_items WHERE batch_id = ?1 ORDER BY pos",
    )?;
    let rows = stmt.query_map([id], |r| {
        Ok(Row {
            pos: r.get(0)?,
            kind: r.get(1)?,
            book_id: r.get(2)?,
            shelf_id: r.get(3)?,
            label_code: r.get(4)?,
            shelf_row: r.get(5)?,
            outcome: r.get(6)?,
            had_print: r.get(7)?,
            prev_code: r.get(8)?,
            prev_row: r.get(9)?,
            prev_at: r.get(10)?,
        })
    })?;
    rows.collect()
}

/// A row of a shelf that still exists: its number of rows must reach `row`.
fn row_exists(
    conn: &Connection,
    library_id: &str,
    shelf_id: &str,
    row: i64,
) -> rusqlite::Result<bool> {
    let rows: Option<i64> = conn
        .query_row(
            "SELECT rows FROM shelves WHERE id = ?1 AND library_id = ?2",
            params![shelf_id, library_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(rows.is_some_and(|n| (1..=n).contains(&row)))
}

/// Writes what the answer says to the registrations. Returns the item's saved
/// previous state: (had_print, prev_code, prev_row, prev_at).
type Prev = (Option<i64>, Option<i64>, Option<i64>, Option<i64>);

fn apply_item(
    tx: &Connection,
    library_id: &str,
    item: &Row,
    outcome: Outcome,
    now: i64,
) -> rusqlite::Result<Prev> {
    match item.kind.as_str() {
        "book" => {
            let Some(book) = item.book_id.as_deref() else {
                return Ok((None, None, None, None));
            };
            let old: Option<(Option<i64>, Option<i64>, i64)> = tx
                .query_row(
                    "SELECT label_code, shelf_row, printed_at FROM book_label_prints WHERE book_id = ?1",
                    [book],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            match outcome {
                Outcome::Good => {
                    tx.execute(
                        "INSERT OR REPLACE INTO book_label_prints (book_id, label_code, shelf_row, printed_at) \
                         VALUES (?1, ?2, ?3, ?4)",
                        params![book, item.label_code, item.shelf_row, now],
                    )?;
                }
                Outcome::Redo => {
                    if let Some((code, row, _)) = old {
                        let today: Option<(Option<i64>, Option<i64>)> = tx
                            .query_row(
                                "SELECT s.label_code, sb.row_index + 1 FROM books b \
                                 LEFT JOIN shelf_books sb ON sb.book_id = b.id \
                                 LEFT JOIN shelves s ON s.id = sb.shelf_id WHERE b.id = ?1",
                                [book],
                                |r| Ok((r.get(0)?, r.get(1)?)),
                            )
                            .optional()?;
                        if today == Some((code, row)) {
                            tx.execute("DELETE FROM book_label_prints WHERE book_id = ?1", [book])?;
                        }
                    }
                }
                Outcome::NotOut => {}
            }
            Ok(match old {
                Some((code, row, at)) => (Some(1), code, row, Some(at)),
                None => (Some(0), None, None, None),
            })
        }
        "row" => {
            let (Some(shelf), Some(row)) = (item.shelf_id.as_deref(), item.shelf_row) else {
                return Ok((None, None, None, None));
            };
            if !row_exists(tx, library_id, shelf, row)? {
                return Ok((None, None, None, None));
            }
            let old: Option<i64> = tx
                .query_row(
                    "SELECT printed_at FROM row_label_prints WHERE shelf_id = ?1 AND shelf_row = ?2",
                    params![shelf, row],
                    |r| r.get(0),
                )
                .optional()?;
            match outcome {
                Outcome::Good => {
                    tx.execute(
                        "INSERT OR REPLACE INTO row_label_prints (shelf_id, shelf_row, printed_at) \
                         VALUES (?1, ?2, ?3)",
                        params![shelf, row, now],
                    )?;
                }
                Outcome::Redo => {
                    tx.execute(
                        "DELETE FROM row_label_prints WHERE shelf_id = ?1 AND shelf_row = ?2",
                        params![shelf, row],
                    )?;
                }
                Outcome::NotOut => {}
            }
            Ok((Some(i64::from(old.is_some())), None, None, old))
        }
        _ => Ok((None, None, None, None)),
    }
}

/// A batch with what only a writer needs: status, sheet revision, undo cell and revision.
type Loaded = (Batch, String, i64, Option<i64>, Option<i64>);

fn load_for_write(tx: &Connection, library_id: &str, id: &str) -> Result<Loaded, BatchError> {
    let batch = get(tx, library_id, id)?;
    let (status, sheet_rev, undo_cell, undo_rev) = tx.query_row(
        "SELECT status, sheet_rev, undo_cell, undo_rev FROM label_batches WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    Ok((batch, status, sheet_rev, undo_cell, undo_rev))
}

/// Says what came out. `redo` are positions, `not_out` are pages (from 0).
pub fn answer(
    conn: &Connection,
    library_id: &str,
    user_id: &str,
    id: &str,
    answer: &Answer,
    now: i64,
) -> Result<Batch, BatchError> {
    let tx = immediate(conn)?;
    let (batch, status, sheet_rev_then, _, _) = load_for_write(&tx, library_id, id)?;
    if status != "pending" {
        return Err(BatchError::Answered);
    }
    if answer.redo.iter().any(|p| *p < 0 || *p >= batch.count)
        || answer.not_out.iter().any(|p| *p >= batch.sheets)
    {
        return Err(BatchError::BadAnswer);
    }
    let cells = cells_of(batch.format);
    let redo: HashSet<i64> = answer.redo.iter().copied().collect();
    let not_out: HashSet<u32> = answer.not_out.iter().copied().collect();

    for item in raw_items(&tx, id)? {
        let page = slot(item.pos, batch.first_cell, cells).0;
        let outcome = if not_out.contains(&page) {
            Outcome::NotOut
        } else if redo.contains(&item.pos) {
            Outcome::Redo
        } else {
            Outcome::Good
        };
        let (had, code, row, at) = apply_item(&tx, library_id, &item, outcome, now)?;
        tx.execute(
            "UPDATE label_batch_items SET outcome = ?3, had_print = ?4, prev_code = ?5, \
               prev_row = ?6, prev_at = ?7 WHERE batch_id = ?1 AND pos = ?2",
            params![
                id,
                item.pos,
                match outcome {
                    Outcome::Good => "good",
                    Outcome::Redo => "redo",
                    Outcome::NotOut => "not_out",
                },
                had,
                code,
                row,
                at
            ],
        )?;
    }

    // The sheet moves after the last page that came out, if nobody touched it meanwhile.
    let mut undo = (None, None);
    let last_out = (0..batch.sheets).rev().find(|p| !not_out.contains(p));
    if let Some(page) = last_out {
        if sheet_rev(&tx, library_id, batch.format)? == sheet_rev_then {
            let last_used = if page + 1 == batch.sheets {
                batch.last_cell
            } else {
                cells
            };
            let next = if last_used >= cells { 1 } else { last_used + 1 };
            let before = sheet_row(&tx, library_id, batch.format)?;
            write_sheet(
                &tx,
                library_id,
                Some(user_id),
                batch.format,
                next,
                false,
                now,
            )?;
            undo = (
                Some(before.next_cell),
                Some(sheet_rev(&tx, library_id, batch.format)?),
            );
        }
    }
    tx.execute(
        "UPDATE label_batches SET status = 'answered', answered_at = ?2, answered_by = ?3, \
           undo_cell = ?4, undo_rev = ?5 WHERE id = ?1",
        params![id, now, user_id, undo.0, undo.1],
    )?;
    tx.commit()?;
    get(conn, library_id, id)
}

/// Takes the latest answer back: registrations, queue and (if nobody touched it since)
/// the sheet are as they were; the batch waits again.
pub fn undo(
    conn: &Connection,
    library_id: &str,
    user_id: &str,
    id: &str,
    now: i64,
) -> Result<Batch, BatchError> {
    let tx = immediate(conn)?;
    let (batch, status, sheet_rev_then, undo_cell, undo_rev) = load_for_write(&tx, library_id, id)?;
    if status != "answered" || !batch.can_undo {
        return Err(BatchError::NotLast);
    }
    for item in raw_items(&tx, id)? {
        // What did not come out was not written, so there is nothing to put back.
        if !matches!(item.outcome.as_deref(), Some("good" | "redo")) {
            continue;
        }
        match (item.kind.as_str(), item.had_print) {
            ("book", Some(had)) => {
                let Some(book) = item.book_id.as_deref() else {
                    continue;
                };
                if had == 1 {
                    tx.execute(
                        "INSERT OR REPLACE INTO book_label_prints (book_id, label_code, shelf_row, printed_at) \
                         VALUES (?1, ?2, ?3, ?4)",
                        params![book, item.prev_code, item.prev_row, item.prev_at],
                    )?;
                } else {
                    tx.execute("DELETE FROM book_label_prints WHERE book_id = ?1", [book])?;
                }
            }
            ("row", Some(had)) => {
                let (Some(shelf), Some(row)) = (item.shelf_id.as_deref(), item.shelf_row) else {
                    continue;
                };
                if had == 1 {
                    tx.execute(
                        "INSERT OR REPLACE INTO row_label_prints (shelf_id, shelf_row, printed_at) \
                         VALUES (?1, ?2, ?3)",
                        params![shelf, row, item.prev_at],
                    )?;
                } else {
                    tx.execute(
                        "DELETE FROM row_label_prints WHERE shelf_id = ?1 AND shelf_row = ?2",
                        params![shelf, row],
                    )?;
                }
            }
            _ => {}
        }
    }
    tx.execute(
        "UPDATE label_batch_items SET outcome = NULL, had_print = NULL, prev_code = NULL, \
           prev_row = NULL, prev_at = NULL WHERE batch_id = ?1",
        [id],
    )?;
    // The next answer moves the sheet only when this undo put it back: a sheet somebody
    // changed since stays theirs.
    let mut rev = sheet_rev_then;
    if let Some(cell) = undo_cell {
        if sheet_rev(&tx, library_id, batch.format)? == undo_rev.unwrap_or(-1) {
            write_sheet(
                &tx,
                library_id,
                Some(user_id),
                batch.format,
                cell.clamp(1, i64::from(cells_of(batch.format))) as u32,
                false,
                now,
            )?;
            rev = sheet_rev(&tx, library_id, batch.format)?;
        }
    }
    tx.execute(
        "UPDATE label_batches SET status = 'pending', answered_at = NULL, answered_by = NULL, \
           undo_cell = NULL, undo_rev = NULL, sheet_rev = ?2 WHERE id = ?1",
        params![id, rev],
    )?;
    tx.commit()?;
    get(conn, library_id, id)
}

/// Throws away a batch nobody answered; the queue and the sheet stay as they are.
pub fn discard(conn: &Connection, library_id: &str, id: &str) -> Result<(), BatchError> {
    let tx = immediate(conn)?;
    let (_, status, ..) = load_for_write(&tx, library_id, id)?;
    if status != "pending" {
        return Err(BatchError::Answered);
    }
    tx.execute("DELETE FROM label_batch_items WHERE batch_id = ?1", [id])?;
    tx.execute("DELETE FROM label_batches WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(())
}
