//! Books that entered while an ISBN source was down, completed later in the background.
//!
//! A row of `lookup_retries` is created when a book is saved with an ISBN whose last search
//! left a source in `error`, `timeout` or `rate_limited`. A job asks again and, once no source
//! is failing, fills only the fields the book still has empty.
use std::time::Duration;

use rusqlite::{params, Connection, OptionalExtension};

use crate::lookup::{Metadata, SourceStatus};
use crate::state::AppState;

/// First retry, counted from the moment the book is queued.
pub const FIRST_DELAY: i64 = 30 * 60;
/// Pause after the 1st, 2nd, 3rd failed retry; the last value repeats.
const BACKOFF: [i64; 4] = [30 * 60, 2 * 3600, 6 * 3600, 24 * 3600];
/// At this attempt the row leaves the queue for good.
pub const MAX_ATTEMPTS: i64 = 7;
/// Rows taken per tick.
pub const BATCH: usize = 5;
const START_AFTER: Duration = Duration::from_secs(120);
const TICK: Duration = Duration::from_secs(600);

/// A row whose time has come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    pub book_id: String,
    pub library_id: String,
    pub isbn_13: String,
    pub attempts: i64,
}

/// Queues the book for a later search, due `FIRST_DELAY` from `now`.
pub fn enqueue(conn: &Connection, book_id: &str, isbn_13: &str, now: i64) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO lookup_retries (book_id, isbn_13, attempts, next_at, created_at) \
         VALUES (?1, ?2, 0, ?3, ?4)",
        params![book_id, isbn_13, now + FIRST_DELAY, now],
    )?;
    Ok(())
}

/// Up to `limit` rows with `next_at <= now`, the oldest due first.
pub fn due(conn: &Connection, now: i64, limit: usize) -> rusqlite::Result<Vec<Due>> {
    let mut stmt = conn.prepare(
        "SELECT r.book_id, b.library_id, r.isbn_13, r.attempts \
         FROM lookup_retries r JOIN books b ON b.id = r.book_id \
         WHERE r.next_at <= ?1 ORDER BY r.next_at, r.book_id LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![now, limit as i64], |r| {
        Ok(Due {
            book_id: r.get(0)?,
            library_id: r.get(1)?,
            isbn_13: r.get(2)?,
            attempts: r.get(3)?,
        })
    })?;
    rows.collect()
}

/// A search failed again: `attempts` goes up and `next_at` moves on (30 min, 2 h, 6 h, 24 h).
/// At the seventh attempt the row is removed. Returns true when the row is still queued.
/// The row counts only while it still carries `isbn_13`; a row re-queued for another ISBN
/// meanwhile is left alone.
pub fn back_off(
    conn: &Connection,
    book_id: &str,
    isbn_13: &str,
    now: i64,
) -> rusqlite::Result<bool> {
    let attempts: Option<i64> = conn
        .query_row(
            "SELECT attempts FROM lookup_retries WHERE book_id = ?1 AND isbn_13 = ?2",
            params![book_id, isbn_13],
            |r| r.get(0),
        )
        .optional()?;
    let Some(attempts) = attempts else {
        return Ok(false);
    };
    let attempts = attempts + 1;
    if attempts >= MAX_ATTEMPTS {
        conn.execute("DELETE FROM lookup_retries WHERE book_id = ?1", [book_id])?;
        return Ok(false);
    }
    let step = BACKOFF[(attempts as usize - 1).min(BACKOFF.len() - 1)];
    conn.execute(
        "UPDATE lookup_retries SET attempts = ?1, next_at = ?2 WHERE book_id = ?3",
        params![attempts, now + step, book_id],
    )?;
    Ok(true)
}

fn blank(s: &Option<String>) -> bool {
    s.as_deref().is_none_or(|v| v.trim().is_empty())
}

/// Fills only the empty fields of the book (subtitle, authors, publisher, year, pages,
/// language, description), takes the row out of the queue and records `book.completed`.
/// The title and anything already written stay as they are. Returns false when the book is
/// gone or its queued ISBN is no longer `isbn_13`. All writes share one transaction.
pub fn complete(
    conn: &Connection,
    book_id: &str,
    isbn_13: &str,
    meta: &Metadata,
    now: i64,
) -> rusqlite::Result<bool> {
    let tx = conn.unchecked_transaction()?;
    let done = complete_in(&tx, book_id, isbn_13, meta, now)?;
    tx.commit()?;
    Ok(done)
}

fn complete_in(
    conn: &Connection,
    book_id: &str,
    isbn_13: &str,
    meta: &Metadata,
    now: i64,
) -> rusqlite::Result<bool> {
    // The ISBN may have changed (or the row been dropped) while the search was running.
    let queued: Option<String> = conn
        .query_row(
            "SELECT isbn_13 FROM lookup_retries WHERE book_id = ?1",
            [book_id],
            |r| r.get(0),
        )
        .optional()?;
    if queued.as_deref() != Some(isbn_13) {
        return Ok(false);
    }
    type Row = (
        String,
        String,
        Option<String>,
        String,
        Option<String>,
        Option<i64>,
        Option<i64>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        i64,
    );
    let row: Option<Row> = conn
        .query_row(
            "SELECT library_id, title, subtitle, authors_json, publisher, published_year, \
             page_count, language, description, notes, isbn_13, isbn_10, rowid \
             FROM books WHERE id = ?1",
            [book_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    r.get(11)?,
                    r.get(12)?,
                ))
            },
        )
        .optional()?;
    let Some((
        library_id,
        title,
        mut subtitle,
        authors_json,
        mut publisher,
        mut year,
        mut pages,
        mut language,
        mut description,
        notes,
        isbn_13,
        isbn_10,
        rowid,
    )) = row
    else {
        return Ok(false);
    };
    let mut authors: Vec<String> = serde_json::from_str(&authors_json).unwrap_or_default();
    let mut filled: Vec<&str> = Vec::new();
    let fill =
        |cur: &mut Option<String>, new: &Option<String>, name: &'static str, f: &mut Vec<&str>| {
            if blank(cur) {
                if let Some(v) = new.as_ref().filter(|v| !v.trim().is_empty()) {
                    *cur = Some(v.clone());
                    f.push(name);
                }
            }
        };
    fill(&mut subtitle, &meta.subtitle, "subtitle", &mut filled);
    fill(&mut publisher, &meta.publisher, "publisher", &mut filled);
    fill(&mut language, &meta.language, "language", &mut filled);
    fill(
        &mut description,
        &meta.description,
        "description",
        &mut filled,
    );
    if authors.is_empty() && !meta.authors.is_empty() {
        authors = meta.authors.clone();
        filled.push("authors");
    }
    if year.is_none() {
        if let Some(y) = meta.published_year {
            year = Some(i64::from(y));
            filled.push("published_year");
        }
    }
    if pages.is_none() {
        if let Some(p) = meta.page_count {
            pages = Some(i64::from(p));
            filled.push("page_count");
        }
    }
    if !filled.is_empty() {
        let authors_json = serde_json::to_string(&authors).unwrap_or_else(|_| "[]".into());
        conn.execute(
            "UPDATE books SET subtitle = ?1, authors_json = ?2, publisher = ?3, \
             published_year = ?4, page_count = ?5, language = ?6, description = ?7, \
             updated_at = MAX(updated_at, ?8) WHERE id = ?9",
            params![
                subtitle,
                authors_json,
                publisher,
                year,
                pages,
                language,
                description,
                now,
                book_id
            ],
        )?;
        let isbn = [isbn_13.as_deref(), isbn_10.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        conn.execute("DELETE FROM books_fts WHERE rowid = ?1", [rowid])?;
        conn.execute(
            "INSERT INTO books_fts (rowid, title, subtitle, authors, description, notes, isbn) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                rowid,
                title,
                subtitle,
                authors.join(" "),
                description,
                notes,
                isbn
            ],
        )?;
    }
    conn.execute("DELETE FROM lookup_retries WHERE book_id = ?1", [book_id])?;
    let detail = serde_json::json!({ "fields": filled }).to_string();
    conn.execute(
        "INSERT INTO audit_log (library_id, user_id, device_id, action, entity_type, entity_id, \
         detail_json, ip, at) VALUES (?1, NULL, NULL, 'book.completed', 'book', ?2, ?3, NULL, ?4)",
        params![library_id, book_id, detail, now],
    )?;
    Ok(true)
}

/// Takes the cover from the candidates when the book has none. Best effort.
async fn fill_cover(state: &AppState, book_id: &str, candidates: &[String], now: i64) {
    let missing = {
        let id = book_id.to_string();
        state
            .db
            .run(move |c| {
                c.query_row(
                    "SELECT cover_file IS NULL FROM books WHERE id = ?1",
                    [id],
                    |r| r.get::<_, bool>(0),
                )
                .optional()
            })
            .await
            .ok()
            .flatten()
            .unwrap_or(false)
    };
    if !missing {
        return;
    }
    for url in candidates.iter().take(8) {
        let Ok(bytes) = crate::covers::fetch_guarded(state, url).await else {
            continue;
        };
        let Ok(Ok(p)) = tokio::task::spawn_blocking(move || crate::covers::process(&bytes)).await
        else {
            continue;
        };
        let dir = state.files.covers_dir.clone();
        let Some(target) = crate::covers::cover_path(&dir, book_id) else {
            return;
        };
        let tmp = dir.join(format!(".tmp-{}", uuid::Uuid::now_v7()));
        let (wtmp, wdir, jpeg) = (tmp.clone(), dir.clone(), p.jpeg);
        let wrote = tokio::task::spawn_blocking(move || {
            std::fs::create_dir_all(&wdir)?;
            std::fs::write(&wtmp, jpeg)
        })
        .await;
        if !matches!(wrote, Ok(Ok(()))) {
            let _ = std::fs::remove_file(&tmp);
            return;
        }
        let (id, color, file) = (book_id.to_string(), p.color, format!("{book_id}.jpg"));
        let (rtmp, rtarget) = (tmp.clone(), target);
        // Row update and file move share one closure (single connection), so a cover
        // uploaded meanwhile is never overwritten: then the update matches nothing.
        let moved = state
            .db
            .run(move |c| {
                let tx = c.transaction()?;
                let n = tx.execute(
                    "UPDATE books SET cover_file = ?1, cover_color = ?2, \
                     updated_at = MAX(updated_at, ?3) WHERE id = ?4 AND cover_file IS NULL",
                    params![file, color, now, id],
                )?;
                if n == 0 {
                    return Ok(false);
                }
                std::fs::rename(&rtmp, &rtarget)
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
                tx.commit()?;
                Ok(true)
            })
            .await;
        if !matches!(moved, Ok(true)) {
            let _ = std::fs::remove_file(&tmp);
        }
        return;
    }
}

/// One pass: searches again for the due rows (at most [`BATCH`]). Returns how many books
/// were completed.
pub async fn tick(state: &AppState, now: i64) -> usize {
    let rows = match state.db.run(move |c| due(c, now, BATCH)).await {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!(error = %e, "lookup queue: cannot read the due rows");
            return 0;
        }
    };
    let mut completed = 0;
    for row in rows {
        let report = state.lookup.lookup_report(&row.isbn_13, true, now).await;
        let failing = report.providers.iter().any(|p| {
            matches!(
                p.status,
                SourceStatus::Error | SourceStatus::Timeout | SourceStatus::RateLimited
            )
        });
        if failing {
            let (id, isbn) = (row.book_id.clone(), row.isbn_13.clone());
            if let Err(e) = state.db.run(move |c| back_off(c, &id, &isbn, now)).await {
                tracing::warn!(error = %e, "lookup queue: cannot move the row");
            }
            continue;
        }
        let meta = report.metadata.unwrap_or_default();
        let (id, m, isbn) = (row.book_id.clone(), meta.clone(), row.isbn_13.clone());
        match state
            .db
            .run(move |c| complete(c, &id, &isbn, &m, now))
            .await
        {
            Ok(true) => {
                completed += 1;
                fill_cover(state, &row.book_id, &meta.cover_candidates, now).await;
            }
            Ok(false) => {}
            Err(e) => tracing::warn!(error = %e, "lookup queue: cannot complete a book"),
        }
    }
    completed
}

/// Starts the background job: first pass after 2 minutes, then every 10 minutes.
pub fn spawn(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        tokio::time::sleep(START_AFTER).await;
        loop {
            tick(&state, chrono::Utc::now().timestamp()).await;
            tokio::time::sleep(TICK).await;
        }
    })
}
