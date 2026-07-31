use crate::models::{CrawlTask, ParsedDocument, RobotsCacheRow};
use chrono::{Duration as ChronoDuration, Utc};
use sqlx::{PgPool, Row};

#[derive(Clone)]
pub struct Db {
    pool: PgPool,
}

impl Db {
    pub async fn connect(database_url: &str) -> anyhow::Result<Self> {
        let pool = PgPool::connect(database_url).await?;
        Ok(Self { pool })
    }


    pub async fn claim_batch(&self, batch_size: i64) -> anyhow::Result<Vec<CrawlTask>> {
        let mut tx = self.pool.begin().await?;

        let rows = sqlx::query_as::<_, CrawlTask>(
            r#"
            SELECT id, source, target, cursor, attempts, max_attempts
            FROM crawl_queue
            WHERE status = 'pending' AND next_run_at <= now()
            ORDER BY priority DESC, next_run_at ASC
            LIMIT $1
            FOR UPDATE SKIP LOCKED
            "#,
        )
        .bind(batch_size)
        .fetch_all(&mut *tx)
        .await?;

        if !rows.is_empty() {
            let ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
            sqlx::query("UPDATE crawl_queue SET status = 'in_progress', updated_at = now() WHERE id = ANY($1)")
                .bind(&ids)
                .execute(&mut *tx)
                .await?;
        }

        tx.commit().await?;
        Ok(rows)
    }

    pub async fn mark_done(&self, task_id: i64) -> anyhow::Result<()> {
        sqlx::query("UPDATE crawl_queue SET status = 'done', updated_at = now() WHERE id = $1")
            .bind(task_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }


    pub async fn mark_failed(&self, task: &CrawlTask, error: &str) -> anyhow::Result<()> {
        let attempts = task.attempts + 1;
        if attempts >= task.max_attempts {
            sqlx::query(
                "UPDATE crawl_queue SET status = 'failed', attempts = $2, last_error = $3, updated_at = now() WHERE id = $1",
            )
            .bind(task.id)
            .bind(attempts)
            .bind(error)
            .execute(&self.pool)
            .await?;
            return Ok(());
        }

        let backoff_secs = 2i64.pow(attempts.min(8) as u32); // capped exponential backoff
        let next_run = Utc::now() + ChronoDuration::seconds(backoff_secs);

        sqlx::query(
            r#"
            UPDATE crawl_queue
            SET status = 'pending', attempts = $2, last_error = $3, next_run_at = $4, updated_at = now()
            WHERE id = $1
            "#,
        )
        .bind(task.id)
        .bind(attempts)
        .bind(error)
        .bind(next_run)
        .execute(&self.pool)
        .await?;
        Ok(())
    }


    pub async fn enqueue_next_page(
        &self,
        source: &str,
        target: &str,
        cursor: Option<&str>,
        crawl_delay_ms: i64,
    ) -> anyhow::Result<()> {
        let next_run = Utc::now() + ChronoDuration::milliseconds(crawl_delay_ms);
        sqlx::query(
            r#"
            INSERT INTO crawl_queue (source, target, cursor, next_run_at)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (source, target, cursor) DO NOTHING
            "#,
        )
        .bind(source)
        .bind(target)
        .bind(cursor)
        .bind(next_run)
        .execute(&self.pool)
        .await?;
        Ok(())
    }


    pub async fn seed(&self, source: &str, target: &str, priority: i16) -> anyhow::Result<()> {
        sqlx::query(
            r#"
            INSERT INTO crawl_queue (source, target, cursor, priority)
            VALUES ($1, $2, NULL, $3)
            ON CONFLICT (source, target, cursor) DO NOTHING
            "#,
        )
        .bind(source)
        .bind(target)
        .bind(priority)
        .execute(&self.pool)
        .await?;
        Ok(())
    }


    pub async fn upsert_document(
        &self,
        doc: &ParsedDocument,
        content_hash: &str,
    ) -> anyhow::Result<bool> {
        let result = sqlx::query(
            r#"
            INSERT INTO documents
                (source, source_id, url, title, authors, published_at, language, tags, content, content_hash, citation_count, star_count, raw_metadata)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
            ON CONFLICT (source, source_id) DO UPDATE SET
                title = EXCLUDED.title,
                authors = EXCLUDED.authors,
                language = EXCLUDED.language,
                tags = EXCLUDED.tags,
                content = EXCLUDED.content,
                content_hash = EXCLUDED.content_hash,
                citation_count = EXCLUDED.citation_count,
                star_count = EXCLUDED.star_count,
                raw_metadata = EXCLUDED.raw_metadata,
                updated_at = now()
            WHERE documents.content_hash IS DISTINCT FROM EXCLUDED.content_hash
               OR documents.star_count IS DISTINCT FROM EXCLUDED.star_count
               OR documents.citation_count IS DISTINCT FROM EXCLUDED.citation_count
            "#,
        )
        .bind(&doc.source)
        .bind(&doc.source_id)
        .bind(&doc.url)
        .bind(&doc.title)
        .bind(&doc.authors)
        .bind(doc.published_at)
        .bind(&doc.language)
        .bind(&doc.tags)
        .bind(&doc.content)
        .bind(content_hash)
        .bind(doc.citation_count)
        .bind(doc.star_count)
        .bind(&doc.raw_metadata)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    #[allow(dead_code)]
    pub async fn content_hash_exists(&self, content_hash: &str) -> anyhow::Result<bool> {
        let row = sqlx::query("SELECT 1 FROM documents WHERE content_hash = $1")
            .bind(content_hash)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.is_some())
    }

    pub async fn get_robots_cache(&self, host: &str) -> anyhow::Result<Option<RobotsCacheRow>> {
        let row = sqlx::query_as::<_, RobotsCacheRow>(
            "SELECT host, crawl_delay_ms, disallow_rules, fetched_at FROM robots_cache WHERE host = $1",
        )
        .bind(host)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row)
    }

    pub async fn upsert_robots_cache(
        &self,
        host: &str,
        crawl_delay_ms: i32,
        disallow_rules: &[String],
    ) -> anyhow::Result<()> {
        sqlx::query(
            r#"
            INSERT INTO robots_cache (host, crawl_delay_ms, disallow_rules, fetched_at)
            VALUES ($1, $2, $3, now())
            ON CONFLICT (host) DO UPDATE
            SET crawl_delay_ms = EXCLUDED.crawl_delay_ms,
                disallow_rules = EXCLUDED.disallow_rules,
                fetched_at = EXCLUDED.fetched_at
            "#,
        )
        .bind(host)
        .bind(crawl_delay_ms)
        .bind(disallow_rules)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Handy for a quick /health-style check from the CLI (`crawler status`).
    pub async fn queue_stats(&self) -> anyhow::Result<Vec<(String, i64)>> {
        let rows = sqlx::query("SELECT status::text, count(*) FROM crawl_queue GROUP BY status")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .into_iter()
            .map(|r| (r.get::<String, _>(0), r.get::<i64, _>(1)))
            .collect())
    }
}
