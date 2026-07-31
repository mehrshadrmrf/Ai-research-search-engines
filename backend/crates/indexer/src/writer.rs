use crate::keywords;
use crate::schema::{build_schema, Fields};
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use document_store::{DocumentRow, DocumentStore};
use std::path::Path;
use tantivy::directory::MmapDirectory;
use tantivy::{Index, IndexWriter, TantivyDocument, Term};


const WRITER_HEAP_BYTES: usize = 50_000_000;

const SYNC_BATCH_SIZE: i64 = 200;


const KEYWORDS_PER_DOCUMENT: usize = 8;

pub struct IndexerWriter {
    pub index: Index,
    pub fields: Fields,
    writer: IndexWriter,
}

impl IndexerWriter {

    pub fn open_or_create(path: &Path) -> Result<Self> {
        std::fs::create_dir_all(path)
            .with_context(|| format!("failed to create index directory {path:?}"))?;

        let (schema, fields) = build_schema();
        let dir = MmapDirectory::open(path)
            .with_context(|| format!("failed to open index directory {path:?}"))?;
        let index = Index::open_or_create(dir, schema)
            .context("failed to open or create Tantivy index")?;
        let writer = index
            .writer(WRITER_HEAP_BYTES)
            .context("failed to create Tantivy index writer")?;

        Ok(Self {
            index,
            fields,
            writer,
        })
    }


    pub fn upsert(&mut self, doc: &DocumentRow) -> Result<()> {
        let f = &self.fields;
        let id_str = doc.id.to_string();

        self.writer.delete_term(Term::from_field_text(f.id, &id_str));

        let title_lower = doc.title.to_lowercase();
        let authors_joined = doc.authors.join(", ");
        let tags_joined = doc.tags.join(", ");
        let keywords_joined = keywords::extract_keywords(&doc.content, KEYWORDS_PER_DOCUMENT).join(", ");

        let mut tdoc = TantivyDocument::default();
        tdoc.add_text(f.id, &id_str);
        tdoc.add_text(f.source, &doc.source);
        tdoc.add_text(f.source_id, &doc.source_id);
        tdoc.add_text(f.url, &doc.url);
        tdoc.add_text(f.title, &doc.title);
        tdoc.add_text(f.title_raw, &title_lower);
        tdoc.add_text(f.authors, &authors_joined);
        if let Some(lang) = &doc.language {
            tdoc.add_text(f.language, lang);
        }
        tdoc.add_text(f.tags, &tags_joined);
        tdoc.add_text(f.content, &doc.content);
        if let Some(published_at) = doc.published_at {
            tdoc.add_date(
                f.published_at,
                tantivy::DateTime::from_timestamp_secs(published_at.timestamp()),
            );
        }
        tdoc.add_u64(f.citation_count, doc.citation_count.max(0) as u64);
        tdoc.add_u64(f.star_count, doc.star_count.max(0) as u64);
        tdoc.add_u64(f.content_length, doc.content.chars().count() as u64);
        tdoc.add_text(f.summary, doc.summary.as_deref().unwrap_or(""));
        tdoc.add_text(f.keywords, &keywords_joined);

        self.writer
            .add_document(tdoc)
            .context("failed to add document to index")?;
        Ok(())
    }

    pub fn commit(&mut self) -> Result<()> {
        self.writer.commit().context("failed to commit index")?;
        Ok(())
    }
}


pub async fn sync_from_postgres(
    store: &DocumentStore,
    writer: &mut IndexerWriter,
    last_synced_watermark: DateTime<Utc>,
) -> Result<DateTime<Utc>> {
    let mut watermark = last_synced_watermark;

    loop {
        let batch = store.fetch_updated_since(watermark, SYNC_BATCH_SIZE).await?;
        if batch.is_empty() {
            break;
        }

        let batch_len = batch.len();
        for doc in &batch {
            writer.upsert(doc)?;
            watermark = watermark.max(doc.updated_at);
        }
        writer.commit()?;

        tracing::info!(count = batch_len, %watermark, "synced batch into index");

        if batch_len < SYNC_BATCH_SIZE as usize {
            break; 
        }
    }

    Ok(watermark)
}
