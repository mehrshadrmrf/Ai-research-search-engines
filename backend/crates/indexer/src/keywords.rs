use std::collections::HashMap;


const STOPWORDS: &[&str] = &[
    "a", "an", "the", "and", "or", "but", "if", "then", "else", "of", "to", "in", "on", "for",
    "with", "as", "by", "at", "from", "into", "about", "is", "are", "was", "were", "be", "been",
    "being", "this", "that", "these", "those", "it", "its", "we", "our", "you", "your", "they",
    "their", "he", "she", "his", "her", "them", "i", "me", "my", "us", "not", "no", "can", "could",
    "will", "would", "should", "may", "might", "must", "shall", "do", "does", "did", "have", "has",
    "had", "such", "than", "so", "also", "which", "who", "whom", "what", "when", "where", "why",
    "how", "all", "any", "some", "each", "more", "most", "other", "into", "over", "under", "again",
    "further", "once", "here", "there", "both", "only", "own", "same", "very", "just", "one", "two",
    "based", "using", "used", "use", "propose", "paper", "show", "shows", "shown", "result",
    "results", "method", "methods", "approach", "novel",
];

pub fn extract_keywords(content: &str, limit: usize) -> Vec<String> {
    let stopwords: std::collections::HashSet<&str> = STOPWORDS.iter().copied().collect();

    let phrases = split_into_candidate_phrases(content, &stopwords);
    if phrases.is_empty() {
        return Vec::new();
    }

    let word_scores = score_words(&phrases);

    let mut phrase_scores: HashMap<String, f64> = HashMap::new();
    for phrase in &phrases {
        let score: f64 = phrase.iter().map(|w| word_scores.get(w).copied().unwrap_or(0.0)).sum();

        let entry = phrase_scores.entry(phrase.join(" ")).or_insert(0.0);
        if score > *entry {
            *entry = score;
        }
    }

    let mut ranked: Vec<(String, f64)> = phrase_scores.into_iter().collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    ranked
        .into_iter()
        .map(|(phrase, _)| phrase)
        .filter(|p| p.len() >= 3)
        .take(limit)
        .collect()
}

fn split_into_candidate_phrases(content: &str, stopwords: &std::collections::HashSet<&str>) -> Vec<Vec<String>> {
    let mut phrases = Vec::new();
    let mut current: Vec<String> = Vec::new();

    for raw_word in content.split(|c: char| !c.is_alphanumeric() && c != '-') {
        let word = raw_word.trim().to_lowercase();
        if word.is_empty() || word.chars().all(|c| c.is_ascii_digit()) {
            if !current.is_empty() {
                phrases.push(std::mem::take(&mut current));
            }
            continue;
        }

        if stopwords.contains(word.as_str()) {
            if !current.is_empty() {
                phrases.push(std::mem::take(&mut current));
            }
        } else {
            current.push(word);
        }
    }
    if !current.is_empty() {
        phrases.push(current);
    }


    phrases
        .into_iter()
        .flat_map(|p| p.chunks(4).map(|c| c.to_vec()).collect::<Vec<_>>())
        .filter(|p| !p.is_empty())
        .collect()
}

fn score_words(phrases: &[Vec<String>]) -> HashMap<String, f64> {
    let mut frequency: HashMap<String, u32> = HashMap::new();
    let mut degree: HashMap<String, u32> = HashMap::new();

    for phrase in phrases {
        let phrase_len = phrase.len() as u32;
        for word in phrase {
            *frequency.entry(word.clone()).or_insert(0) += 1;

            *degree.entry(word.clone()).or_insert(0) += phrase_len;
        }
    }

    frequency
        .into_iter()
        .map(|(word, freq)| {
            let deg = *degree.get(&word).unwrap_or(&0) as f64;
            (word, deg / freq as f64)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_a_multi_word_technical_phrase() {
        let content = "We propose an efficient deep learning optimization technique for training \
                        large neural networks. Our efficient deep learning optimization technique \
                        reduces training time significantly.";
        let keywords = extract_keywords(content, 5);
        assert!(
            keywords.iter().any(|k| k.contains("efficient deep learning optimization")),
            "expected a repeated technical phrase to rank highly, got: {keywords:?}"
        );
    }

    #[test]
    fn empty_content_returns_no_keywords() {
        assert!(extract_keywords("", 5).is_empty());
    }

    #[test]
    fn stopword_only_content_returns_no_keywords() {
        assert!(extract_keywords("the a of in on for", 5).is_empty());
    }

    #[test]
    fn respects_the_limit() {
        let content = "alpha beta gamma. delta epsilon zeta. eta theta iota. kappa lambda mu.";
        let keywords = extract_keywords(content, 2);
        assert!(keywords.len() <= 2);
    }
}
