mod models;
pub use models::{DocumentRow, DuplicatePair, RelatedDocument};

use chrono::{DateTime, Utc};
use sqlx::PgPool;

#[derive(Clone)]
pub struct DocumentStore {
    pool: PgPool,
}

impl DocumentStore {
    pub async fn connect(database_url: &str) -> anyhow::Result<Self> {
        let pool = PgPool::connect(database_url).await?;
        Ok(Self { pool })
    }

    pub fn connect_lazy(database_url: &str) -> anyhow::Result<Self> {
        let pool = sqlx::postgres::PgPoolOptions::new().connect_lazy(database_url)?;
        Ok(Self { pool })
    }

    pub fn from_pool(pool: PgPool) -> Self {
        Self { pool }
    }


    pub async fn fetch_updated_since(
        &self,
        since: DateTime<Utc>,
        limit: i64,
    ) -> anyhow::Result<Vec<DocumentRow>> {
        let rows = sqlx::query_as::<_, DocumentRow>(
            r#"
            SELECT id, source, source_id, url, title, authors, published_at, language, tags, content,
                   citation_count, star_count, updated_at, summary
            FROM documents
            WHERE updated_at > $1
            ORDER BY updated_at ASC, id ASC
            LIMIT $2
            "#,
        )
        .bind(since)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }

    pub async fn count(&self) -> anyhow::Result<i64> {
        let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM documents")
            .fetch_one(&self.pool)
            .await?;
        Ok(count)
    }

    pub async fn get_last_synced_watermark(&self) -> anyhow::Result<DateTime<Utc>> {
        let (ts,): (DateTime<Utc>,) =
            sqlx::query_as("SELECT last_synced_updated_at FROM indexer_state WHERE id = 1")
                .fetch_one(&self.pool)
                .await?;
        Ok(ts)
    }

    pub async fn set_last_synced_watermark(&self, ts: DateTime<Utc>) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE indexer_state SET last_synced_updated_at = $1, last_synced_at = now() WHERE id = 1",
        )
        .bind(ts)
        .execute(&self.pool)
        .await?;
        Ok(())
    }


    pub async fn get_by_source_and_source_id(
        &self,
        source: &str,
        source_id: &str,
    ) -> anyhow::Result<Option<DocumentRow>> {
        let row = sqlx::query_as::<_, DocumentRow>(
            r#"
            SELECT id, source, source_id, url, title, authors, published_at, language, tags, content,
                   citation_count, star_count, updated_at, summary
            FROM documents
            WHERE source = $1 AND source_id = $2
            "#,
        )
        .bind(source)
        .bind(source_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row)
    }

    pub async fn find_related_by_authors(
        &self,
        authors: &[String],
        exclude_id: i64,
        limit: i64,
    ) -> anyhow::Result<Vec<RelatedDocument>> {
        if authors.is_empty() {
            return Ok(Vec::new());
        }

        let rows = sqlx::query_as::<_, RelatedDocument>(
            r#"
            SELECT source, source_id, title, url, authors
            FROM documents
            WHERE authors && $1 AND id != $2
            ORDER BY (citation_count + star_count) DESC, published_at DESC NULLS LAST
            LIMIT $3
            "#,
        )
        .bind(authors)
        .bind(exclude_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }

    pub async fn list_duplicate_candidates(&self, limit: i64) -> anyhow::Result<Vec<DuplicatePair>> {
        let rows = sqlx::query_as::<_, DuplicatePair>(
            r#"
            SELECT
                d1.title AS document_title, d1.url AS document_url,
                d2.title AS duplicate_of_title, d2.url AS duplicate_of_url,
                dc.similarity
            FROM duplicate_candidates dc
            JOIN documents d1 ON d1.id = dc.document_id
            JOIN documents d2 ON d2.id = dc.duplicate_of_id
            ORDER BY dc.detected_at DESC
            LIMIT $1
            "#,
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }
}
