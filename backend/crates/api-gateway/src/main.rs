mod config;
mod filters;
mod routes;
mod state;

use axum::Router;
use config::Config;
use document_store::DocumentStore;
use indexer::SearchEngine;
use state::AppState;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {

    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let config = Config::from_env();


    let search_engine = SearchEngine::open(&config.index_path)
        .expect("failed to open search index - check INDEX_PATH and permissions");

    let document_store = DocumentStore::connect(&config.database_url)
        .await
        .expect("failed to connect to Postgres - check DATABASE_URL");

    let state = AppState {
        search_engine: Arc::new(search_engine),
        ranking_weights: ranking::RankingWeights::from_env(),
        semantic_client: semantic_client::SemanticClient::from_env(),
        document_store: Arc::new(document_store),
    };

    let app = build_app(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    tracing::info!("api-gateway listening on {addr}");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind TCP listener");

    axum::serve(listener, app)
        .await
        .expect("server error");
}

fn build_app(state: AppState) -> Router {
    Router::new()
        .merge(routes::health::router())
        .merge(routes::search::router())
        .merge(routes::suggest::router())
        .merge(routes::recommendations::router())
        .merge(routes::duplicates::router())

        .layer(tower_http::catch_panic::CatchPanicLayer::new())
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    fn test_state() -> AppState {

        let dir = tempdir_for_test();
        let engine = SearchEngine::open(&dir).expect("failed to open test index");
        AppState {
            search_engine: Arc::new(engine),
            ranking_weights: ranking::RankingWeights::default(),

            semantic_client: semantic_client::SemanticClient::new(
                "http://127.0.0.1:1",
                std::time::Duration::from_millis(100),
            ),

            document_store: Arc::new(
                DocumentStore::connect_lazy("postgres://ai_search:ai_search@127.0.0.1:1/ai_search")
                    .expect("failed to build lazy pool"),
            ),
        }
    }

    fn tempdir_for_test() -> std::path::PathBuf {
        let mut path = std::env::temp_dir();
        path.push(format!("api-gateway-test-index-{}", uuid_like()));
        path
    }


    fn uuid_like() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    }

    #[tokio::test]
    async fn health_check_returns_ok() {
        let app = build_app(test_state());
        let response = app
            .oneshot(Request::builder().uri("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn search_requires_nonempty_query() {
        let app = build_app(test_state());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/search?q=")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn search_on_empty_index_returns_zero_results() {
        let app = build_app(test_state());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/search?q=transformer")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }
}
