
const CONTENT_LENGTH_FLOOR: f64 = 200.0; 

pub fn quality_score(content_length: u64, author_count: usize, tag_count: usize) -> f32 {
    let length_component = ((content_length as f64) / CONTENT_LENGTH_FLOOR).min(1.0);
    let has_authors = if author_count > 0 { 1.0 } else { 0.0 };
    let has_tags = if tag_count > 0 { 1.0 } else { 0.0 };


    let score = 0.6 * length_component + 0.25 * has_authors + 0.15 * has_tags;
    score.clamp(0.0, 1.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_document_scores_zero() {
        assert_eq!(quality_score(0, 0, 0), 0.0);
    }

    #[test]
    fn substantial_document_scores_high() {
        let score = quality_score(2000, 3, 5);
        assert!(score > 0.9);
    }

    #[test]
    fn short_but_attributed_is_not_zero() {
        let bare = quality_score(0, 0, 0);
        let attributed = quality_score(0, 2, 3);
        assert!(attributed > bare);
    }

    #[test]
    fn score_never_exceeds_one() {
        assert!(quality_score(1_000_000, 50, 50) <= 1.0);
    }
}
