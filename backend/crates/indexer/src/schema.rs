use tantivy::schema::{Schema, FAST, INDEXED, STORED, STRING, TEXT};

#[derive(Debug, Clone, Copy)]
pub struct Fields {

    pub id: tantivy::schema::Field,
    pub source: tantivy::schema::Field,
    pub source_id: tantivy::schema::Field,
    pub url: tantivy::schema::Field,
    pub title: tantivy::schema::Field,

    pub title_raw: tantivy::schema::Field,
    pub authors: tantivy::schema::Field,
    pub language: tantivy::schema::Field,
    pub tags: tantivy::schema::Field,
    pub content: tantivy::schema::Field,
    pub published_at: tantivy::schema::Field,

    pub citation_count: tantivy::schema::Field,
    pub star_count: tantivy::schema::Field,

    pub content_length: tantivy::schema::Field,

    pub summary: tantivy::schema::Field,

    pub keywords: tantivy::schema::Field,
}

pub fn build_schema() -> (Schema, Fields) {
    let mut builder = Schema::builder();

    let id = builder.add_text_field("id", STRING | STORED);
    let source = builder.add_text_field("source", STRING | STORED | FAST);
    let source_id = builder.add_text_field("source_id", STRING | STORED);
    let url = builder.add_text_field("url", STORED);
    let title = builder.add_text_field("title", TEXT | STORED);
    let title_raw = builder.add_text_field("title_raw", STRING);
    let authors = builder.add_text_field("authors", TEXT | STORED);
    let language = builder.add_text_field("language", STRING | STORED | FAST);
    let tags = builder.add_text_field("tags", TEXT | STORED);
    let content = builder.add_text_field("content", TEXT | STORED);
    let published_at = builder.add_date_field("published_at", STORED | FAST | INDEXED);
    let citation_count = builder.add_u64_field("citation_count", STORED | FAST);
    let star_count = builder.add_u64_field("star_count", STORED | FAST);
    let content_length = builder.add_u64_field("content_length", STORED | FAST);
    let summary = builder.add_text_field("summary", STORED);
    let keywords = builder.add_text_field("keywords", TEXT | STORED);

    let schema = builder.build();
    let fields = Fields {
        id,
        source,
        source_id,
        url,
        title,
        title_raw,
        authors,
        language,
        tags,
        content,
        published_at,
        citation_count,
        star_count,
        content_length,
        summary,
        keywords,
    };

    (schema, fields)
}
