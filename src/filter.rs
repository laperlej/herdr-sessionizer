use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub text: String,
    /// Character positions in `text` that matched the search, ascending.
    pub positions: Vec<usize>,
}

/// Returns the items matching `search_term`, best match last, because the list is drawn
/// bottom-up with the cursor starting on the last row.
pub fn fuzzy_filter(items: &[String], search_term: &str) -> Vec<Match> {
    if search_term.is_empty() {
        return items
            .iter()
            .map(|text| Match {
                text: text.clone(),
                positions: Vec::new(),
            })
            .collect();
    }
    let mut matcher = Matcher::new(Config::DEFAULT.match_paths());
    let pattern = Pattern::parse(search_term, CaseMatching::Ignore, Normalization::Smart);
    let mut buf = Vec::new();
    let mut scored: Vec<(u32, Match)> = items
        .iter()
        .filter_map(|text| {
            let haystack = Utf32Str::new(text, &mut buf);
            let mut indices = Vec::new();
            let score = pattern.indices(haystack, &mut matcher, &mut indices)?;
            indices.sort_unstable();
            indices.dedup();
            Some((
                score,
                Match {
                    text: text.clone(),
                    positions: indices.into_iter().map(|i| i as usize).collect(),
                },
            ))
        })
        .collect();
    scored.sort_by_key(|(score, _)| *score);
    scored.into_iter().map(|(_, m)| m).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|p| p.to_string()).collect()
    }

    fn texts(matches: &[Match]) -> Vec<&str> {
        matches.iter().map(|m| m.text.as_str()).collect()
    }

    #[test]
    fn ranks_closest_match_last() {
        let items = items(&[
            "/home/laperlej/Projects/bioblend",
            "/home/laperlej/Projects/backup-rotation",
            "/home/laperlej/Projects/github.io",
        ]);
        let result = fuzzy_filter(&items, "bio");
        assert_eq!(
            result.last().map(|m| m.text.as_str()),
            Some("/home/laperlej/Projects/bioblend")
        );
    }

    #[test]
    fn drops_items_that_do_not_match() {
        let items = items(&["/src/alpha", "/src/beta"]);
        assert_eq!(texts(&fuzzy_filter(&items, "bet")), vec!["/src/beta"]);
    }

    #[test]
    fn empty_search_keeps_order_without_positions() {
        let items = items(&["/b", "/a"]);
        let result = fuzzy_filter(&items, "");
        assert_eq!(texts(&result), vec!["/b", "/a"]);
        assert!(result.iter().all(|m| m.positions.is_empty()));
    }

    #[test]
    fn best_match_is_last() {
        let items = items(&["/src/herdr-sessionizer", "/src/hsess", "/src/other"]);
        let result = fuzzy_filter(&items, "hsess");
        assert_eq!(result.last().map(|m| m.text.as_str()), Some("/src/hsess"));
    }

    #[test]
    fn reports_matched_character_positions() {
        let items = items(&["/ab/xyz"]);
        let result = fuzzy_filter(&items, "xz");
        assert_eq!(result[0].positions, vec![4, 6]);
    }
}
