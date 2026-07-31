use serde::{Deserialize, Serialize};
use std::time::Duration;


#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SemanticHit {
    pub source: String,
    pub source_id: String,
    pub title: Option<String>,
    pub url: Option<String>,

    pub score: f32,
}

#[derive(Serialize)]
struct SearchRequest<'a> {
    query: &'a str,
    limit: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<&'a str>,
}

#[derive(Deserialize)]
struct SearchResponse {
    results: Vec<SemanticHit>,
}


#[derive(Clone)]
pub struct SemanticClient {
    base_url: String,
    client: reqwest::Client,
}

impl SemanticClient {
    pub fn new(base_url: impl Into<String>, timeout: Duration) -> Self {
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .unwrap_or_default();
        Self {
            base_url: base_url.into(),
            client,
        }
    }

    pub fn from_env() -> Self {
        let base_url = std::env::var("SEMANTIC_SEARCH_URL")
            .unwrap_or_else(|_| "http://localhost:8001".to_string());
        let timeout_ms = std::env::var("SEMANTIC_SEARCH_TIMEOUT_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(800);
        Self::new(base_url, Duration::from_millis(timeout_ms))
    }

    pub async fn search(
        &self,
        query: &str,
        limit: usize,
        source_filter: Option<&str>,
    ) -> Vec<SemanticHit> {
        let url = format!("{}/search", self.base_url);
        let body = SearchRequest {
            query,
            limit,
            source: source_filter,
        };

        let result = self.client.post(&url).json(&body).send().await;

        match result {
            Ok(resp) if resp.status().is_success() => match resp.json::<SearchResponse>().await {
                Ok(parsed) => parsed.results,
                Err(e) => {
                    tracing::warn!(error = %e, "failed to parse semantic-search response");
                    Vec::new()
                }
            },
            Ok(resp) => {
                tracing::warn!(status = %resp.status(), "semantic-search returned non-success status");
                Vec::new()
            }
            Err(e) => {
                tracing::warn!(error = %e, "semantic-search request failed, continuing with lexical-only results");
                Vec::new()
            }
        }
    }


    pub async fn recommend(&self, source: &str, source_id: &str, limit: usize) -> Vec<SemanticHit> {
        let url = format!(
            "{}/recommend?source={}&source_id={}&limit={}",
            self.base_url,
            urlencode(source),
            urlencode(source_id),
            limit
        );

        let result = self.client.get(&url).send().await;

        match result {
            Ok(resp) if resp.status().is_success() => match resp.json::<SearchResponse>().await {
                Ok(parsed) => parsed.results,
                Err(e) => {
                    tracing::warn!(error = %e, "failed to parse recommend response");
                    Vec::new()
                }
            },
            Ok(resp) => {
                tracing::warn!(status = %resp.status(), "recommend endpoint returned non-success status");
                Vec::new()
            }
            Err(e) => {
                tracing::warn!(error = %e, "recommend request failed, returning no recommendations");
                Vec::new()
            }
        }
    }
}

fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
