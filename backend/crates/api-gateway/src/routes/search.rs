use crate::filters::AdvancedFilters;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::str::FromStr;

pub fn router() -> Router<AppState> {
    Router::new().route("/search", get(search))
}

#[derive(Debug, Deserialize)]
pub struct SearchParams {

    q: String,

    mode: Option<String>,

    source: Option<String>,

    language: Option<String>,

    year_from: Option<i32>,
    year_to: Option<i32>,
    min_citations: Option<u64>,
    min_stars: Option<u64>,
    tag: Option<String>,
    #[serde(default = "default_limit")]
    limit: usize,
    #[serde(default)]
    offset: usize,

    #[serde(default = "default_true")]
    semantic: bool,
}

fn default_limit() -> usize {
    20
}

fn default_true() -> bool {
    true
}

const MAX_LIMIT: usize = 100;

const MAX_CANDIDATE_POOL: usize = 500;

const SEMANTIC_POOL_SIZE: usize = 50;

async fn search(
    State(state): State<AppState>,
    Query(params): Query<SearchParams>,
) -> impl IntoResponse {
    if params.q.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "query parameter 'q' must not be empty" })),
        )
            .into_response();
    }

    let mode_str = params.mode.as_deref().unwrap_or("full_text");
    let mode = match indexer::SearchMode::from_str(mode_str) {
        Ok(m) => m,
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "error": format!(
                        "unknown mode '{mode_str}', expected one of: full_text, prefix, wildcard, fuzzy"
                    )
                })),
            )
                .into_response();
        }
    };

    let limit = params.limit.clamp(1, MAX_LIMIT);

    let pool_size = (params.offset + limit).min(MAX_CANDIDATE_POOL);

    let advanced_filters = AdvancedFilters {
        year_from: params.year_from,
        year_to: params.year_to,
        min_citations: params.min_citations,
        min_stars: params.min_stars,
        tag: params.tag.clone(),
    };


        &params.q,
        mode,
        params.source.as_deref(),
        params.language.as_deref(),
        pool_size,
    );

    let mut results = match lexical {
        Ok(results) => results,
        Err(e) => {
            tracing::error!(error = %e, query = %params.q, "search failed");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "search failed" })),
            )
                .into_response();
        }
    };


    let mut semantic_scores: HashMap<String, f32> = HashMap::new();

    if params.semantic {
        let semantic_hits = state
            .semantic_client
            .search(&params.q, SEMANTIC_POOL_SIZE, params.source.as_deref())
            .await;

        let already_present: HashSet<(String, String)> = results
            .hits
            .iter()
            .map(|h| (h.source.clone(), h.source_id.clone()))
            .collect();

        for hit in &semantic_hits {
            semantic_scores.insert(
                ranking::semantic_key(&hit.source, &hit.source_id),
                hit.score,
            );


            let key = (hit.source.clone(), hit.source_id.clone());
            if !already_present.contains(&key) {
                match state.search_engine.get_by_source_id(&hit.source, &hit.source_id) {
                    Ok(Some(hydrated)) => results.hits.push(hydrated),
                    Ok(None) => {

                    }
                    Err(e) => {
                        tracing::warn!(error = %e, source = %hit.source, source_id = %hit.source_id, "failed to hydrate semantic-only hit");
                    }
                }
            }
        }
    }


    let filtered_hits = advanced_filters.apply(results.hits);

    let ranked = ranking::rerank(filtered_hits, &semantic_scores, &state.ranking_weights);
    let page: Vec<_> = ranked.into_iter().skip(params.offset).take(limit).collect();

    Json(json!({
        "query": params.q,
        "mode": mode_str,
        "total": results.total,
        "limit": limit,
        "offset": params.offset,
        "results": page,
    }))
    .into_response()
}
