use crate::state::AppState;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};


pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/", get(root))
}

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "api-gateway",
        "phase": 1
    }))
}

async fn root() -> Json<Value> {
    Json(json!({
        "message": "AI Research Search Engine - api-gateway is running"
    }))
}
