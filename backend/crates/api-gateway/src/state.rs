use document_store::DocumentStore;
use indexer::SearchEngine;
use ranking::RankingWeights;
use semantic_client::SemanticClient;
use std::sync::Arc;


#[derive(Clone)]
pub struct AppState {
    pub search_engine: Arc<SearchEngine>,

    pub ranking_weights: RankingWeights,

    pub semantic_client: SemanticClient,

    pub document_store: Arc<DocumentStore>,
}
