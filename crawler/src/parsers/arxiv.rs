use super::Parser;
use crate::fetcher::Fetcher;
use crate::models::{FetchOutcome, ParsedDocument};
use anyhow::Result;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use serde_json::json;

const PAGE_SIZE: u32 = 50;
const API_BASE: &str = "http://export.arxiv.org/api/query";


#[derive(Default)]
pub struct ArxivParser;

#[async_trait]
impl Parser for ArxivParser {
    fn source_name(&self) -> &'static str {
        "arxiv"
    }

    async fn fetch_page(
        &self,
        fetcher: &Fetcher,
        target: &str,
        cursor: Option<&str>,
    ) -> Result<FetchOutcome> {
        let start: u32 = cursor.and_then(|c| c.parse().ok()).unwrap_or(0);

        let url = format!(
            "{API_BASE}?search_query={}&start={start}&max_results={PAGE_SIZE}&sortBy=submittedDate&sortOrder=descending",
            urlencoding_query(target),
        );

        let body = fetcher.get_text(&url).await?;
        let entries = parse_atom_feed(&body)?;

        let documents = entries
            .into_iter()
            .map(|e| e.into_parsed_document())
            .collect::<Vec<_>>();


        let next_cursor = if documents.len() as u32 == PAGE_SIZE {
            Some((start + PAGE_SIZE).to_string())
        } else {
            None
        };

        Ok(FetchOutcome {
            documents,
            next_cursor,
        })
    }
}

fn urlencoding_query(q: &str) -> String {

    q.replace(' ', "+")
        .replace(':', "%3A")
        .replace('"', "%22")
}

struct ArxivEntry {
    id: String,
    title: String,
    summary: String,
    authors: Vec<String>,
    published: Option<String>,
    categories: Vec<String>,
    link: String,
}

impl ArxivEntry {
    fn into_parsed_document(self) -> ParsedDocument {
        let published_at = self
            .published
            .as_deref()
            .and_then(|p| DateTime::parse_from_rfc3339(p).ok())
            .map(|dt| dt.with_timezone(&Utc));

        ParsedDocument {
            source: "arxiv".to_string(),
            source_id: self.id.clone(),
            url: if self.link.is_empty() {
                format!("https://arxiv.org/abs/{}", self.id)
            } else {
                self.link
            },
            title: self.title.trim().to_string(),
            authors: self.authors,
            published_at,
            language: Some("en".to_string()),
            tags: self.categories,
            content: self.summary.trim().to_string(),

            citation_count: 0,
            star_count: 0,
            raw_metadata: json!({ "arxiv_id": self.id }),
        }
    }
}


fn parse_atom_feed(xml: &str) -> Result<Vec<ArxivEntry>> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut entries = Vec::new();
    let mut buf = Vec::new();

    let mut in_entry = false;
    let mut current_tag = String::new();

    let mut id = String::new();
    let mut title = String::new();
    let mut summary = String::new();
    let mut published = None;
    let mut authors = Vec::new();
    let mut categories = Vec::new();
    let mut link = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "entry" {
                    in_entry = true;
                    id.clear();
                    title.clear();
                    summary.clear();
                    published = None;
                    authors.clear();
                    categories.clear();
                    link.clear();
                } else if in_entry && name == "category" {
                    if let Some(term) = e
                        .attributes()
                        .flatten()
                        .find(|a| a.key.as_ref() == b"term")
                    {
                        categories.push(String::from_utf8_lossy(&term.value).to_string());
                    }
                } else if in_entry && name == "link" {
                    let is_alternate = e
                        .attributes()
                        .flatten()
                        .any(|a| a.key.as_ref() == b"rel" && &*a.value == b"alternate");
                    if is_alternate || link.is_empty() {
                        if let Some(href) = e.attributes().flatten().find(|a| a.key.as_ref() == b"href") {
                            link = String::from_utf8_lossy(&href.value).to_string();
                        }
                    }
                }
                current_tag = name;
            }
            Ok(Event::Text(e)) if in_entry => {
                let text = e.unescape().unwrap_or_default().to_string();
                match current_tag.as_str() {
                    "id" => id = text,
                    "title" => title = text,
                    "summary" => summary = text,
                    "published" => published = Some(text),
                    "name" => authors.push(text),
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "entry" {
                    in_entry = false;
                    entries.push(ArxivEntry {
                        id: clean_arxiv_id(&id),
                        title: title.clone(),
                        summary: summary.clone(),
                        authors: authors.clone(),
                        published: published.clone(),
                        categories: categories.clone(),
                        link: link.clone(),
                    });
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(anyhow::anyhow!("XML parse error: {e}")),
            _ => {}
        }
        buf.clear();
    }

    Ok(entries)
}


fn clean_arxiv_id(raw: &str) -> String {
    let last_segment = raw.rsplit('/').next().unwrap_or(raw);
    match last_segment.rfind('v') {
        Some(pos) if pos + 1 < last_segment.len() && last_segment[pos + 1..].chars().all(|c| c.is_ascii_digit()) => {
            last_segment[..pos].to_string()
        }
        _ => last_segment.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_FEED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <entry>
    <id>http://arxiv.org/abs/2401.12345v2</id>
    <title>Efficient Deep Learning Optimization</title>
    <summary>We propose a faster method for training neural networks.</summary>
    <published>2024-01-15T12:00:00Z</published>
    <author><name>Jane Doe</name></author>
    <author><name>John Smith</name></author>
    <link rel="alternate" href="http://arxiv.org/abs/2401.12345v2"/>
    <category term="cs.LG"/>
    <category term="cs.AI"/>
  </entry>
</feed>"#;

    #[test]
    fn parses_single_entry() {
        let entries = parse_atom_feed(SAMPLE_FEED).unwrap();
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e.id, "2401.12345");
        assert_eq!(e.title, "Efficient Deep Learning Optimization");
        assert_eq!(e.authors, vec!["Jane Doe", "John Smith"]);
        assert_eq!(e.categories, vec!["cs.LG", "cs.AI"]);
    }
}
