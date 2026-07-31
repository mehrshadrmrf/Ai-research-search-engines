use chrono::{DateTime, Utc};

const HALF_LIFE_DAYS: f64 = 365.0 * 2.0;


pub fn freshness_score(published_at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> f32 {
    let Some(published_at) = published_at else {

        return 0.5;
    };

    let age_days = (now - published_at).num_seconds() as f64 / 86_400.0;
    let age_days = age_days.max(0.0);

    0.5f64.powf(age_days / HALF_LIFE_DAYS) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn brand_new_document_scores_near_one() {
        let now = Utc::now();
        let score = freshness_score(Some(now), now);
        assert!((score - 1.0).abs() < 0.01);
    }

    #[test]
    fn document_at_half_life_scores_near_half() {
        let now = Utc::now();
        let published = now - Duration::days(HALF_LIFE_DAYS as i64);
        let score = freshness_score(Some(published), now);
        assert!((score - 0.5).abs() < 0.01);
    }

    #[test]
    fn missing_date_is_neutral() {
        assert_eq!(freshness_score(None, Utc::now()), 0.5);
    }

    #[test]
    fn very_old_document_still_scores_above_zero() {
        let now = Utc::now();
        let published = now - Duration::days(365 * 20);
        let score = freshness_score(Some(published), now);
        assert!(score > 0.0);
    }
}
