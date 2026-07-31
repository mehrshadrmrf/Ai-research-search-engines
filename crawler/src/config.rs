use std::env;
use std::time::Duration;


#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub user_agent: String,
    pub http_timeout: Duration,
    pub max_concurrent_fetches: usize,

    pub poll_interval: Duration,

    pub batch_size: i64,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgres://ai_search:ai_search@localhost:5432/ai_search".into()),
            user_agent: env::var("CRAWLER_USER_AGENT").unwrap_or_else(|_| {
                "AIResearchSearchEngineBot/0.1 (+https://example.com/bot-info)".into()
            }),
            http_timeout: Duration::from_secs(
                env::var("CRAWLER_HTTP_TIMEOUT_SECS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(20),
            ),
            max_concurrent_fetches: env::var("CRAWLER_MAX_CONCURRENCY")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(4),
            poll_interval: Duration::from_secs(
                env::var("CRAWLER_POLL_INTERVAL_SECS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(10),
            ),
            batch_size: env::var("CRAWLER_BATCH_SIZE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(10),
        })
    }
}
