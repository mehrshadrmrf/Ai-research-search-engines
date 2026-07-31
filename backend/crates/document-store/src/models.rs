use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
pub struct DocumentRow {
    pub id: i64,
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

    pub updated_at: DateTime<Utc>,

    pub summary: Option<String>,
}


#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
pub struct RelatedDocument {
    pub source: String,
    pub source_id: String,
    pub title: String,
    pub url: String,
    pub authors: Vec<String>,
}


#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
pub struct DuplicatePair {
    pub document_title: String,
    pub document_url: String,
    pub duplicate_of_title: String,
    pub duplicate_of_url: String,
    pub similarity: f32,
}
