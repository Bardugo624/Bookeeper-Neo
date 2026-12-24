//! Labels: the queue, the sheet PDF, what was printed, and scanned codes.
use std::collections::{HashMap, HashSet};

use axum::{
    extract::State,
    http::StatusCode,
    response::Response,
    routing::{get, post},
    Json,
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    api::util::{download, now_secs, ApiQuery},
    auth::{guard::AuthUser, Role},
    error::{ApiError, ApiErrorBody, ApiResult},
    extract::ApiJson,
    label_queue::{self, QueueBook, Reason},
    labels::{
        parse_code, render_pdf, render_sheet, render_test_page, sheet_format, FormatId, Label,
        LabelItem, Lang, Location, ParsedCode, SheetOptions,
    },
    state::AppState,
};

const MAX_IDS: usize = 2000;
const OFFSET_LIMIT_MM: f32 = 5.0;

pub fn routes() -> axum::Router<AppState> {
    #[allow(deprecated)]
    let old_pdf = post(labels_pdf);
    axum::Router::new()
        .route("/api/v1/labels/queue", get(labels_queue))
        .route("/api/v1/labels/count", get(labels_count))
        .route("/api/v1/labels/books", post(labels_books))
        .route("/api/v1/labels/sheet", post(labels_sheet))
        .route("/api/v1/labels/printed", post(labels_printed))
        .route("/api/v1/labels/resolve", get(labels_resolve))
        .route("/api/v1/labels/pdf", old_pdf)
}

#[derive(utoipa::OpenApi)]
#[openapi(
    paths(
        labels_queue,
        labels_count,
        labels_books,
        labels_sheet,
        labels_printed,
        labels_resolve,
        labels_pdf
    ),
    components(schemas(
        LabelsRequest,
        LabelQueue,
        LabelBook,
        LabelLocation,
        LabelPrinted,
        LabelRow,
        LabelReason,
        LabelCount,
        LabelBooksRequest,
        LabelBooks,
        SheetRequest,
        SheetMode,
        SheetItem,
        RowRef,
        ShelfCodeRef,
        OffsetMm,
        PrintedRequest,
        ResolvedCode
    ))
)]
pub struct Doc;

#[derive(Debug, Deserialize, ToSchema)]
pub struct LabelsRequest {
    /// 1 to 2000 book ids.
    pub book_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LabelReason {
    New,
    Moved,
    Current,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabelLocation {
    pub shelf_id: String,
    pub shelf_name: String,
    pub room_name: Option<String>,
    pub label_code: i64,
    /// Row, counted from 1.
    pub row: i64,
    /// Slot, counted from 1.
    pub slot: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabelPrinted {
    pub label_code: Option<i64>,
    pub row: Option<i64>,
    /// Unix seconds.
    pub printed_at: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabelBook {
    pub book_id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub progressive_number: Option<i64>,
    pub location: Option<LabelLocation>,
    pub printed: Option<LabelPrinted>,
    pub reason: LabelReason,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabelRow {
    pub shelf_id: String,
    pub shelf_name: String,
    pub room_name: Option<String>,
    pub label_code: i64,
    /// Row, counted from 1.
    pub row: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabelQueue {
    pub books: Vec<LabelBook>,
    pub rows: Vec<LabelRow>,
    pub last_printed_at: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabelCount {
    pub books: i64,
    pub rows: i64,
    pub total: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LabelBooksRequest {
    /// 1 to 2000 book ids.
    pub book_ids: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabelBooks {
    pub books: Vec<LabelBook>,
}

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SheetMode {
    Preview,
    Print,
    Test,
}

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
pub struct RowRef {
    pub label_code: i64,
    /// Shelf row, counted from 1.
    pub row: i64,
}

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
pub struct ShelfCodeRef {
    /// The label code of the cabinet (`SH:12`).
    pub label_code: i64,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SheetItem {
    /// A book id.
    Book(String),
    Row(RowRef),
    /// The label of a whole cabinet.
    Shelf(ShelfCodeRef),
}

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
pub struct OffsetMm {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SheetRequest {
    pub mode: SheetMode,
    #[schema(value_type = String, example = "dorso")]
    pub format: FormatId,
    /// First cell used on the first page, from 1.
    pub first_cell: u32,
    pub offset_mm: OffsetMm,
    #[serde(default)]
    pub outlines: bool,
    /// `it` when missing.
    #[serde(default)]
    #[schema(value_type = Option<String>, example = "it")]
    pub lang: Option<Lang>,
    /// Up to 2000 items, in print order. Ignored in `test` mode.
    #[serde(default)]
    pub items: Vec<SheetItem>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PrintedRequest {
    #[serde(default)]
    pub books: Vec<String>,
    #[serde(default)]
    pub rows: Vec<RowRef>,
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ResolveQuery {
    /// A label code: `BK:412` or `SH:12.3`.
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResolvedCode {
    Book {
        book_id: String,
        title: String,
    },
    Row {
        shelf_id: String,
        shelf_name: String,
        room_name: Option<String>,
        label_code: i64,
        row: i64,
        book_count: i64,
    },
    Shelf {
        shelf_id: String,
        shelf_name: String,
        room_name: Option<String>,
        label_code: i64,
        rows: i64,
        book_count: i64,
    },
}

pub(crate) fn to_book(b: QueueBook) -> LabelBook {
    LabelBook {
        book_id: b.book_id,
        title: b.title,
        authors: b.authors,
        progressive_number: b.progressive_number,
        location: b.location.map(|l| LabelLocation {
            shelf_id: l.shelf_id,
            shelf_name: l.shelf_name,
            room_name: l.room_name,
            label_code: l.label_code,
            row: l.row,
            slot: l.slot,
        }),
        printed: b.printed.map(|p| LabelPrinted {
            label_code: p.label_code,
            row: p.row,
            printed_at: p.printed_at,
        }),
        reason: match b.reason {
            Reason::New => LabelReason::New,
            Reason::Moved => LabelReason::Moved,
            Reason::Current => LabelReason::Current,
        },
    }
}

/// Books and shelf rows that still need a label.
#[utoipa::path(
    get,
    path = "/api/v1/labels/queue",
    tag = "labels",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The label queue", body = LabelQueue),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
    )
)]
pub async fn labels_queue(
    State(state): State<AppState>,
    who: AuthUser,
) -> ApiResult<Json<LabelQueue>> {
    who.require(Role::Member)?;
    let library_id = who.library_id.clone();
    let q = state
        .db
        .run(move |conn| label_queue::queue(conn, &library_id))
        .await?;
    Ok(Json(LabelQueue {
        books: q.books.into_iter().map(to_book).collect(),
        rows: q
            .rows
            .into_iter()
            .map(|r| LabelRow {
                shelf_id: r.shelf_id,
                shelf_name: r.shelf_name,
                room_name: r.room_name,
                label_code: r.label_code,
                row: r.row,
            })
            .collect(),
        last_printed_at: q.last_printed_at,
    }))
}

/// How many labels the queue holds.
#[utoipa::path(
    get,
    path = "/api/v1/labels/count",
    tag = "labels",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "Books, rows and their total", body = LabelCount),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
    )
)]
pub async fn labels_count(
    State(state): State<AppState>,
    who: AuthUser,
) -> ApiResult<Json<LabelCount>> {
    who.require(Role::Member)?;
    let library_id = who.library_id.clone();
    let c = state
        .db
        .run(move |conn| label_queue::queue_count(conn, &library_id))
        .await?;
    Ok(Json(LabelCount {
        books: c.books,
        rows: c.rows,
        total: c.books + c.rows,
    }))
}

fn check_ids(len: usize, what: &str) -> ApiResult<()> {
    if len == 0 || len > MAX_IDS {
        return Err(ApiError::validation(format!(
            "{what} must contain 1 to 2000 items"
        )));
    }
    Ok(())
}

/// The given books as queue entries, in the given order.
///
/// Unknown ids and ids of other libraries are left out.
#[utoipa::path(
    post,
    path = "/api/v1/labels/books",
    tag = "labels",
    security(("bearer" = [])),
    request_body = LabelBooksRequest,
    responses(
        (status = 200, description = "The books found", body = LabelBooks),
        (status = 400, description = "bad_request: malformed JSON or wrong content type", body = ApiErrorBody),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
        (status = 413, description = "payload_too_large", body = ApiErrorBody),
        (status = 422, description = "validation: 1 to 2000 ids", body = ApiErrorBody),
    )
)]
pub async fn labels_books(
    State(state): State<AppState>,
    who: AuthUser,
    ApiJson(body): ApiJson<LabelBooksRequest>,
) -> ApiResult<Json<LabelBooks>> {
    who.require(Role::Member)?;
    check_ids(body.book_ids.len(), "book_ids")?;
    let library_id = who.library_id.clone();
    let books = state
        .db
        .run(move |conn| label_queue::books_for_labels(conn, &library_id, &body.book_ids))
        .await?;
    Ok(Json(LabelBooks {
        books: books.into_iter().map(to_book).collect(),
    }))
}

struct Prepared {
    items: Vec<LabelItem>,
    skipped: usize,
    numbered: usize,
}

fn prepare(
    conn: &rusqlite::Connection,
    library_id: &str,
    items: &[SheetItem],
    save: bool,
) -> rusqlite::Result<Prepared> {
    let ids: Vec<String> = items
        .iter()
        .filter_map(|i| match i {
            SheetItem::Book(id) => Some(id.clone()),
            SheetItem::Row(_) | SheetItem::Shelf(_) => None,
        })
        .collect();
    // Number first (and save in print mode), then read the books again: the numbers
    // that are numbered and the ones that are drawn come from the same data.
    let fresh: HashMap<String, i64> = label_queue::number_books(conn, library_id, &ids, save)?
        .into_iter()
        .collect();
    let numbered = if save { fresh.len() } else { 0 };
    let books: HashMap<String, QueueBook> = label_queue::books_for_labels(conn, library_id, &ids)?
        .into_iter()
        .map(|b| (b.book_id.clone(), b))
        .collect();
    let mut out = Vec::with_capacity(items.len());
    let mut skipped = 0;
    for item in items {
        match item {
            SheetItem::Book(id) => match books.get(id) {
                Some(b) => {
                    let Some(progressive) = b.progressive_number.or_else(|| fresh.get(id).copied())
                    else {
                        skipped += 1;
                        continue;
                    };
                    out.push(LabelItem::Book {
                        progressive,
                        title: b.title.clone(),
                        location: b.location.as_ref().map(|l| Location {
                            label_code: l.label_code,
                            row: l.row,
                        }),
                    });
                }
                None => skipped += 1,
            },
            SheetItem::Shelf(sh) => {
                match label_queue::resolve_shelf(conn, library_id, sh.label_code)? {
                    Some(s) => out.push(LabelItem::Shelf {
                        label_code: s.label_code,
                        shelf_name: s.shelf_name,
                        room_name: s.room_name,
                    }),
                    None => skipped += 1,
                }
            }
            SheetItem::Row(r) => {
                match label_queue::resolve_row(conn, library_id, r.label_code, r.row)? {
                    Some(row) => out.push(LabelItem::Row {
                        label_code: row.label_code,
                        row: row.row,
                        shelf_name: row.shelf_name,
                    }),
                    None => skipped += 1,
                }
            }
        }
    }
    Ok(Prepared {
        items: out,
        skipped,
        numbered,
    })
}

/// The PDF of a sheet of labels.
///
/// `preview` shows the numbers the books would get without saving them; `print` saves
/// them; `test` draws the calibration page and ignores `items`. Unknown books, shelves
/// and rows are skipped. The headers `X-Labels-Count`, `X-Labels-Numbered` and
/// `X-Labels-Skipped` say how many labels were drawn, how many books were numbered and
/// how many items were skipped.
#[utoipa::path(
    post,
    path = "/api/v1/labels/sheet",
    tag = "labels",
    security(("bearer" = [])),
    request_body = SheetRequest,
    responses(
        (status = 200, description = "PDF file; headers X-Labels-Count, X-Labels-Numbered, X-Labels-Skipped", content_type = "application/pdf", body = Vec<u8>),
        (status = 400, description = "bad_request: malformed JSON or wrong content type", body = ApiErrorBody),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
        (status = 413, description = "payload_too_large", body = ApiErrorBody),
        (status = 422, description = "validation: bad items, first_cell or offset, or nothing to print", body = ApiErrorBody),
    )
)]
pub async fn labels_sheet(
    State(state): State<AppState>,
    who: AuthUser,
    ApiJson(body): ApiJson<SheetRequest>,
) -> ApiResult<Response> {
    who.require(Role::Member)?;
    let mode = body.mode;
    let format = sheet_format(body.format);
    if body.first_cell < 1 || body.first_cell > format.cells() {
        return Err(ApiError::validation(format!(
            "first_cell must be between 1 and {}",
            format.cells()
        )));
    }
    let (x, y) = (body.offset_mm.x, body.offset_mm.y);
    if ![x, y]
        .iter()
        .all(|v| (-OFFSET_LIMIT_MM..=OFFSET_LIMIT_MM).contains(v))
    {
        return Err(ApiError::validation("offset_mm must be between -5 and 5"));
    }
    let lang = body.lang.unwrap_or(Lang::It);
    let name = format!("etichette-{}.pdf", chrono::Utc::now().format("%Y%m%d"));
    let (pdf, count, numbered, skipped) = if let SheetMode::Test = mode {
        let pdf = tokio::task::spawn_blocking(move || render_test_page(body.format, (x, y), lang))
            .await
            .map_err(|_| ApiError::internal())?
            .map_err(|e| {
                tracing::error!(error = %e, "test page generation failed");
                ApiError::internal()
            })?;
        (pdf, 0, 0, 0)
    } else {
        check_ids(body.items.len(), "items")?;
        let library_id = who.library_id.clone();
        let items = body.items;
        let save = matches!(mode, SheetMode::Print);
        let p = state
            .db
            .run(move |conn| prepare(conn, &library_id, &items, save))
            .await?;
        if p.items.is_empty() {
            return Err(ApiError::validation("No label to print"));
        }
        let options = SheetOptions {
            format: body.format,
            first_cell: body.first_cell,
            offset_mm: (x, y),
            outlines: body.outlines,
            lang,
        };
        let count = p.items.len();
        let items = p.items;
        let pdf = tokio::task::spawn_blocking(move || render_sheet(&items, &options))
            .await
            .map_err(|_| ApiError::internal())?
            .map_err(|e| {
                tracing::error!(error = %e, "label generation failed");
                ApiError::internal()
            })?;
        (pdf, count, p.numbered, p.skipped)
    };
    let mut res = download(pdf, "application/pdf", &name);
    for (h, v) in [
        ("x-labels-count", count),
        ("x-labels-numbered", numbered),
        ("x-labels-skipped", skipped),
    ] {
        res.headers_mut()
            .insert(h, axum::http::HeaderValue::from(v as u64));
    }
    Ok(res)
}

/// Records that these labels were printed.
///
/// For each book the placement of now (or none) is saved with the server's time; for
/// each row the shelf is found by its label code. Unknown books, shelves and rows
/// beyond the shelf's rows are ignored. A reprint overwrites.
#[utoipa::path(
    post,
    path = "/api/v1/labels/printed",
    tag = "labels",
    security(("bearer" = [])),
    request_body = PrintedRequest,
    responses(
        (status = 204, description = "Recorded"),
        (status = 400, description = "bad_request: malformed JSON or wrong content type", body = ApiErrorBody),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
        (status = 413, description = "payload_too_large", body = ApiErrorBody),
        (status = 422, description = "validation: malformed body", body = ApiErrorBody),
    )
)]
pub async fn labels_printed(
    State(state): State<AppState>,
    who: AuthUser,
    ApiJson(body): ApiJson<PrintedRequest>,
) -> ApiResult<StatusCode> {
    who.require(Role::Member)?;
    let library_id = who.library_id.clone();
    let rows: Vec<(i64, i64)> = body.rows.iter().map(|r| (r.label_code, r.row)).collect();
    let now = now_secs();
    state
        .db
        .run(move |conn| label_queue::record_printed(conn, &library_id, &body.books, &rows, now))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Finds what a scanned label code points to: a book, a shelf row or a whole cabinet.
///
/// Open to every role. 404 when nothing has that code, 422 when the text is not a
/// label code.
#[utoipa::path(
    get,
    path = "/api/v1/labels/resolve",
    tag = "labels",
    security(("bearer" = [])),
    params(ResolveQuery),
    responses(
        (status = 200, description = "The book, the shelf row or the cabinet", body = ResolvedCode),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 404, description = "not_found: no book, row or cabinet has this code", body = ApiErrorBody),
        (status = 422, description = "validation: not a label code", body = ApiErrorBody),
    )
)]
pub async fn labels_resolve(
    State(state): State<AppState>,
    who: AuthUser,
    ApiQuery(q): ApiQuery<ResolveQuery>,
) -> ApiResult<Json<ResolvedCode>> {
    let parsed = parse_code(&q.code).ok_or_else(|| ApiError::validation("Not a label code"))?;
    let library_id = who.library_id.clone();
    let found = state
        .db
        .run(move |conn| {
            Ok(match parsed {
                ParsedCode::Book { progressive } => {
                    label_queue::resolve_book(conn, &library_id, progressive)?
                        .map(|(book_id, title)| ResolvedCode::Book { book_id, title })
                }
                ParsedCode::Shelf { label_code } => {
                    label_queue::resolve_shelf(conn, &library_id, label_code)?.map(|s| {
                        ResolvedCode::Shelf {
                            shelf_id: s.shelf_id,
                            shelf_name: s.shelf_name,
                            room_name: s.room_name,
                            label_code: s.label_code,
                            rows: s.rows,
                            book_count: s.book_count,
                        }
                    })
                }
                ParsedCode::Row { label_code, row } => {
                    label_queue::resolve_row(conn, &library_id, label_code, row)?.map(|r| {
                        ResolvedCode::Row {
                            shelf_id: r.shelf_id,
                            shelf_name: r.shelf_name,
                            room_name: r.room_name,
                            label_code: r.label_code,
                            row: r.row,
                            book_count: r.book_count,
                        }
                    })
                }
            })
        })
        .await?;
    found.map(Json).ok_or_else(ApiError::not_found)
}

/// A4 sheet of labels (4 × 11) with a Data Matrix per book.
///
/// Deprecated: use `POST /labels/sheet`.
///
/// Books that are unknown, in another library or without a progressive number are skipped;
/// their count is in the `X-Labels-Skipped` header.
#[deprecated(note = "use POST /api/v1/labels/sheet")]
#[utoipa::path(
    post,
    path = "/api/v1/labels/pdf",
    tag = "labels",
    security(("bearer" = [])),
    request_body = LabelsRequest,
    responses(
        (status = 200, description = "PDF file; header X-Labels-Skipped", content_type = "application/pdf", body = Vec<u8>),
        (status = 400, description = "bad_request: malformed JSON or wrong content type", body = ApiErrorBody),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 422, description = "validation: invalid ids or nothing to print", body = ApiErrorBody),
    )
)]
pub async fn labels_pdf(
    State(state): State<AppState>,
    who: AuthUser,
    ApiJson(body): ApiJson<LabelsRequest>,
) -> ApiResult<Response> {
    if body.book_ids.is_empty() || body.book_ids.len() > MAX_IDS {
        return Err(ApiError::validation("book_ids must contain 1 to 2000 ids"));
    }
    let mut seen = HashSet::new();
    let ids: Vec<String> = body
        .book_ids
        .into_iter()
        .filter(|id| seen.insert(id.clone()))
        .collect();
    let requested = ids.len();
    let library_id = who.library_id.clone();
    let labels: Vec<Label> = state
        .db
        .run(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT b.progressive_number, b.title, b.authors_json, s.name, s.label_code,
                        sb.row_index, sb.slot_index
                 FROM books b
                 LEFT JOIN shelf_books sb ON sb.book_id = b.id
                 LEFT JOIN shelves s ON s.id = sb.shelf_id
                 WHERE b.id = ?1 AND b.library_id = ?2 AND b.progressive_number IS NOT NULL",
            )?;
            let mut out = Vec::new();
            for id in &ids {
                let found = stmt.query_row(params![id, library_id], |r| {
                    let authors_json: String = r.get(2)?;
                    let authors: Vec<String> =
                        serde_json::from_str(&authors_json).unwrap_or_default();
                    let shelf_name: Option<String> = r.get(3)?;
                    let row: Option<i64> = r.get(5)?;
                    let slot: Option<i64> = r.get(6)?;
                    Ok(Label {
                        progressive: r.get(0)?,
                        title: r.get(1)?,
                        authors: authors.join(", "),
                        shelf_code: r.get::<_, Option<i64>>(4)?.unwrap_or(0),
                        shelf_name,
                        row: row.map_or(0, |v| v + 1),
                        slot: slot.map_or(0, |v| v + 1),
                    })
                });
                match found {
                    Ok(l) => out.push(l),
                    Err(rusqlite::Error::QueryReturnedNoRows) => {}
                    Err(e) => return Err(e),
                }
            }
            Ok(out)
        })
        .await?;
    if labels.is_empty() {
        return Err(ApiError::validation("No book to print a label for"));
    }
    let skipped = requested - labels.len();
    let pdf = tokio::task::spawn_blocking(move || render_pdf(&labels))
        .await
        .map_err(|_| ApiError::internal())?
        .map_err(|e| {
            tracing::error!(error = %e, "label generation failed");
            ApiError::internal()
        })?;
    let name = format!("etichette-{}.pdf", chrono::Utc::now().format("%Y%m%d"));
    let mut res = download(pdf, "application/pdf", &name);
    res.headers_mut().insert(
        "x-labels-skipped",
        axum::http::HeaderValue::from(skipped as u64),
    );
    Ok(res)
}
