use crate::state::AppState;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

pub fn router() -> Router<AppState> {
    Router::new().route("/duplicates", get(duplicates))
}

#[derive(Debug, Deserialize)]
pub struct DuplicatesParams {
    #[serde(default = "default_limit")]
    limit: i64,
}

fn default_limit() -> i64 {
    50
}

const MAX_LIMIT: i64 = 200;


async fn duplicates(
    State(state): State<AppState>,
    Query(params): Query<DuplicatesParams>,
) -> impl IntoResponse {
    let limit = params.limit.clamp(1, MAX_LIMIT);

    match state.document_store.list_duplicate_candidates(limit).await {
        Ok(pairs) => Json(json!({ "duplicate_candidates": pairs })).into_response(),
        Err(e) => {
            tracing::error!(error = %e, "failed to list duplicate candidates");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "failed to list duplicate candidates" })),
            )
                .into_response()
        }
    }
}
