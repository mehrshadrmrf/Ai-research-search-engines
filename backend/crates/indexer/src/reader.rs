use crate::schema::{build_schema, Fields};
use anyhow::{Context, Result};
use serde::Serialize;
use std::path::Path;
use tantivy::collector::{Count, MultiCollector, TopDocs};
use tantivy::query::{BooleanQuery, FuzzyTermQuery, Occur, Query, QueryParser, RegexQuery};
use tantivy::schema::Value;
use tantivy::{Index, IndexReader, ReloadPolicy, TantivyDocument, Term};


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMode {

    FullText,

    Prefix,

    Wildcard,

    Fuzzy,
}

impl std::str::FromStr for SearchMode {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "full_text" | "" => Ok(SearchMode::FullText),
            "prefix" => Ok(SearchMode::Prefix),
            "wildcard" => Ok(SearchMode::Wildcard),
            "fuzzy" => Ok(SearchMode::Fuzzy),
            other => anyhow::bail!("unknown search mode: {other}"),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub id: String,
    pub source: String,
    pub source_id: String,
    pub url: String,
    pub title: String,
    pub authors: Vec<String>,
    pub tags: Vec<String>,
    pub language: Option<String>,
    pub snippet: String,

    pub score: f32,
    pub published_at: Option<String>,
    pub citation_count: u64,
    pub star_count: u64,
    pub content_length: u64,

    pub summary: String,

    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResults {
    pub total: usize,
    pub hits: Vec<SearchHit>,
}

pub struct SearchEngine {
    index: Index,
    reader: IndexReader,
    fields: Fields,
}

impl SearchEngine {

    pub fn open(path: &Path) -> Result<Self> {
        std::fs::create_dir_all(path)
            .with_context(|| format!("failed to create index directory {path:?}"))?;

        let (schema, fields) = build_schema();
        let dir = tantivy::directory::MmapDirectory::open(path)
            .with_context(|| format!("failed to open index directory {path:?}"))?;
        let index = open_or_create_with_retry(dir, schema)
            .context("failed to open or create Tantivy index for reading")?;

        let reader = index
            .reader_builder()
            .reload_policy(ReloadPolicy::OnCommitWithDelay)
            .try_into()
            .context("failed to build index reader")?;

        Ok(Self {
            index,
            reader,
            fields,
        })
    }

    pub fn search(
        &self,
        query_str: &str,
        mode: SearchMode,
        source_filter: Option<&str>,
        language_filter: Option<&str>,
        pool_size: usize,
    ) -> Result<SearchResults> {
        let searcher = self.reader.searcher();
        let f = &self.fields;

        let content_query = self.build_query(query_str, mode)?;


        let mut clauses: Vec<(Occur, Box<dyn Query>)> = vec![(Occur::Must, content_query)];
        if let Some(source) = source_filter.filter(|s| !s.is_empty()) {
            clauses.push((
                Occur::Must,
                Box::new(tantivy::query::TermQuery::new(
                    Term::from_field_text(f.source, source),
                    tantivy::schema::IndexRecordOption::Basic,
                )),
            ));
        }
        if let Some(language) = language_filter.filter(|l| !l.is_empty()) {
            clauses.push((
                Occur::Must,
                Box::new(tantivy::query::TermQuery::new(
                    Term::from_field_text(f.language, language),
                    tantivy::schema::IndexRecordOption::Basic,
                )),
            ));
        }
        let query: Box<dyn Query> = if clauses.len() == 1 {
            clauses.into_iter().next().unwrap().1
        } else {
            Box::new(BooleanQuery::new(clauses))
        };

        let mut collectors = MultiCollector::new();
        let count_handle = collectors.add_collector(Count);
        let topdocs_handle = collectors.add_collector(TopDocs::with_limit(pool_size));

        let mut multi_result = searcher.search(&*query, &collectors)?;
        let total = count_handle.extract(&mut multi_result);
        let top_docs = topdocs_handle.extract(&mut multi_result);

        let snippet_generator =
            tantivy::SnippetGenerator::create(&searcher, &*query, f.content).ok();

        let mut hits = Vec::with_capacity(top_docs.len());
        for (score, address) in top_docs {
            let doc: TantivyDocument = searcher.doc(address)?;
            let snippet = snippet_generator
                .as_ref()
                .map(|gen| gen.snippet_from_doc(&doc).to_html())
                .unwrap_or_default();
            hits.push(doc_to_hit(&doc, f, score, snippet));
        }

        Ok(SearchResults { total, hits })
    }


    pub fn get_by_source_id(&self, source: &str, source_id: &str) -> Result<Option<SearchHit>> {
        let searcher = self.reader.searcher();
        let f = &self.fields;

        let query = BooleanQuery::new(vec![
            (
                Occur::Must,
                Box::new(tantivy::query::TermQuery::new(
                    Term::from_field_text(f.source, source),
                    tantivy::schema::IndexRecordOption::Basic,
                )) as Box<dyn Query>,
            ),
            (
                Occur::Must,
                Box::new(tantivy::query::TermQuery::new(
                    Term::from_field_text(f.source_id, source_id),
                    tantivy::schema::IndexRecordOption::Basic,
                )) as Box<dyn Query>,
            ),
        ]);

        let top_docs = searcher.search(&query, &TopDocs::with_limit(1))?;
        let Some((_score, address)) = top_docs.into_iter().next() else {
            return Ok(None);
        };

        let doc: TantivyDocument = searcher.doc(address)?;

        Ok(Some(doc_to_hit(&doc, f, 0.0, String::new())))
    }


    pub fn suggest_prefix(&self, prefix: &str, limit: usize) -> Result<Vec<crate::suggest::TermSuggestion>> {
        crate::suggest::suggest_prefix(&self.index, &self.reader, &self.fields, prefix, limit)
    }


    pub fn spell_correct(
        &self,
        word: &str,
        max_distance: usize,
        limit: usize,
    ) -> Result<Vec<crate::suggest::TermSuggestion>> {
        crate::suggest::spell_correct(&self.index, &self.reader, &self.fields, word, max_distance, limit)
    }

    fn build_query(&self, query_str: &str, mode: SearchMode) -> Result<Box<dyn Query>> {
        let f = &self.fields;
        match mode {
            SearchMode::FullText => {
                let mut parser =
                    QueryParser::for_index(&self.index, vec![f.title, f.content, f.authors, f.tags]);
                parser.set_field_boost(f.title, 2.0); 
                let query = parser
                    .parse_query(query_str)
                    .context("failed to parse full-text query")?;
                Ok(query)
            }
            SearchMode::Prefix => {
                let pattern = format!("{}.*", escape_regex(&query_str.to_lowercase()));
                let query = RegexQuery::from_pattern(&pattern, f.title_raw)
                    .context("failed to build prefix query")?;
                Ok(Box::new(query))
            }
            SearchMode::Wildcard => {
                let pattern = glob_to_regex(&query_str.to_lowercase());
                let query = RegexQuery::from_pattern(&pattern, f.title_raw)
                    .context("failed to build wildcard query")?;
                Ok(Box::new(query))
            }
            SearchMode::Fuzzy => {
                let subqueries: Vec<(Occur, Box<dyn Query>)> = query_str
                    .split_whitespace()
                    .map(|word| {
                        let term = Term::from_field_text(f.title, &word.to_lowercase());
                        let q: Box<dyn Query> =
                            Box::new(FuzzyTermQuery::new(term, 2, true));
                        (Occur::Should, q)
                    })
                    .collect();
                if subqueries.is_empty() {
                    anyhow::bail!("empty fuzzy query");
                }
                Ok(Box::new(BooleanQuery::new(subqueries)))
            }
        }
    }
}


fn open_or_create_with_retry(
    dir: tantivy::directory::MmapDirectory,
    schema: tantivy::schema::Schema,
) -> Result<Index> {
    const MAX_ATTEMPTS: u32 = 10;
    const RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(300);

    let mut last_err = None;
    for attempt in 0..MAX_ATTEMPTS {
        match Index::open_or_create(dir.clone(), schema.clone()) {
            Ok(index) => return Ok(index),
            Err(e) => {
                tracing::warn!(attempt, error = %e, "index open/create attempt failed, retrying");
                last_err = Some(e);
                std::thread::sleep(RETRY_DELAY);
            }
        }
    }

    Err(anyhow::anyhow!(
        "failed to open or create Tantivy index after {MAX_ATTEMPTS} attempts: {}",
        last_err.map(|e| e.to_string()).unwrap_or_default()
    ))
}

fn doc_to_hit(doc: &TantivyDocument, f: &Fields, score: f32, snippet: String) -> SearchHit {
    SearchHit {
        id: get_text(doc, f.id),
        source: get_text(doc, f.source),
        source_id: get_text(doc, f.source_id),
        url: get_text(doc, f.url),
        title: get_text(doc, f.title),
        authors: split_joined(&get_text(doc, f.authors)),
        tags: split_joined(&get_text(doc, f.tags)),
        language: {
            let lang = get_text(doc, f.language);
            if lang.is_empty() { None } else { Some(lang) }
        },
        snippet,
        score,
        published_at: get_date(doc, f.published_at),
        citation_count: get_u64(doc, f.citation_count),
        star_count: get_u64(doc, f.star_count),
        content_length: get_u64(doc, f.content_length),
        summary: get_text(doc, f.summary),
        keywords: split_joined(&get_text(doc, f.keywords)),
    }
}

fn get_text(doc: &TantivyDocument, field: tantivy::schema::Field) -> String {
    doc.get_first(field)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

fn get_u64(doc: &TantivyDocument, field: tantivy::schema::Field) -> u64 {
    doc.get_first(field).and_then(|v| v.as_u64()).unwrap_or(0)
}


fn get_date(doc: &TantivyDocument, field: tantivy::schema::Field) -> Option<String> {
    let value = doc.get_first(field)?;
    let date = value.as_datetime()?;
    let secs = date.into_timestamp_secs();
    chrono::DateTime::from_timestamp(secs, 0).map(|dt| dt.to_rfc3339())
}

fn split_joined(s: &str) -> Vec<String> {
    if s.is_empty() {
        Vec::new()
    } else {
        s.split(", ").map(|p| p.to_string()).collect()
    }
}


fn escape_regex(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        if "\\.+*?()|[]{}^$".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn glob_to_regex(glob: &str) -> String {
    let mut out = String::with_capacity(glob.len() + 2);
    for c in glob.chars() {
        match c {
            '*' => out.push_str(".*"),
            '?' => out.push('.'),
            _ if "\\.+()|[]{}^$".contains(c) => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_translates_star_and_question_mark() {
        assert_eq!(glob_to_regex("trans*"), "trans.*");
        assert_eq!(glob_to_regex("tra?sformer"), "tra.sformer");
    }

    #[test]
    fn escape_regex_handles_special_chars() {
        assert_eq!(escape_regex("c++"), "c\\+\\+");
    }

    #[test]
    fn mode_from_str_parses_known_modes() {
        use std::str::FromStr;
        assert_eq!(SearchMode::from_str("prefix").unwrap(), SearchMode::Prefix);
        assert_eq!(SearchMode::from_str("").unwrap(), SearchMode::FullText);
        assert!(SearchMode::from_str("bogus").is_err());
    }
}
