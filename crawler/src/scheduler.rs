use crate::config::Config;
use crate::db::Db;
use crate::dedup;
use crate::fetcher::Fetcher;
use crate::parsers;
use tokio::time::sleep;


pub async fn run(config: Config, db: Db, fetcher: Fetcher) -> anyhow::Result<()> {
    loop {
        let tasks = db.claim_batch(config.batch_size).await?;

        if tasks.is_empty() {
            tracing::debug!("no due tasks, sleeping");
            sleep(config.poll_interval).await;
            continue;
        }

        tracing::info!(count = tasks.len(), "claimed batch of crawl tasks");

        let semaphore = std::sync::Arc::new(tokio::sync::Semaphore::new(config.max_concurrent_fetches));
        let mut handles = Vec::new();

        for task in tasks {
            let db = db.clone();
            let fetcher = fetcher.clone();
            let permit = semaphore.clone().acquire_owned().await?;

            handles.push(tokio::spawn(async move {
                let _permit = permit; 
                process_task(&db, &fetcher, &task).await
            }));
        }

        for handle in handles {
            if let Err(e) = handle.await {
                tracing::error!(error = %e, "crawl task panicked");
            }
        }
    }
}

async fn process_task(db: &Db, fetcher: &Fetcher, task: &crate::models::CrawlTask) {
    let Some(parser) = parsers::get_parser(&task.source) else {
        tracing::error!(source = %task.source, "no parser registered for source");
        let _ = db.mark_failed(task, "no parser registered for this source").await;
        return;
    };

    let result = parser
        .fetch_page(fetcher, &task.target, task.cursor.as_deref())
        .await;

    match result {
        Ok(outcome) => {
            let mut inserted = 0u32;
            let mut skipped = 0u32;

            for doc in &outcome.documents {
                let hash = dedup::content_hash(&doc.title, &doc.content);

                match db.upsert_document(doc, &hash).await {
                    Ok(true) => inserted += 1,
                    Ok(false) => skipped += 1,
                    Err(e) => tracing::error!(error = %e, source_id = %doc.source_id, "failed to store document"),
                }
            }

            tracing::info!(
                source = %task.source,
                target = %task.target,
                inserted,
                skipped,
                "processed page"
            );

            if let Some(next_cursor) = outcome.next_cursor {

                let _ = db
                    .enqueue_next_page(&task.source, &task.target, Some(&next_cursor), 500)
                    .await;
            }

            let _ = db.mark_done(task.id).await;
        }
        Err(e) => {
            tracing::warn!(source = %task.source, target = %task.target, error = %e, "task failed");
            let _ = db.mark_failed(task, &e.to_string()).await;
        }
    }
}
