use indexer::SearchHit;

#[derive(Debug, Clone, Default)]
pub struct AdvancedFilters {
    pub year_from: Option<i32>,
    pub year_to: Option<i32>,
    pub min_citations: Option<u64>,
    pub min_stars: Option<u64>,
    pub tag: Option<String>,
}

impl AdvancedFilters {
    pub fn is_empty(&self) -> bool {
        self.year_from.is_none()
            && self.year_to.is_none()
            && self.min_citations.is_none()
            && self.min_stars.is_none()
            && self.tag.is_none()
    }

    pub fn apply(&self, hits: Vec<SearchHit>) -> Vec<SearchHit> {
        if self.is_empty() {
            return hits;
        }
        hits.into_iter().filter(|hit| self.matches(hit)).collect()
    }

    fn matches(&self, hit: &SearchHit) -> bool {
        if self.year_from.is_some() || self.year_to.is_some() {
            let Some(year) = extract_year(hit.published_at.as_deref()) else {

                return false;
            };
            if let Some(from) = self.year_from {
                if year < from {
                    return false;
                }
            }
            if let Some(to) = self.year_to {
                if year > to {
                    return false;
                }
            }
        }

        if let Some(min_citations) = self.min_citations {
            if hit.citation_count < min_citations {
                return false;
            }
        }

        if let Some(min_stars) = self.min_stars {
            if hit.star_count < min_stars {
                return false;
            }
        }

        if let Some(tag) = &self.tag {
            let tag_lower = tag.to_lowercase();
            if !hit.tags.iter().any(|t| t.to_lowercase() == tag_lower) {
                return false;
            }
        }

        true
    }
}


fn extract_year(rfc3339: Option<&str>) -> Option<i32> {
    rfc3339?.get(0..4)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(published_at: Option<&str>, citations: u64, stars: u64, tags: &[&str]) -> SearchHit {
        SearchHit {
            id: "1".into(),
            source: "arxiv".into(),
            source_id: "1".into(),
            url: "https://arxiv.com".into(),
            title: "Title".into(),
            authors: vec![],
            tags: tags.iter().map(|s| s.to_string()).collect(),
            language: None,
            snippet: String::new(),
            score: 1.0,
            published_at: published_at.map(String::from),
            citation_count: citations,
            star_count: stars,
            content_length: 100,
            summary: String::new(),
            keywords: vec![],
        }
    }

    #[test]
    fn empty_filters_pass_everything_through() {
        let hits = vec![hit(None, 0, 0, &[])];
        let filters = AdvancedFilters::default();
        assert_eq!(filters.apply(hits).len(), 1);
    }

    #[test]
    fn year_range_excludes_out_of_range_and_missing_dates() {
        let hits = vec![
            hit(Some("2024-01-01T00:00:00Z"), 0, 0, &[]),
            hit(Some("2010-01-01T00:00:00Z"), 0, 0, &[]),
            hit(None, 0, 0, &[]),
        ];
        let filters = AdvancedFilters {
            year_from: Some(2020),
            ..Default::default()
        };
        let result = filters.apply(hits);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn min_citations_and_stars_are_inclusive() {
        let hits = vec![hit(None, 100, 0, &[])];
        let filters = AdvancedFilters {
            min_citations: Some(100),
            ..Default::default()
        };
        assert_eq!(filters.apply(hits).len(), 1);
    }

    #[test]
    fn tag_filter_is_case_insensitive() {
        let hits = vec![hit(None, 0, 0, &["Machine-Learning"])];
        let filters = AdvancedFilters {
            tag: Some("machine-learning".to_string()),
            ..Default::default()
        };
        assert_eq!(filters.apply(hits).len(), 1);
    }
}
