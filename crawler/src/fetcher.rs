use crate::db::Db;
use crate::robots_txt;
use anyhow::{bail, Context, Result};
use rand::Rng;
use reqwest::Client;
use std::time::Duration;
use tokio::time::sleep;
use url::Url;

const MAX_RETRIES: u32 = 3;

#[derive(Clone)]
pub struct Fetcher {
    client: Client,
    db: Db,
    github_token: Option<String>,
}

impl Fetcher {
    pub fn new(user_agent: &str, timeout: Duration, db: Db) -> Result<Self> {
        let client = Client::builder()
            .user_agent(user_agent)
            .timeout(timeout)
            .build()
            .context("failed to build HTTP client")?;
        let github_token = std::env::var("GITHUB_TOKEN").ok().filter(|t| !t.is_empty());
        Ok(Self {
            client,
            db,
            github_token,
        })
    }


    pub async fn get_text(&self, url: &str) -> Result<String> {
        let parsed = Url::parse(url).with_context(|| format!("invalid URL: {url}"))?;

        let (allowed, crawl_delay_ms) = robots_txt::is_allowed(&self.client, &self.db, &parsed).await?;
        if !allowed {
            bail!("robots.txt disallows crawling {url}");
        }

        let mut last_err = None;
        for attempt in 0..=MAX_RETRIES {
            match self.try_get(url).await {
                Ok(body) => {

                    sleep(Duration::from_millis(crawl_delay_ms.max(0) as u64)).await;
                    return Ok(body);
                }
                Err(e) => {
                    tracing::warn!(url, attempt, error = %e, "fetch failed, will retry if attempts remain");
                    last_err = Some(e);
                    if attempt < MAX_RETRIES {
                        let backoff_ms = 500u64 * 2u64.pow(attempt) + rand::thread_rng().gen_range(0..250);
                        sleep(Duration::from_millis(backoff_ms)).await;
                    }
                }
            }
        }

        Err(last_err.unwrap_or_else(|| anyhow::anyhow!("unknown fetch error for {url}")))
    }

    async fn try_get(&self, url: &str) -> Result<String> {
        let mut req = self.client.get(url);


        if url.starts_with("https://api.github.com") {
            if let Some(token) = &self.github_token {
                req = req.bearer_auth(token);
            }
        }

        let resp = req.send().await?;
        let status = resp.status();

        if status.is_success() {
            Ok(resp.text().await?)
        } else if status.as_u16() == 429 || status.is_server_error() {
            bail!("retryable HTTP status {status} from {url}")
        } else {
            bail!("non-retryable HTTP status {status} from {url}")
        }
    }
}
