mod config;
mod db;
mod dedup;
mod fetcher;
mod models;
mod parsers;
mod robots_txt;
mod scheduler;

use clap::{Parser as ClapParser, Subcommand};
use config::Config;
use db::Db;
use fetcher::Fetcher;
use tracing_subscriber::EnvFilter;

#[derive(ClapParser)]
#[command(name = "crawler", about = "AI Research Search Engine - web crawler")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {

    Run,

    Seed,

    Status,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let cli = Cli::parse();
    let config = Config::from_env()?;
    let db = Db::connect(&config.database_url).await?;

    match cli.command {
        Command::Run => {
            let fetcher = Fetcher::new(&config.user_agent, config.http_timeout, db.clone())?;
            tracing::info!("crawler starting up");
            scheduler::run(config, db, fetcher).await?;
        }
        Command::Seed => seed(&db).await?,
        Command::Status => status(&db).await?,
    }

    Ok(())
}


async fn seed(db: &Db) -> anyhow::Result<()> {
    let seeds: &[(&str, &str, i16)] = &[
        ("arxiv", "cat:cs.LG", 10),
        ("arxiv", "cat:cs.CL", 5),
        ("github", "topic:machine-learning stars:>1000", 10),
        ("github", "topic:llm stars:>100", 5),
    ];

    for (source, target, priority) in seeds {
        db.seed(source, target, *priority).await?;
        tracing::info!(source, target, "seeded");
    }

    println!("Seeded {} initial crawl targets.", seeds.len());
    Ok(())
}

async fn status(db: &Db) -> anyhow::Result<()> {
    let stats = db.queue_stats().await?;
    if stats.is_empty() {
        println!("crawl_queue is empty - run `crawler seed` first.");
        return Ok(());
    }
    println!("crawl_queue status:");
    for (status, count) in stats {
        println!("  {status:<12} {count}");
    }
    Ok(())
}
