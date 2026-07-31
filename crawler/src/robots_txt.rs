use crate::db::Db;
use anyhow::Result;
use std::time::Duration;
use url::Url;

const ROBOTS_CACHE_TTL_HOURS: i64 = 24;

#[derive(Debug, Clone)]
pub struct RobotsRules {
    pub disallow: Vec<String>,
    pub crawl_delay_ms: i32,
}

impl RobotsRules {

    pub fn is_allowed(&self, path: &str) -> bool {
        !self
            .disallow
            .iter()
            .any(|rule| !rule.is_empty() && path.starts_with(rule.as_str()))
    }
}


pub async fn is_allowed(client: &reqwest::Client, db: &Db, url: &Url) -> Result<(bool, i32)> {
    let host = url.host_str().unwrap_or_default().to_string();
    let rules = get_rules(client, db, &host).await?;
    let allowed = rules.is_allowed(url.path());
    Ok((allowed, rules.crawl_delay_ms))
}

async fn get_rules(client: &reqwest::Client, db: &Db, host: &str) -> Result<RobotsRules> {
    if let Some(cached) = db.get_robots_cache(host).await? {
        let age = chrono::Utc::now() - cached.fetched_at;
        if age < chrono::Duration::hours(ROBOTS_CACHE_TTL_HOURS) {
            return Ok(RobotsRules {
                disallow: cached.disallow_rules,
                crawl_delay_ms: cached.crawl_delay_ms,
            });
        }
    }

    let robots_url = format!("https://{host}/robots.txt");
    let rules = match client
        .get(&robots_url)
        .timeout(Duration::from_secs(10))
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => {
            let body = resp.text().await.unwrap_or_default();
            parse_robots_txt(&body)
        }

        _ => RobotsRules {
            disallow: vec![],
            crawl_delay_ms: 1000,
        },
    };

    db.upsert_robots_cache(host, rules.crawl_delay_ms, &rules.disallow)
        .await?;

    Ok(rules)
}


fn parse_robots_txt(body: &str) -> RobotsRules {
    let mut disallow = Vec::new();
    let mut crawl_delay_ms = 1000;
    let mut in_wildcard_group = false;

    for line in body.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }

        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim().to_string();

        match key.as_str() {
            "user-agent" => {
                in_wildcard_group = value == "*";
            }
            "disallow" if in_wildcard_group => {
                disallow.push(value);
            }
            "crawl-delay" if in_wildcard_group => {
                if let Ok(secs) = value.parse::<f64>() {
                    crawl_delay_ms = (secs * 1000.0) as i32;
                }
            }
            _ => {}
        }
    }

    RobotsRules {
        disallow,
        crawl_delay_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_wildcard_disallow_only() {
        let body = "\
User-agent: SomeOtherBot
Disallow: /

User-agent: *
Disallow: /private/
Crawl-delay: 2
";
        let rules = parse_robots_txt(body);
        assert!(rules.is_allowed("/public/page"));
        assert!(!rules.is_allowed("/private/page"));
        assert_eq!(rules.crawl_delay_ms, 2000);
    }

    #[test]
    fn empty_disallow_means_allow_all() {
        let body = "User-agent: *\nDisallow:\n";
        let rules = parse_robots_txt(body);
        assert!(rules.is_allowed("/anything"));
    }
}
