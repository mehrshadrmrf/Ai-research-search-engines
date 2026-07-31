use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    pub index_path: PathBuf,

    pub database_url: String,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            index_path: PathBuf::from(
                std::env::var("INDEX_PATH").unwrap_or_else(|_| "./data/index".into()),
            ),
            database_url: std::env::var("DATABASE_URL").unwrap_or_else(|_| {
                "postgres://ai_search:ai_search@localhost:5432/ai_search".into()
            }),
        }
    }
}
