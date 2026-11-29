use axum::{
    extract::{Path, State},
    routing::get,
    Json,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::{
    api::util::{now_secs, to_isbn13, ApiQuery},
    auth::{guard::AuthUser, Role},
    error::{ApiError, ApiErrorBody, ApiResult},
    lookup::{LookupReport, Metadata, ProviderStats, ProviderStatus, SourceStatus},
    state::AppState,
};

pub fn routes() -> axum::Router<AppState> {
    axum::Router::new()
        .route("/api/v1/lookup/isbn/{isbn}", get(lookup_isbn))
        .route("/api/v1/lookup/isbn/{isbn}/report", get(lookup_report))
        .route("/api/v1/lookup/stats", get(lookup_stats))
}

#[derive(utoipa::OpenApi)]
#[openapi(
    paths(lookup_isbn, lookup_report, lookup_stats),
    components(schemas(
        Metadata,
        ReportBody,
        ProviderStatus,
        SourceStatus,
        LookupStats,
        ProviderStats
    ))
)]
pub struct Doc;

#[derive(Debug, Deserialize)]
pub struct LookupQuery {
    #[serde(default)]
    fresh: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ReportQuery {
    #[serde(default)]
    fresh: Option<bool>,
    #[serde(default)]
    partial: Option<bool>,
}

/// How long a `partial=true` request waits for the search before answering.
const PARTIAL_WAIT: Duration = Duration::from_millis(800);

/// The report plus whether the search is over.
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[schema(as = LookupReportOut)]
pub struct ReportBody {
    #[serde(flatten)]
    report: LookupReport,
    /// False while some source is still `pending`.
    complete: bool,
}

/// Performance of the visible sources since the server started.
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct LookupStats {
    /// Unix seconds at which the counters started.
    since: i64,
    providers: Vec<ProviderStats>,
}

/// Merged book metadata from external providers.
#[utoipa::path(
    get,
    path = "/api/v1/lookup/isbn/{isbn}",
    tag = "lookup",
    security(("bearer" = [])),
    params(
        ("isbn" = String, Path, description = "ISBN-13 or ISBN-10, hyphens allowed"),
        ("fresh" = Option<bool>, Query, description = "Skip the cache and refresh it"),
    ),
    responses(
        (status = 200, description = "Metadata", body = Metadata),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 404, description = "isbn_not_found: no provider knows the ISBN", body = ApiErrorBody),
        (status = 422, description = "validation: invalid ISBN", body = ApiErrorBody),
    )
)]
pub async fn lookup_isbn(
    State(state): State<AppState>,
    _who: AuthUser,
    Path(isbn): Path<String>,
    ApiQuery(q): ApiQuery<LookupQuery>,
) -> ApiResult<Json<Metadata>> {
    let isbn13 = to_isbn13(&isbn).ok_or_else(|| ApiError::validation("Invalid ISBN"))?;
    state
        .lookup
        .lookup(&isbn13, q.fresh.unwrap_or(false), now_secs())
        .await
        .map(Json)
        .ok_or_else(|| {
            ApiError::coded(
                axum::http::StatusCode::NOT_FOUND,
                "isbn_not_found",
                "No provider knows this ISBN",
            )
        })
}

/// Merged book metadata plus the status of each visible source.
#[utoipa::path(
    get,
    path = "/api/v1/lookup/isbn/{isbn}/report",
    tag = "lookup",
    security(("bearer" = [])),
    params(
        ("isbn" = String, Path, description = "ISBN-13 or ISBN-10, hyphens allowed"),
        ("fresh" = Option<bool>, Query, description = "Skip the cache and refresh it"),
        ("partial" = Option<bool>, Query, description = "Answer after at most 800 ms with the sources that arrived; the others are pending"),
    ),
    responses(
        (status = 200, description = "Metadata (null when unknown), source statuses and whether the search is complete", body = ReportBody),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 404, description = "not_found: unknown route; an unknown ISBN is a 200 with metadata null", body = ApiErrorBody),
        (status = 422, description = "validation: invalid ISBN", body = ApiErrorBody),
    )
)]
pub async fn lookup_report(
    State(state): State<AppState>,
    _who: AuthUser,
    Path(isbn): Path<String>,
    ApiQuery(q): ApiQuery<ReportQuery>,
) -> ApiResult<Json<ReportBody>> {
    let isbn13 = to_isbn13(&isbn).ok_or_else(|| ApiError::validation("Invalid ISBN"))?;
    let wait = if q.partial.unwrap_or(false) {
        PARTIAL_WAIT
    } else {
        Duration::MAX
    };
    let r = state
        .lookup
        .lookup_partial(&isbn13, q.fresh.unwrap_or(false), now_secs(), wait)
        .await;
    Ok(Json(ReportBody {
        report: r.report,
        complete: r.complete,
    }))
}

/// Calls and results of each visible source since the server started.
#[utoipa::path(
    get,
    path = "/api/v1/lookup/stats",
    tag = "lookup",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "Per-source performance", body = LookupStats),
        (status = 401, description = "unauthorized, token_expired or device_revoked", body = ApiErrorBody),
        (status = 403, description = "forbidden: guests cannot read it", body = ApiErrorBody),
    )
)]
pub async fn lookup_stats(
    State(state): State<AppState>,
    who: AuthUser,
) -> ApiResult<Json<LookupStats>> {
    who.require(Role::Member)?;
    let now = now_secs();
    Ok(Json(LookupStats {
        since: state.lookup.since(),
        providers: state.lookup.stats(now),
    }))
}
