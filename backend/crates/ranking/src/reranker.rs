use crate::{bm25, citation_score, freshness_score, quality_score};
use chrono::Utc;
use indexer::SearchHit;
use serde::Serialize;
use std::collections::HashMap;
use std::env;

#[derive(Debug, Clone, Copy)]
pub struct RankingWeights {
    pub relevance: f32,
    pub semantic: f32,
    pub popularity: f32,
    pub freshness: f32,
    pub quality: f32,
}

impl Default for RankingWeights {

    fn default() -> Self {
        Self {
            relevance: 0.40,
            semantic: 0.25,
            popularity: 0.15,
            freshness: 0.12,
            quality: 0.08,
        }
    }
}

impl RankingWeights {

    pub fn from_env() -> Self {
        let defaults = Self::default();
        let raw = Self {
            relevance: env_f32("RANKING_WEIGHT_RELEVANCE", defaults.relevance),
            semantic: env_f32("RANKING_WEIGHT_SEMANTIC", defaults.semantic),
            popularity: env_f32("RANKING_WEIGHT_POPULARITY", defaults.popularity),
            freshness: env_f32("RANKING_WEIGHT_FRESHNESS", defaults.freshness),
            quality: env_f32("RANKING_WEIGHT_QUALITY", defaults.quality),
        };
        raw.normalized()
    }

    fn normalized(self) -> Self {
        let sum = self.relevance + self.semantic + self.popularity + self.freshness + self.quality;
        if sum <= 0.0 {
            tracing::warn!("ranking weights summed to <= 0, falling back to defaults");
            return Self::default();
        }
        Self {
            relevance: self.relevance / sum,
            semantic: self.semantic / sum,
            popularity: self.popularity / sum,
            freshness: self.freshness / sum,
            quality: self.quality / sum,
        }
    }
}

fn env_f32(key: &str, default: f32) -> f32 {
    env::var(key).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}


#[derive(Debug, Clone, Serialize)]
pub struct ScoreBreakdown {
    pub relevance: f32,
    pub semantic: f32,
    pub popularity: f32,
    pub freshness: f32,
    pub quality: f32,
    pub final_score: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct RankedHit {
    #[serde(flatten)]
    pub hit: SearchHit,
    pub scores: ScoreBreakdown,
}


pub fn semantic_key(source: &str, source_id: &str) -> String {
    format!("{source}:{source_id}")
}


pub fn rerank(
    hits: Vec<SearchHit>,
    semantic_scores: &HashMap<String, f32>,
    weights: &RankingWeights,
) -> Vec<RankedHit> {
    if hits.is_empty() {
        return Vec::new();
    }

    let raw_scores: Vec<f32> = hits.iter().map(|h| h.score).collect();
    let normalized_relevance = bm25::normalize(&raw_scores);
    let now = Utc::now();

    let mut ranked: Vec<RankedHit> = hits
        .into_iter()
        .zip(normalized_relevance)
        .map(|(hit, relevance)| {
            let published_at = hit
                .published_at
                .as_deref()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.with_timezone(&Utc));

            let semantic = semantic_scores
                .get(&semantic_key(&hit.source, &hit.source_id))
                .copied()
                .unwrap_or(0.0)
                .clamp(0.0, 1.0);
            let popularity = citation_score::popularity_score(hit.citation_count, hit.star_count);
            let freshness = freshness_score::freshness_score(published_at, now);
            let quality =
                quality_score::quality_score(hit.content_length, hit.authors.len(), hit.tags.len());

            let final_score = weights.relevance * relevance
                + weights.semantic * semantic
                + weights.popularity * popularity
                + weights.freshness * freshness
                + weights.quality * quality;

            RankedHit {
                hit,
                scores: ScoreBreakdown {
                    relevance,
                    semantic,
                    popularity,
                    freshness,
                    quality,
                    final_score,
                },
            }
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.scores
            .final_score
            .partial_cmp(&a.scores.final_score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(title: &str, score: f32, star_count: u64) -> SearchHit {
        SearchHit {
            id: title.to_string(),
            source: "github".to_string(),
            source_id: title.to_string(),
            url: format!("https://example.com/{title}"),
            title: title.to_string(),
            authors: vec!["someone".to_string()],
            tags: vec!["ml".to_string()],
            language: Some("en".to_string()),
            snippet: String::new(),
            score,
            published_at: None,
            citation_count: 0,
            star_count,
            content_length: 500,
        }
    }

    #[test]
    fn weights_normalize_to_one() {
        let weights = RankingWeights {
            relevance: 2.0,
            semantic: 2.0,
            popularity: 0.0,
            freshness: 0.0,
            quality: 0.0,
        }
        .normalized();
        let sum =
            weights.relevance + weights.semantic + weights.popularity + weights.freshness + weights.quality;
        assert!((sum - 1.0).abs() < 1e-6);
    }

    #[test]
    fn higher_popularity_can_overtake_slightly_lower_relevance() {
        let weights = RankingWeights {
            relevance: 0.3,
            semantic: 0.0,
            popularity: 0.7,
            freshness: 0.0,
            quality: 0.0,
        };
        let hits = vec![
            hit("popular-but-slightly-less-relevant", 0.9, 100_000),
            hit("top-relevance-no-stars", 1.0, 0),
        ];
        let ranked = rerank(hits, &HashMap::new(), &weights);
        assert_eq!(ranked[0].hit.title, "popular-but-slightly-less-relevant");
    }

    #[test]
    fn semantic_score_can_lift_a_lexically_weak_match() {
        let weights = RankingWeights {
            relevance: 0.2,
            semantic: 0.8,
            popularity: 0.0,
            freshness: 0.0,
            quality: 0.0,
        };
        let hits = vec![hit("lexical-winner", 1.0, 0), hit("semantic-winner", 0.1, 0)];
        let mut semantic_scores = HashMap::new();
        semantic_scores.insert(semantic_key("github", "semantic-winner"), 0.95);
        semantic_scores.insert(semantic_key("github", "lexical-winner"), 0.05);

        let ranked = rerank(hits, &semantic_scores, &weights);
        assert_eq!(ranked[0].hit.title, "semantic-winner");
    }

    #[test]
    fn missing_semantic_score_defaults_to_zero_not_excluded() {
        let hits = vec![hit("no-semantic-data", 0.5, 0)];
        let ranked = rerank(hits, &HashMap::new(), &RankingWeights::default());
        assert_eq!(ranked.len(), 1);
        assert_eq!(ranked[0].scores.semantic, 0.0);
    }

    #[test]
    fn relevance_only_weights_preserve_original_order() {
        let weights = RankingWeights {
            relevance: 1.0,
            semantic: 0.0,
            popularity: 0.0,
            freshness: 0.0,
            quality: 0.0,
        };
        let hits = vec![hit("low", 0.1, 0), hit("high", 0.9, 0)];
        let ranked = rerank(hits, &HashMap::new(), &weights);
        assert_eq!(ranked[0].hit.title, "high");
    }

    #[test]
    fn empty_pool_returns_empty() {
        assert!(rerank(vec![], &HashMap::new(), &RankingWeights::default()).is_empty());
    }
}
