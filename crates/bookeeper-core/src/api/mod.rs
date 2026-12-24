use axum::{routing::get, Json, Router};

use crate::{error::ApiError, state::AppState};

pub mod annotations;
pub mod audit;
pub mod auth;
pub mod backup;
pub mod book_files;
pub mod books;
pub mod books_search;
pub mod confirm;
pub mod covers;
pub mod devices;
pub mod ebook_files;
pub mod facets;
pub mod health;
pub mod invites;
pub mod isbn_index;
pub mod label_batches;
pub mod labels;
pub mod loans;
pub mod lookup;
pub mod pairing;
pub mod positions;
pub mod readers;
pub mod reading;
pub mod rooms;
pub mod server;
pub mod setup;
pub mod shelves;
pub mod stats;
pub mod tags;
pub mod transfer;
pub mod users;
pub mod util;
pub mod wishlist;

async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(crate::openapi::openapi())
}

async fn fallback() -> ApiError {
    ApiError::not_found()
}

async fn method_not_allowed_fallback() -> ApiError {
    ApiError::method_not_allowed()
}

pub fn router(state: AppState) -> Router {
    // Startup sweep of uploaded files nobody attached (once an hour at most).
    ebook_files::maybe_sweep(&state);
    Router::new()
        .route("/api/v1/health", get(health::health))
        .route("/api/v1/server", get(server::server_info))
        .merge(setup::routes())
        .merge(auth::routes())
        .merge(pairing::routes())
        .merge(devices::routes())
        .merge(users::routes())
        .merge(invites::routes())
        .merge(isbn_index::routes())
        .merge(books::routes())
        .merge(facets::routes())
        .merge(books_search::routes())
        .merge(reading::routes())
        .merge(readers::routes())
        .merge(tags::routes())
        .merge(rooms::routes())
        .merge(shelves::routes())
        .merge(audit::routes())
        .merge(loans::routes())
        .merge(wishlist::routes())
        .merge(stats::routes())
        .merge(lookup::routes())
        .merge(covers::routes())
        .merge(ebook_files::routes())
        .merge(book_files::routes())
        .merge(positions::routes())
        .merge(annotations::routes())
        .merge(transfer::routes())
        .merge(confirm::routes())
        .merge(backup::routes())
        .merge(labels::routes())
        .merge(label_batches::routes())
        .route("/api/v1/openapi.json", get(openapi_json))
        .fallback(fallback)
        .method_not_allowed_fallback(method_not_allowed_fallback)
        .with_state(state)
}
