use crate::state::AppState;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

pub fn router() -> Router<AppState> {
    Router::new().route("/recommendations", get(recommendations))
}

#[derive(Debug, Deserialize)]
pub struct RecommendationParams {
    source: String,
    source_id: String,
    #[serde(default = "default_limit")]
    limit: usize,
}

fn default_limit() -> usize {
    10
}

const MAX_LIMIT: usize = 30;

async fn recommendations(
    State(state): State<AppState>,
    Query(params): Query<RecommendationParams>,
) -> impl IntoResponse {
    let limit = params.limit.clamp(1, MAX_LIMIT);

    let document = state
        .document_store
        .get_by_source_and_source_id(&params.source, &params.source_id)
        .await;

    let document = match document {
        Ok(Some(doc)) => doc,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({
                    "error": format!("no document found for {}:{}", params.source, params.source_id)
                })),
            )
                .into_response();
        }
        Err(e) => {
            tracing::error!(error = %e, source = %params.source, source_id = %params.source_id, "failed to look up document");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "failed to look up document" })),
            )
                .into_response();
        }
    };


    let semantic_hits = state
        .semantic_client
        .recommend(&params.source, &params.source_id, limit)
        .await;

    let mut similar_documents = Vec::with_capacity(semantic_hits.len());
    for hit in &semantic_hits {
        match state.search_engine.get_by_source_id(&hit.source, &hit.source_id) {
            Ok(Some(hydrated)) => similar_documents.push(json!({
                "source": hydrated.source,
                "source_id": hydrated.source_id,
                "title": hydrated.title,
                "url": hydrated.url,
                "similarity": hit.score,
            })),
            Ok(None) => {}
            Err(e) => {
                tracing::warn!(error = %e, "failed to hydrate a similar-document recommendation");
            }
        }
    }


    let related_authors = state
        .document_store
        .find_related_by_authors(&document.authors, document.id, limit as i64)
        .await
        .unwrap_or_else(|e| {
            tracing::warn!(error = %e, "failed to fetch related-author documents");
            Vec::new()
        });

    Json(json!({
        "source": params.source,
        "source_id": params.source_id,
        "similar_documents": similar_documents,
        "related_authors": related_authors,
    }))
    .into_response()
}
