use super::Parser;
use crate::fetcher::Fetcher;
use crate::models::{FetchOutcome, ParsedDocument};
use anyhow::{Context, Result};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::json;

const PER_PAGE: u32 = 30;
const API_BASE: &str = "https://api.github.com/search/repositories";


#[derive(Default)]
pub struct GithubParser;

#[async_trait]
impl Parser for GithubParser {
    fn source_name(&self) -> &'static str {
        "github"
    }

    async fn fetch_page(
        &self,
        fetcher: &Fetcher,
        target: &str,
        cursor: Option<&str>,
    ) -> Result<FetchOutcome> {
        let page: u32 = cursor.and_then(|c| c.parse().ok()).unwrap_or(1);

        let url = format!(
            "{API_BASE}?q={}&sort=stars&order=desc&per_page={PER_PAGE}&page={page}",
            urlencoding_query(target),
        );

        let body = fetcher.get_text(&url).await?;
        let parsed: SearchResponse =
            serde_json::from_str(&body).context("failed to parse GitHub search response")?;

        let documents: Vec<ParsedDocument> = parsed
            .items
            .into_iter()
            .map(RepoItem::into_parsed_document)
            .collect();

        let fetched_so_far = page * PER_PAGE;
        let next_cursor = if documents.len() as u32 == PER_PAGE && fetched_so_far < parsed.total_count {
            Some((page + 1).to_string())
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
    q.replace(' ', "+").replace(':', "%3A").replace('>', "%3E")
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    total_count: u32,
    items: Vec<RepoItem>,
}

#[derive(Debug, Deserialize)]
struct RepoItem {
    id: u64,
    full_name: String,
    html_url: String,
    description: Option<String>,
    language: Option<String>,
    topics: Vec<String>,
    stargazers_count: u32,
    created_at: String,
    owner: Owner,
}

#[derive(Debug, Deserialize)]
struct Owner {
    login: String,
}

impl RepoItem {
    fn into_parsed_document(self) -> ParsedDocument {
        let published_at = DateTime::parse_from_rfc3339(&self.created_at)
            .ok()
            .map(|dt| dt.with_timezone(&Utc));

        ParsedDocument {
            source: "github".to_string(),
            source_id: self.full_name.clone(),
            url: self.html_url,
            title: self.full_name.clone(),
            authors: vec![self.owner.login],
            published_at,
            language: self.language,
            tags: self.topics,
            content: self.description.unwrap_or_default(),
            // GitHub has no "citations" concept; stars are its closest
            // popularity signal and feed directly into Phase 4 ranking.
            citation_count: 0,
            star_count: self.stargazers_count as i64,
            raw_metadata: json!({
                "repo_id": self.id,
                "stargazers_count": self.stargazers_count,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RESPONSE: &str = r#"
    {
        "total_count": 1,
        "items": [
            {
                "id": 123,
                "full_name": "pytorch/pytorch",
                "html_url": "https://github.com/pytorch/pytorch",
                "description": "Tensors and dynamic neural networks",
                "language": "Python",
                "topics": ["machine-learning", "deep-learning"],
                "stargazers_count": 80000,
                "created_at": "2016-08-13T00:00:00Z",
                "owner": { "login": "pytorch" }
            }
        ]
    }"#;

    #[test]
    fn parses_repo_item() {
        let parsed: SearchResponse = serde_json::from_str(SAMPLE_RESPONSE).unwrap();
        let doc = parsed.items.into_iter().next().unwrap().into_parsed_document();
        assert_eq!(doc.source_id, "pytorch/pytorch");
        assert_eq!(doc.authors, vec!["pytorch"]);
        assert!(doc.tags.contains(&"deep-learning".to_string()));
    }
}
