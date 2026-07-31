use anyhow::Result;
use document_store::DocumentStore;
use indexer::{sync_from_postgres, IndexerWriter};
use std::path::PathBuf;
use std::time::Duration;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://ai_search:ai_search@localhost:5432/ai_search".into());
    let index_path = PathBuf::from(
        std::env::var("INDEX_PATH").unwrap_or_else(|_| "./data/index".into()),
    );
    let poll_interval = Duration::from_secs(
        std::env::var("INDEXER_POLL_INTERVAL_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(15),
    );

    tracing::info!(?index_path, "indexer-sync starting up");

    let store = DocumentStore::connect(&database_url).await?;
    let mut writer = IndexerWriter::open_or_create(&index_path)?;

    loop {


        let last_watermark = store
            .get_last_synced_watermark()
            .await
            .unwrap_or_else(|_| chrono::DateTime::UNIX_EPOCH);

        match sync_from_postgres(&store, &mut writer, last_watermark).await {
            Ok(new_watermark) if new_watermark > last_watermark => {
                if let Err(e) = store.set_last_synced_watermark(new_watermark).await {
                    tracing::error!(error = %e, "failed to persist sync watermark");
                }
                tracing::info!(from = %last_watermark, to = %new_watermark, "index sync complete");
            }
            Ok(_) => {
                tracing::debug!("no new or updated documents to index");
            }
            Err(e) => {
                tracing::error!(error = %e, "index sync failed, will retry next interval");
            }
        }

        tokio::time::sleep(poll_interval).await;
    }
}
