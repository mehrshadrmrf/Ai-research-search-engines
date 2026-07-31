use crate::state::AppState;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

pub fn router() -> Router<AppState> {
    Router::new().route("/suggest", get(suggest))
}

#[derive(Debug, Deserialize)]
pub struct SuggestParams {
    q: String,
    #[serde(default = "default_limit")]
    limit: usize,
}

fn default_limit() -> usize {
    8
}

const MAX_LIMIT: usize = 20;
const SPELL_CORRECTION_MAX_DISTANCE: usize = 2;


async fn suggest(
    State(state): State<AppState>,
    Query(params): Query<SuggestParams>,
) -> impl IntoResponse {
    let query = params.q.trim();
    if query.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "query parameter 'q' must not be empty" })),
        )
            .into_response();
    }

    let limit = params.limit.clamp(1, MAX_LIMIT);

    let prefix_matches = state.search_engine.suggest_prefix(query, limit);
    let prefix_matches = match prefix_matches {
        Ok(matches) => matches,
        Err(e) => {
            tracing::error!(error = %e, query, "suggest_prefix failed");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "suggestion lookup failed" })),
            )
                .into_response();
        }
    };

    let mut did_you_mean: Option<String> = None;
    if prefix_matches.is_empty() {

        if let Some(last_word) = query.split_whitespace().last() {
            match state
                .search_engine
                .spell_correct(last_word, SPELL_CORRECTION_MAX_DISTANCE, 1)
            {
                Ok(corrections) => {
                    did_you_mean = corrections.into_iter().next().map(|c| c.term);
                }
                Err(e) => {
                    tracing::warn!(error = %e, query, "spell_correct failed, omitting suggestion");
                }
            }
        }
    }

    Json(json!({
        "query": query,
        "suggestions": prefix_matches,
        "did_you_mean": did_you_mean,
    }))
    .into_response()
}
