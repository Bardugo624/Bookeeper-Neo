//! Label sheets and batches: the started sheet of each format, the PDFs made so far and
//! what came out of the printer, and the entries chosen for a new PDF.
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Response,
    routing::{get, post, put},
    Json,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    api::{
        labels::{to_book, LabelBook, LabelRow, SheetItem},
        util::{download, now_secs, ApiQuery},
    },
    auth::{guard::AuthUser, Role},
    error::{ApiError, ApiErrorBody, ApiResult},
    extract::ApiJson,
    label_batches::{self, Answer, BatchError, BatchItem, ItemKind, NewBatch, NewItem, Outcome},
    label_queue,
    labels::{
        render_sheet, sheet_format, FormatId, LabelItem, Lang, Location, SheetOptions,
        OFFSET_LIMIT_MM,
    },
    state::AppState,
};

const MAX_ITEMS: usize = 2000;

pub fn routes() -> axum::Router<AppState> {
    axum::Router::new()
        .route("/api/v1/labels/sheets", get(label_sheets))
        .route("/api/v1/labels/sheets/{format}", put(set_label_sheet))
        .route(
            "/api/v1/labels/batches",
            get(list_label_batches).post(create_label_batch),
        )
        .route(
            "/api/v1/labels/batches/{id}",
            axum::routing::delete(discard_label_batch),
        )
        .route("/api/v1/labels/batches/{id}/items", get(label_batch_items))
        .route("/api/v1/labels/batches/{id}/pdf", get(label_batch_pdf))
        .route(
            "/api/v1/labels/batches/{id}/answer",
            post(answer_label_batch),
        )
        .route("/api/v1/labels/batches/{id}/undo", post(undo_label_batch))
        .route("/api/v1/labels/entries", post(label_entries))
}

#[derive(utoipa::OpenApi)]
#[openapi(
    paths(
        label_sheets,
        set_label_sheet,
        create_label_batch,
        list_label_batches,
        label_batch_items,
        label_batch_pdf,
        answer_label_batch,
        undo_label_batch,
        discard_label_batch,
        label_entries
    ),
    components(schemas(
        LabelSheet,
        LabelSheets,
        SetSheetRequest,
        NewBatchRequest,
        BatchCreated,
        LabelBatch,
        LabelBatches,
        LabelBatchItem,
        LabelBatchItems,
        AnswerRequest,
        EntriesRequest,
        ShelfSelection,
        LabelEntries,
        LabelEntry,
        LabelShelf
    ))
)]
pub struct Doc;

// ------------------------------------------------------------------ types

/// The started sheet of one format: the next free cell.
#[derive(Debug, Serialize, ToSchema)]
pub struct LabelSheet {
    #[schema(value_type = String, example = "dorso")]
    pub format: FormatId,
    /// Counted from 1.
    pub next_cell: u32,
    /// Unix seconds; `null` while nobody has set the sheet.
    pub updated_at: Option<i64>,
    /// The name of the user who last changed it.
    pub updated_by: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabelSheets {
    /// Always three: dorso, striscia, grande.
    pub sheets: Vec<LabelSheet>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetSheetRequest {
    /// From 1 to the cells of the format.
    pub next_cell: u32,
    /// Leave a sheet that was already set as it is.
    #[serde(default)]
    pub only_if_unset: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewBatchRequest {
    #[schema(value_type = String, example = "dorso")]
    pub format: FormatId,
    /// First cell used on the first page, from 1.
    pub first_cell: u32,
    #[serde(default)]
    pub outlines: bool,
    /// `it` when missing.
    #[serde(default)]
    #[schema(value_type = Option<String>, example = "it")]
    pub lang: Option<Lang>,
    /// 1 to 2000 items, in print order.
    pub items: Vec<SheetItem>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BatchCreated {
    pub batch: LabelBatch,
    /// Items that were left out because they do not exist.
    pub skipped: i64,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BatchStatus {
    Pending,
    Answered,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabelBatch {
    pub id: String,
    pub created_at: i64,
    pub created_by: Option<String>,
    #[schema(value_type = String, example = "dorso")]
    pub format: FormatId,
    pub first_cell: u32,
    pub outlines: bool,
    #[schema(value_type = String, example = "it")]
    pub lang: Lang,
    pub count: i64,
    pub books: i64,
    pub rows: i64,
    pub shelves: i64,
    /// Pages of the PDF.
    pub sheets: u32,
    /// The last cell used on the last page.
    pub last_cell: u32,
    pub status: BatchStatus,
    pub answered_at: Option<i64>,
    pub answered_by: Option<String>,
    pub good: i64,
    pub redo: i64,
    pub not_out: i64,
    /// True when `undo` would work.
    pub can_undo: bool,
    /// The name of the cabinet, when every item belongs to the same one.
    pub shelf_name: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabelBatches {
    /// The most recent first.
    pub batches: Vec<LabelBatch>,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ItemKindOut {
    Book,
    Row,
    Shelf,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OutcomeOut {
    Good,
    Redo,
    NotOut,
}

/// One label of a batch, as it was when the batch was made.
#[derive(Debug, Serialize, ToSchema)]
pub struct LabelBatchItem {
    pub pos: i64,
    /// Page of the PDF, from 0.
    pub page: u32,
    /// Cell on that page, from 1.
    pub cell: u32,
    pub kind: ItemKindOut,
    pub book_id: Option<String>,
    pub shelf_id: Option<String>,
    pub progressive: Option<i64>,
    pub title: Option<String>,
    pub label_code: Option<i64>,
    pub shelf_row: Option<i64>,
    pub shelf_name: Option<String>,
    pub room_name: Option<String>,
    pub outcome: Option<OutcomeOut>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabelBatchItems {
    pub items: Vec<LabelBatchItem>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AnswerRequest {
    /// Positions of the labels that came out badly.
    #[serde(default)]
    pub redo: Vec<i64>,
    /// Pages that did not come out.
    #[serde(default)]
    pub not_out: Vec<u32>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ShelfSelection {
    pub shelf_id: String,
    /// Rows counted from 1; `null` is every row.
    pub rows: Option<Vec<i64>>,
    /// The books of each row, by place.
    pub books: bool,
    /// The label of each row.
    pub row_labels: bool,
    /// The label of the cabinet, first.
    pub shelf_label: bool,
}

/// Exactly one of `books`, `shelf` and `batch`.
#[derive(Debug, Deserialize, ToSchema)]
pub struct EntriesRequest {
    /// 1 to 2000 book ids, in the order asked.
    pub books: Option<Vec<String>>,
    pub shelf: Option<ShelfSelection>,
    /// The id of a batch.
    pub batch: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabelShelf {
    pub shelf_id: String,
    pub shelf_name: String,
    pub room_name: Option<String>,
    pub label_code: i64,
    pub rows: i64,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LabelEntry {
    Book { book: LabelBook },
    Row { row: LabelRow },
    Shelf { shelf: LabelShelf },
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabelEntries {
    pub entries: Vec<LabelEntry>,
    /// Books, rows and cabinets of a batch that do not exist any more.
    pub missing: i64,
    pub shelf_name: Option<String>,
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PdfQuery {
    /// Horizontal shift in mm, from -5 to 5.
    pub x: Option<f32>,
    /// Vertical shift in mm, from -5 to 5.
    pub y: Option<f32>,
}

// ------------------------------------------------------------------ helpers

fn batch_error(e: BatchError) -> ApiError {
    match e {
        BatchError::Pending => {
            ApiError::conflict("labels_pending", "A batch is waiting for its answer")
        }
        BatchError::Answered => {
            ApiError::conflict("labels_answered", "The batch has been answered already")
        }
        BatchError::NotLast => {
            ApiError::conflict("labels_not_last", "Only the latest batch can be taken back")
        }
        BatchError::NotFound => ApiError::not_found(),
        BatchError::Empty => ApiError::validation("No label to print"),
        BatchError::BadAnswer => ApiError::validation("Bad position, page or first cell"),
        BatchError::Db(e) => {
            tracing::error!(error = %e, "database error");
            ApiError::internal()
        }
    }
}

/// Runs a batch operation on a blocking thread, with its errors turned into API errors.
async fn run<T: Send + 'static>(
    state: &AppState,
    f: impl FnOnce(&Connection) -> Result<T, BatchError> + Send + 'static,
) -> ApiResult<T> {
    state
        .db
        .run(move |conn| Ok(f(conn)))
        .await?
        .map_err(batch_error)
}

fn parse_format(s: &str) -> ApiResult<FormatId> {
    match s {
        "dorso" => Ok(FormatId::Dorso),
        "striscia" => Ok(FormatId::Striscia),
        "grande" => Ok(FormatId::Grande),
        _ => Err(ApiError::not_found()),
    }
}

fn check_cell(format: FormatId, cell: u32, what: &str) -> ApiResult<()> {
    let cells = sheet_format(format).cells();
    if cell < 1 || cell > cells {
        return Err(ApiError::validation(format!(
            "{what} must be between 1 and {cells}"
        )));
    }
    Ok(())
}

fn to_sheet(s: label_batches::Sheet) -> LabelSheet {
    LabelSheet {
        format: s.format,
        next_cell: s.next_cell,
        updated_at: s.updated_at,
        updated_by: s.updated_by,
    }
}

fn to_batch(b: label_batches::Batch) -> LabelBatch {
    LabelBatch {
        id: b.id,
        created_at: b.created_at,
        created_by: b.created_by,
        format: b.format,
        first_cell: b.first_cell,
        outlines: b.outlines,
        lang: b.lang,
        count: b.count,
        books: b.books,
        rows: b.rows,
        shelves: b.shelves,
        sheets: b.sheets,
        last_cell: b.last_cell,
        status: if b.pending {
            BatchStatus::Pending
        } else {
            BatchStatus::Answered
        },
        answered_at: b.answered_at,
        answered_by: b.answered_by,
        good: b.good,
        redo: b.redo,
        not_out: b.not_out,
        can_undo: b.can_undo,
        shelf_name: b.shelf_name,
    }
}

fn to_item(i: BatchItem) -> LabelBatchItem {
    LabelBatchItem {
        pos: i.pos,
        page: i.page,
        cell: i.cell,
        kind: match i.kind {
            ItemKind::Book => ItemKindOut::Book,
            ItemKind::Row => ItemKindOut::Row,
            ItemKind::Shelf => ItemKindOut::Shelf,
        },
        book_id: i.book_id,
        shelf_id: i.shelf_id,
        progressive: i.progressive,
        title: i.title,
        label_code: i.label_code,
        shelf_row: i.shelf_row,
        shelf_name: i.shelf_name,
        room_name: i.room_name,
        outcome: i.outcome.map(|o| match o {
            Outcome::Good => OutcomeOut::Good,
            Outcome::Redo => OutcomeOut::Redo,
            Outcome::NotOut => OutcomeOut::NotOut,
        }),
    }
}

// ------------------------------------------------------------------ the sheets

/// The started sheet of every format.
#[utoipa::path(
    get,
    path = "/api/v1/labels/sheets",
    tag = "labels",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The three sheets: dorso, striscia, grande", body = LabelSheets),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
    )
)]
pub async fn label_sheets(
    State(state): State<AppState>,
    who: AuthUser,
) -> ApiResult<Json<LabelSheets>> {
    who.require(Role::Member)?;
    let library_id = who.library_id.clone();
    let sheets = state
        .db
        .run(move |conn| label_batches::sheets(conn, &library_id))
        .await?;
    Ok(Json(LabelSheets {
        sheets: sheets.into_iter().map(to_sheet).collect(),
    }))
}

/// Sets the next free cell of a format's sheet.
#[utoipa::path(
    put,
    path = "/api/v1/labels/sheets/{format}",
    tag = "labels",
    security(("bearer" = [])),
    params(("format" = String, Path, description = "dorso, striscia or grande")),
    request_body = SetSheetRequest,
    responses(
        (status = 200, description = "The sheet", body = LabelSheet),
        (status = 400, description = "bad_request: malformed JSON or wrong content type", body = ApiErrorBody),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
        (status = 404, description = "not_found: unknown format", body = ApiErrorBody),
        (status = 413, description = "payload_too_large", body = ApiErrorBody),
        (status = 422, description = "validation: the cell is not on the sheet", body = ApiErrorBody),
    )
)]
pub async fn set_label_sheet(
    State(state): State<AppState>,
    who: AuthUser,
    Path(format): Path<String>,
    ApiJson(body): ApiJson<SetSheetRequest>,
) -> ApiResult<Json<LabelSheet>> {
    who.require(Role::Member)?;
    let format = parse_format(&format)?;
    check_cell(format, body.next_cell, "next_cell")?;
    let (library_id, user_id) = (who.library_id.clone(), who.user_id.clone());
    let sheet = state
        .db
        .run(move |conn| {
            label_batches::set_sheet(
                conn,
                &library_id,
                &user_id,
                format,
                body.next_cell,
                body.only_if_unset,
                now_secs(),
            )
        })
        .await?;
    Ok(Json(to_sheet(sheet)))
}

// ------------------------------------------------------------------ the batches

fn new_item(item: SheetItem) -> NewItem {
    match item {
        SheetItem::Book(id) => NewItem::Book(id),
        SheetItem::Row(r) => NewItem::Row {
            label_code: r.label_code,
            row: r.row,
        },
        SheetItem::Shelf(s) => NewItem::Shelf {
            label_code: s.label_code,
        },
    }
}

/// Makes a batch: the labels are photographed and the books without a number get one.
///
/// The batch waits for its answer; only one can wait at a time. The sheet is not touched.
#[utoipa::path(
    post,
    path = "/api/v1/labels/batches",
    tag = "labels",
    security(("bearer" = [])),
    request_body = NewBatchRequest,
    responses(
        (status = 201, description = "The batch and how many items were skipped", body = BatchCreated),
        (status = 400, description = "bad_request: malformed JSON or wrong content type", body = ApiErrorBody),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
        (status = 409, description = "labels_pending: another batch waits for its answer", body = ApiErrorBody),
        (status = 413, description = "payload_too_large", body = ApiErrorBody),
        (status = 422, description = "validation: bad items or first_cell, or nothing to print", body = ApiErrorBody),
    )
)]
pub async fn create_label_batch(
    State(state): State<AppState>,
    who: AuthUser,
    ApiJson(body): ApiJson<NewBatchRequest>,
) -> ApiResult<(StatusCode, Json<BatchCreated>)> {
    who.require(Role::Member)?;
    check_cell(body.format, body.first_cell, "first_cell")?;
    if body.items.is_empty() || body.items.len() > MAX_ITEMS {
        return Err(ApiError::validation("items must contain 1 to 2000 items"));
    }
    let (library_id, user_id) = (who.library_id.clone(), who.user_id.clone());
    let new = NewBatch {
        format: body.format,
        first_cell: body.first_cell,
        outlines: body.outlines,
        lang: body.lang.unwrap_or(Lang::It),
        items: body.items.into_iter().map(new_item).collect(),
    };
    let (batch, skipped) = run(&state, move |c| {
        label_batches::create(c, &library_id, &user_id, &new, now_secs())
    })
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(BatchCreated {
            batch: to_batch(batch),
            skipped: skipped as i64,
        }),
    ))
}

/// The batches made so far, the most recent first (the last 50 are kept).
#[utoipa::path(
    get,
    path = "/api/v1/labels/batches",
    tag = "labels",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The batches", body = LabelBatches),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
    )
)]
pub async fn list_label_batches(
    State(state): State<AppState>,
    who: AuthUser,
) -> ApiResult<Json<LabelBatches>> {
    who.require(Role::Member)?;
    let library_id = who.library_id.clone();
    let batches = state
        .db
        .run(move |conn| label_batches::list(conn, &library_id))
        .await?;
    Ok(Json(LabelBatches {
        batches: batches.into_iter().map(to_batch).collect(),
    }))
}

/// What a batch prints, in printing order.
#[utoipa::path(
    get,
    path = "/api/v1/labels/batches/{id}/items",
    tag = "labels",
    security(("bearer" = [])),
    params(("id" = String, Path, description = "Batch id")),
    responses(
        (status = 200, description = "The items", body = LabelBatchItems),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
        (status = 404, description = "not_found", body = ApiErrorBody),
    )
)]
pub async fn label_batch_items(
    State(state): State<AppState>,
    who: AuthUser,
    Path(id): Path<String>,
) -> ApiResult<Json<LabelBatchItems>> {
    who.require(Role::Member)?;
    let library_id = who.library_id.clone();
    let items = run(&state, move |c| label_batches::items(c, &library_id, &id)).await?;
    Ok(Json(LabelBatchItems {
        items: items.into_iter().map(to_item).collect(),
    }))
}

fn label_item(i: &BatchItem) -> Option<LabelItem> {
    Some(match i.kind {
        ItemKind::Book => LabelItem::Book {
            progressive: i.progressive.unwrap_or(0),
            title: i.title.clone().unwrap_or_default(),
            location: match (i.label_code, i.shelf_row) {
                (Some(label_code), Some(row)) => Some(Location { label_code, row }),
                _ => None,
            },
        },
        ItemKind::Row => LabelItem::Row {
            label_code: i.label_code?,
            row: i.shelf_row?,
            shelf_name: i.shelf_name.clone().unwrap_or_default(),
        },
        ItemKind::Shelf => LabelItem::Shelf {
            label_code: i.label_code?,
            shelf_name: i.shelf_name.clone().unwrap_or_default(),
            room_name: i.room_name.clone(),
        },
    })
}

/// The PDF of a batch, drawn from the labels photographed when it was made.
///
/// The books are not read again: the same batch and the same shift give the same bytes.
#[utoipa::path(
    get,
    path = "/api/v1/labels/batches/{id}/pdf",
    tag = "labels",
    security(("bearer" = [])),
    params(("id" = String, Path, description = "Batch id"), PdfQuery),
    responses(
        (status = 200, description = "PDF file", content_type = "application/pdf", body = Vec<u8>),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
        (status = 404, description = "not_found", body = ApiErrorBody),
        (status = 422, description = "validation: the shift must be between -5 and 5", body = ApiErrorBody),
    )
)]
pub async fn label_batch_pdf(
    State(state): State<AppState>,
    who: AuthUser,
    Path(id): Path<String>,
    ApiQuery(q): ApiQuery<PdfQuery>,
) -> ApiResult<Response> {
    who.require(Role::Member)?;
    let (x, y) = (q.x.unwrap_or(0.0), q.y.unwrap_or(0.0));
    if ![x, y]
        .iter()
        .all(|v| (-OFFSET_LIMIT_MM..=OFFSET_LIMIT_MM).contains(v))
    {
        return Err(ApiError::validation("x and y must be between -5 and 5"));
    }
    let library_id = who.library_id.clone();
    let (batch, items) = run(&state, move |c| {
        let batch = label_batches::get(c, &library_id, &id)?;
        let items = label_batches::items(c, &library_id, &id)?;
        Ok((batch, items))
    })
    .await?;
    let options = SheetOptions {
        format: batch.format,
        first_cell: batch.first_cell,
        offset_mm: (x, y),
        outlines: batch.outlines,
        lang: batch.lang,
    };
    let labels: Vec<LabelItem> = items.iter().filter_map(label_item).collect();
    let pdf = tokio::task::spawn_blocking(move || render_sheet(&labels, &options))
        .await
        .map_err(|_| ApiError::internal())?
        .map_err(|e| {
            tracing::error!(error = %e, "label generation failed");
            ApiError::internal()
        })?;
    let name = format!(
        "etichette-{}.pdf",
        chrono::DateTime::from_timestamp(batch.created_at, 0)
            .map(|d| d.format("%Y%m%d").to_string())
            .unwrap_or_default()
    );
    Ok(download(pdf, "application/pdf", &name))
}

/// Says what came out of the printer: the labels to redo and the pages that did not come out.
///
/// The good labels are recorded as printed and the started sheet moves on.
#[utoipa::path(
    post,
    path = "/api/v1/labels/batches/{id}/answer",
    tag = "labels",
    security(("bearer" = [])),
    params(("id" = String, Path, description = "Batch id")),
    request_body = AnswerRequest,
    responses(
        (status = 200, description = "The batch, answered", body = LabelBatch),
        (status = 400, description = "bad_request: malformed JSON or wrong content type", body = ApiErrorBody),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
        (status = 404, description = "not_found", body = ApiErrorBody),
        (status = 409, description = "labels_answered: the batch has an answer already", body = ApiErrorBody),
        (status = 413, description = "payload_too_large", body = ApiErrorBody),
        (status = 422, description = "validation: a position or a page that does not exist", body = ApiErrorBody),
    )
)]
pub async fn answer_label_batch(
    State(state): State<AppState>,
    who: AuthUser,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<AnswerRequest>,
) -> ApiResult<Json<LabelBatch>> {
    who.require(Role::Member)?;
    let (library_id, user_id) = (who.library_id.clone(), who.user_id.clone());
    let answer = Answer {
        redo: body.redo,
        not_out: body.not_out,
    };
    let batch = run(&state, move |c| {
        label_batches::answer(c, &library_id, &user_id, &id, &answer, now_secs())
    })
    .await?;
    Ok(Json(to_batch(batch)))
}

/// Takes back the answer of the latest batch; the batch waits again.
#[utoipa::path(
    post,
    path = "/api/v1/labels/batches/{id}/undo",
    tag = "labels",
    security(("bearer" = [])),
    params(("id" = String, Path, description = "Batch id")),
    responses(
        (status = 200, description = "The batch, waiting again", body = LabelBatch),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
        (status = 404, description = "not_found", body = ApiErrorBody),
        (status = 409, description = "labels_not_last: not the latest batch, or another one is waiting", body = ApiErrorBody),
    )
)]
pub async fn undo_label_batch(
    State(state): State<AppState>,
    who: AuthUser,
    Path(id): Path<String>,
) -> ApiResult<Json<LabelBatch>> {
    who.require(Role::Member)?;
    let (library_id, user_id) = (who.library_id.clone(), who.user_id.clone());
    let batch = run(&state, move |c| {
        label_batches::undo(c, &library_id, &user_id, &id, now_secs())
    })
    .await?;
    Ok(Json(to_batch(batch)))
}

/// Throws away a batch that still waits for its answer.
#[utoipa::path(
    delete,
    path = "/api/v1/labels/batches/{id}",
    tag = "labels",
    security(("bearer" = [])),
    params(("id" = String, Path, description = "Batch id")),
    responses(
        (status = 204, description = "Thrown away"),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
        (status = 404, description = "not_found", body = ApiErrorBody),
        (status = 409, description = "labels_answered: the batch has an answer already", body = ApiErrorBody),
    )
)]
pub async fn discard_label_batch(
    State(state): State<AppState>,
    who: AuthUser,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    who.require(Role::Member)?;
    let library_id = who.library_id.clone();
    run(&state, move |c| label_batches::discard(c, &library_id, &id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ------------------------------------------------------------------ the chosen labels

struct ShelfRow {
    id: String,
    name: String,
    room: Option<String>,
    label_code: i64,
    rows: i64,
}

fn shelf_by_id(
    conn: &Connection,
    library_id: &str,
    id: &str,
) -> rusqlite::Result<Option<ShelfRow>> {
    conn.query_row(
        "SELECT s.id, s.name, r.name, s.label_code, s.rows FROM shelves s \
         LEFT JOIN rooms r ON r.id = s.room_id WHERE s.id = ?1 AND s.library_id = ?2",
        params![id, library_id],
        |r| {
            Ok(ShelfRow {
                id: r.get(0)?,
                name: r.get(1)?,
                room: r.get(2)?,
                label_code: r.get(3)?,
                rows: r.get(4)?,
            })
        },
    )
    .optional()
}

impl ShelfRow {
    fn entry(&self) -> LabelEntry {
        LabelEntry::Shelf {
            shelf: LabelShelf {
                shelf_id: self.id.clone(),
                shelf_name: self.name.clone(),
                room_name: self.room.clone(),
                label_code: self.label_code,
                rows: self.rows,
            },
        }
    }

    fn row_entry(&self, row: i64) -> LabelEntry {
        LabelEntry::Row {
            row: LabelRow {
                shelf_id: self.id.clone(),
                shelf_name: self.name.clone(),
                room_name: self.room.clone(),
                label_code: self.label_code,
                row,
            },
        }
    }
}

/// The paper books of a shelf row, by slot.
fn row_book_ids(conn: &Connection, shelf_id: &str, row: i64) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT b.id FROM shelf_books sb JOIN books b ON b.id = sb.book_id \
         WHERE sb.shelf_id = ?1 AND sb.row_index = ?2 \
           AND COALESCE(b.format, '') NOT IN ('ebook', 'audiobook') \
         ORDER BY sb.slot_index, ulower(b.title), b.id",
    )?;
    let ids = stmt.query_map(params![shelf_id, row - 1], |r| r.get(0))?;
    ids.collect()
}

fn book_entries(
    conn: &Connection,
    library_id: &str,
    ids: &[String],
) -> rusqlite::Result<Vec<LabelEntry>> {
    Ok(label_queue::books_for_labels(conn, library_id, ids)?
        .into_iter()
        .map(|b| LabelEntry::Book { book: to_book(b) })
        .collect())
}

fn shelf_entries(
    conn: &Connection,
    library_id: &str,
    sel: &ShelfSelection,
) -> rusqlite::Result<Option<LabelEntries>> {
    let Some(shelf) = shelf_by_id(conn, library_id, &sel.shelf_id)? else {
        return Ok(None);
    };
    let mut rows: Vec<i64> = match &sel.rows {
        Some(r) => r
            .iter()
            .copied()
            .filter(|n| (1..=shelf.rows).contains(n))
            .collect(),
        None => (1..=shelf.rows).collect(),
    };
    rows.sort_unstable();
    rows.dedup();
    let mut entries = Vec::new();
    if sel.shelf_label {
        entries.push(shelf.entry());
    }
    for row in rows {
        if sel.row_labels {
            entries.push(shelf.row_entry(row));
        }
        if sel.books {
            let ids = row_book_ids(conn, &shelf.id, row)?;
            entries.extend(book_entries(conn, library_id, &ids)?);
        }
    }
    Ok(Some(LabelEntries {
        entries,
        missing: 0,
        shelf_name: Some(shelf.name),
    }))
}

fn batch_entries(
    conn: &Connection,
    library_id: &str,
    id: &str,
) -> Result<LabelEntries, BatchError> {
    let batch = label_batches::get(conn, library_id, id)?;
    let items = label_batches::items(conn, library_id, id)?;
    let mut entries = Vec::new();
    let mut missing = 0;
    for item in items {
        let found = match item.kind {
            ItemKind::Book => {
                let ids = [item.book_id.clone().unwrap_or_default()];
                book_entries(conn, library_id, &ids)?.pop()
            }
            ItemKind::Row | ItemKind::Shelf => {
                let shelf = match &item.shelf_id {
                    Some(sid) => shelf_by_id(conn, library_id, sid)?,
                    None => None,
                };
                shelf.and_then(|s| match item.kind {
                    ItemKind::Shelf => Some(s.entry()),
                    _ => item
                        .shelf_row
                        .filter(|r| (1..=s.rows).contains(r))
                        .map(|r| s.row_entry(r)),
                })
            }
        };
        match found {
            Some(e) => entries.push(e),
            None => missing += 1,
        }
    }
    Ok(LabelEntries {
        entries,
        missing,
        shelf_name: batch.shelf_name,
    })
}

/// The labels chosen by books, by cabinet or by an earlier batch, in print order and
/// with the place of today.
///
/// The request has exactly one of `books`, `shelf` and `batch`. Books that do not exist
/// are left out of `books` and counted in `missing` for a batch.
#[utoipa::path(
    post,
    path = "/api/v1/labels/entries",
    tag = "labels",
    security(("bearer" = [])),
    request_body = EntriesRequest,
    responses(
        (status = 200, description = "The entries in order", body = LabelEntries),
        (status = 400, description = "bad_request: malformed JSON or wrong content type", body = ApiErrorBody),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: requires the member role", body = ApiErrorBody),
        (status = 404, description = "not_found: unknown shelf or batch", body = ApiErrorBody),
        (status = 413, description = "payload_too_large", body = ApiErrorBody),
        (status = 422, description = "validation: not exactly one of books, shelf and batch", body = ApiErrorBody),
    )
)]
pub async fn label_entries(
    State(state): State<AppState>,
    who: AuthUser,
    ApiJson(body): ApiJson<EntriesRequest>,
) -> ApiResult<Json<LabelEntries>> {
    who.require(Role::Member)?;
    let library_id = who.library_id.clone();
    let keys = [
        body.books.is_some(),
        body.shelf.is_some(),
        body.batch.is_some(),
    ];
    if keys.iter().filter(|k| **k).count() != 1 {
        return Err(ApiError::validation(
            "Give exactly one of books, shelf and batch",
        ));
    }
    let out = if let Some(ids) = body.books {
        if ids.is_empty() || ids.len() > MAX_ITEMS {
            return Err(ApiError::validation("books must contain 1 to 2000 ids"));
        }
        run(&state, move |c| {
            let entries = book_entries(c, &library_id, &ids)?;
            Ok(LabelEntries {
                missing: 0,
                entries,
                shelf_name: None,
            })
        })
        .await?
    } else if let Some(sel) = body.shelf {
        run(&state, move |c| {
            shelf_entries(c, &library_id, &sel)?.ok_or(BatchError::NotFound)
        })
        .await?
    } else {
        let id = body.batch.unwrap_or_default();
        run(&state, move |c| batch_entries(c, &library_id, &id)).await?
    };
    Ok(Json(out))
}
