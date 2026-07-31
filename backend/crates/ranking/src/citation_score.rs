const NORMALIZATION_CEILING: f64 = 50_000.0;

pub fn popularity_score(citation_count: u64, star_count: u64) -> f32 {
    let raw = citation_count as f64 + star_count as f64;
    let scaled = (1.0 + raw).ln() / (1.0 + NORMALIZATION_CEILING).ln();
    scaled.clamp(0.0, 1.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_signals_score_zero() {
        assert_eq!(popularity_score(0, 0), 0.0);
    }

    #[test]
    fn more_stars_scores_higher() {
        let low = popularity_score(0, 10);
        let high = popularity_score(0, 5_000);
        assert!(high > low);
    }

    #[test]
    fn score_never_exceeds_one() {
        let score = popularity_score(0, 10_000_000);
        assert!(score <= 1.0);
    }

    #[test]
    fn diminishing_returns_at_the_high_end() {

        let low_jump = popularity_score(0, 1_000) - popularity_score(0, 10);
        let high_jump = popularity_score(0, 41_000) - popularity_score(0, 40_000);
        assert!(low_jump > high_jump);
    }
}
