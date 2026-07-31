use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;


#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CrawlTask {
    pub id: i64,
    pub source: String,
    pub target: String,
    pub cursor: Option<String>,
    pub attempts: i32,
    pub max_attempts: i32,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedDocument {
    pub source: String,
    pub source_id: String,
    pub url: String,
    pub title: String,
    pub authors: Vec<String>,
    pub published_at: Option<DateTime<Utc>>,
    pub language: Option<String>,
    pub tags: Vec<String>,
    pub content: String,

    pub citation_count: i64,
    pub star_count: i64,
    pub raw_metadata: serde_json::Value,
}


pub struct FetchOutcome {
    pub documents: Vec<ParsedDocument>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct RobotsCacheRow {
    pub host: String,
    pub crawl_delay_ms: i32,
    pub disallow_rules: Vec<String>,
    pub fetched_at: DateTime<Utc>,
}


pub type JsonValue = Json<serde_json::Value>;
