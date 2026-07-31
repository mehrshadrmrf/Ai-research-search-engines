pub mod arxiv;
pub mod github;

use crate::fetcher::Fetcher;
use crate::models::FetchOutcome;
use anyhow::Result;
use async_trait::async_trait;


#[async_trait]
pub trait Parser: Send + Sync {

    fn source_name(&self) -> &'static str;

    async fn fetch_page(
        &self,
        fetcher: &Fetcher,
        target: &str,
        cursor: Option<&str>,
    ) -> Result<FetchOutcome>;
}


pub fn get_parser(source: &str) -> Option<Box<dyn Parser>> {
    match source {
        "arxiv" => Some(Box::new(arxiv::ArxivParser::default())),
        "github" => Some(Box::new(github::GithubParser::default())),
        _ => None,
    }
}
