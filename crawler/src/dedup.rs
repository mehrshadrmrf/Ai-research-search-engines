use sha2::{Digest, Sha256};


pub fn content_hash(title: &str, content: &str) -> String {
    let normalized = normalize(&format!("{title}\n{content}"));
    let mut hasher = Sha256::new();
    hasher.update(normalized.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn normalize(input: &str) -> String {
    input
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitespace_and_case_do_not_change_hash() {
        let a = content_hash("Title", "Some   Content\nhere");
        let b = content_hash("title", "some content here");
        assert_eq!(a, b);
    }

    #[test]
    fn different_content_hashes_differ() {
        let a = content_hash("Title", "Content A");
        let b = content_hash("Title", "Content B");
        assert_ne!(a, b);
    }
}
