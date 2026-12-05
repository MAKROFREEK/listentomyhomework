//! In-document search over the visual paragraph stream.

use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchMatch {
    pub paragraph: usize,
    /// Character range inside the paragraph.
    pub range: Range<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct SearchState {
    open: bool,
    query: String,
    matches: Vec<SearchMatch>,
    active: usize,
}

impl SearchState {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// Drops the query and every match, for a new document.
    pub fn clear(&mut self) {
        self.open = false;
        self.query.clear();
        self.matches.clear();
        self.active = 0;
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn set_query(&mut self, query: String, paragraphs: &[String]) {
        self.query = query;
        self.matches = find_matches(paragraphs, &self.query);
        self.active = 0;
    }

    pub fn refresh(&mut self, paragraphs: &[String]) {
        let query = self.query.clone();
        self.set_query(query, paragraphs);
    }

    pub fn matches(&self) -> &[SearchMatch] {
        &self.matches
    }

    pub fn active(&self) -> Option<&SearchMatch> {
        self.matches.get(self.active)
    }

    pub fn active_index(&self) -> Option<usize> {
        (!self.matches.is_empty()).then_some(self.active)
    }

    pub fn next(&mut self) {
        if !self.matches.is_empty() {
            self.active = (self.active + 1) % self.matches.len();
        }
    }

    pub fn previous(&mut self) {
        if !self.matches.is_empty() {
            self.active = (self.active + self.matches.len() - 1) % self.matches.len();
        }
    }

    /// Ranges that belong to one paragraph, for match highlighting.
    pub fn ranges_in(&self, paragraph: usize) -> impl Iterator<Item = &Range<usize>> {
        self.matches
            .iter()
            .filter(move |candidate| candidate.paragraph == paragraph)
            .map(|candidate| &candidate.range)
    }

    pub fn active_range_in(&self, paragraph: usize) -> Option<&Range<usize>> {
        self.active()
            .filter(|candidate| candidate.paragraph == paragraph)
            .map(|candidate| &candidate.range)
    }
}

pub fn find_matches(paragraphs: &[String], query: &str) -> Vec<SearchMatch> {
    if query.is_empty() {
        return Vec::new();
    }
    let needle = query.to_lowercase();
    let mut matches = Vec::new();

    for (paragraph, text) in paragraphs.iter().enumerate() {
        let haystack = text.to_lowercase();
        for (byte, _) in haystack.match_indices(&needle) {
            let start = haystack[..byte].chars().count();
            let length = needle.chars().count();
            matches.push(SearchMatch {
                paragraph,
                range: start..start + length,
            });
        }
    }

    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paragraphs() -> Vec<String> {
        vec![
            "The house on the hill.".to_owned(),
            "A second HOUSE appears.".to_owned(),
            "No match here.".to_owned(),
        ]
    }

    #[test]
    fn search_is_case_insensitive_and_returns_every_match() {
        let matches = find_matches(&paragraphs(), "house");

        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].paragraph, 0);
        assert_eq!(matches[0].range, 4..9);
        assert_eq!(matches[1].paragraph, 1);
        assert_eq!(matches[1].range, 9..14);
    }

    #[test]
    fn an_empty_query_has_no_matches() {
        assert!(find_matches(&paragraphs(), "").is_empty());
    }

    #[test]
    fn match_ranges_use_character_offsets() {
        let paragraphs = vec!["héllo héllo".to_owned()];
        let matches = find_matches(&paragraphs, "héllo");

        assert_eq!(
            matches
                .iter()
                .map(|item| item.range.clone())
                .collect::<Vec<_>>(),
            [0..5, 6..11]
        );
    }

    #[test]
    fn next_and_previous_wrap_between_matches() {
        let mut state = SearchState::default();
        state.set_query("house".to_owned(), &paragraphs());

        assert_eq!(state.active_index(), Some(0));
        state.next();
        assert_eq!(state.active_index(), Some(1));
        state.next();
        assert_eq!(state.active_index(), Some(0));
        state.previous();
        assert_eq!(state.active_index(), Some(1));
    }

    #[test]
    fn clear_drops_the_query_and_matches() {
        let mut state = SearchState::default();
        state.set_query("house".to_owned(), &paragraphs());
        state.open();

        state.clear();

        assert!(!state.is_open());
        assert!(state.query().is_empty());
        assert!(state.matches().is_empty());
    }

    #[test]
    fn per_paragraph_ranges_are_available_for_painting() {
        let mut state = SearchState::default();
        state.set_query("house".to_owned(), &paragraphs());

        assert_eq!(state.ranges_in(0).cloned().collect::<Vec<_>>(), vec![4..9]);
        assert_eq!(state.active_range_in(0), Some(&(4..9)));
        assert_eq!(state.active_range_in(1), None);
    }
}
