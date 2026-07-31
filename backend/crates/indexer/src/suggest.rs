use crate::schema::Fields;
use anyhow::Result;
use serde::Serialize;
use std::collections::HashMap;
use tantivy::{Index, IndexReader};

#[derive(Debug, Clone, Serialize)]
pub struct TermSuggestion {
    pub term: String,
    pub doc_freq: u64,
}


pub fn suggest_prefix(
    index: &Index,
    reader: &IndexReader,
    fields: &Fields,
    prefix: &str,
    limit: usize,
) -> Result<Vec<TermSuggestion>> {
    let prefix_lower = prefix.to_lowercase();
    let mut counts: HashMap<String, u64> = HashMap::new();

    let searcher = reader.searcher();
    for segment_reader in searcher.segment_readers() {
        let inverted_index = segment_reader.inverted_index(fields.title_raw)?;
        let term_dict = inverted_index.terms();

        let mut stream = term_dict.range().ge(prefix_lower.as_bytes()).into_stream()?;
        while let Some((term_bytes, term_info)) = stream.next() {
            let Ok(term_str) = std::str::from_utf8(term_bytes) else {
                continue;
            };
            if !term_str.starts_with(&prefix_lower) {
                break;
            }
            *counts.entry(term_str.to_string()).or_insert(0) += term_info.doc_freq as u64;
        }
    }

    Ok(top_n(counts, limit))
}


pub fn spell_correct(
    _index: &Index,
    reader: &IndexReader,
    fields: &Fields,
    word: &str,
    max_distance: usize,
    limit: usize,
) -> Result<Vec<TermSuggestion>> {
    let word_lower = word.to_lowercase();
    let mut candidates: Vec<(String, u64, usize)> = Vec::new(); 

    let searcher = reader.searcher();
    for segment_reader in searcher.segment_readers() {
        let inverted_index = segment_reader.inverted_index(fields.title_raw)?;
        let term_dict = inverted_index.terms();


        let first_char = word_lower.chars().next().map(|c| c.to_string()).unwrap_or_default();
        let mut stream = term_dict.range().ge(first_char.as_bytes()).into_stream()?;

        while let Some((term_bytes, term_info)) = stream.next() {
            let Ok(term_str) = std::str::from_utf8(term_bytes) else {
                continue;
            };
            if !term_str.starts_with(&first_char) {
                break;
            }
            if term_str == word_lower {
                continue; 
            }

            let distance = levenshtein(&word_lower, term_str);
            if distance <= max_distance {
                candidates.push((term_str.to_string(), term_info.doc_freq as u64, distance));
            }
        }
    }

    candidates.sort_by(|a, b| a.2.cmp(&b.2).then(b.1.cmp(&a.1)));
    candidates.truncate(limit);

    Ok(candidates
        .into_iter()
        .map(|(term, doc_freq, _)| TermSuggestion { term, doc_freq })
        .collect())
}

fn top_n(counts: HashMap<String, u64>, limit: usize) -> Vec<TermSuggestion> {
    let mut items: Vec<TermSuggestion> = counts
        .into_iter()
        .map(|(term, doc_freq)| TermSuggestion { term, doc_freq })
        .collect();
    items.sort_by(|a, b| b.doc_freq.cmp(&a.doc_freq).then(a.term.cmp(&b.term)));
    items.truncate(limit);
    items
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (m, n) = (a.len(), b.len());

    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr = vec![0usize; n + 1];

    for i in 1..=m {
        curr[0] = i;
        for j in 1..=n {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            curr[j] = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }

    prev[n]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_strings_have_zero_distance() {
        assert_eq!(levenshtein("transformer", "transformer"), 0);
    }

    #[test]
    fn single_substitution_has_distance_one() {
        assert_eq!(levenshtein("tranformer", "transformer"), 1);
    }

    #[test]
    fn single_transposition_has_distance_two() {

        assert_eq!(levenshtein("transfromer", "transformer"), 2);
    }

    #[test]
    fn completely_different_strings_have_high_distance() {
        assert!(levenshtein("pytorch", "kubernetes") > 5);
    }
}
