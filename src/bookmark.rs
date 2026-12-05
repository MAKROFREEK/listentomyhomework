//! Bookmark anchors: a content key with an ordinal hint.
//!
//! Resolution never moves the user to a guessed sentence. It reports whether
//! the anchor is exact, rekeyed, approximate, stale, or unavailable so the app
//! can label the bookmark and only rewrite it after an explicit jump.

use crate::app_data::content_hash;
use crate::reading::word_ranges;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookmarkAnchor {
    pub document_hash: String,
    pub paragraph_key: String,
    pub paragraph: usize,
    pub word: Option<usize>,
    pub char_offset: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookmarkState {
    Exact,
    Rekeyed,
    Approximate,
    Stale,
    Unavailable,
}

impl BookmarkState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Rekeyed => "rekeyed",
            Self::Approximate => "approximate",
            Self::Stale => "stale",
            Self::Unavailable => "unavailable",
        }
    }

    /// True when the anchor points at a paragraph the app can jump to.
    pub fn is_jumpable(self) -> bool {
        !matches!(self, Self::Stale | Self::Unavailable)
    }

    pub fn needs_rewrite(self) -> bool {
        matches!(self, Self::Rekeyed | Self::Approximate)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedBookmark {
    pub state: BookmarkState,
    pub paragraph: Option<usize>,
    pub word: Option<usize>,
    pub char_offset: usize,
}

/// Builds an anchor at a cursor position. The paragraph key survives an edit
/// that inserts or removes earlier paragraphs.
pub fn anchor_at(
    document_hash: &str,
    paragraphs: &[String],
    paragraph: usize,
    word: Option<usize>,
    char_offset: usize,
) -> Option<BookmarkAnchor> {
    let text = paragraphs.get(paragraph)?;

    Some(BookmarkAnchor {
        document_hash: document_hash.to_owned(),
        paragraph_key: paragraph_key(text),
        paragraph,
        word: word.map(|word| clamp_word(text, word)),
        char_offset: clamp_offset(text, char_offset),
    })
}

/// Resolves an anchor against the open document. `document_hash` is the hash
/// of the current file bytes; `paragraphs` is the current visual paragraph
/// stream. A missing document stays unavailable instead of jumping.
pub fn resolve(
    document_hash: &str,
    paragraphs: &[String],
    anchor: &BookmarkAnchor,
) -> ResolvedBookmark {
    if paragraphs.is_empty() {
        return unavailable();
    }

    if document_hash == anchor.document_hash
        && paragraphs
            .get(anchor.paragraph)
            .is_some_and(|text| paragraph_key(text) == anchor.paragraph_key)
    {
        let text = &paragraphs[anchor.paragraph];
        return ResolvedBookmark {
            state: BookmarkState::Exact,
            paragraph: Some(anchor.paragraph),
            word: anchor.word.map(|word| clamp_word(text, word)),
            char_offset: clamp_offset(text, anchor.char_offset),
        };
    }

    if !anchor.paragraph_key.is_empty() {
        let matches = paragraphs
            .iter()
            .enumerate()
            .filter(|(_, text)| paragraph_key(text) == anchor.paragraph_key)
            .map(|(index, _)| index)
            .collect::<Vec<_>>();
        if let Some(nearest) = matches
            .into_iter()
            .min_by_key(|index| index.abs_diff(anchor.paragraph))
        {
            let text = &paragraphs[nearest];
            return ResolvedBookmark {
                state: BookmarkState::Rekeyed,
                paragraph: Some(nearest),
                word: anchor.word.map(|word| clamp_word(text, word)),
                char_offset: clamp_offset(text, anchor.char_offset),
            };
        }
    }

    if anchor.paragraph < paragraphs.len() {
        let text = &paragraphs[anchor.paragraph];
        return ResolvedBookmark {
            state: BookmarkState::Approximate,
            paragraph: Some(anchor.paragraph),
            word: anchor.word.map(|word| clamp_word(text, word)),
            char_offset: clamp_offset(text, anchor.char_offset),
        };
    }

    ResolvedBookmark {
        state: BookmarkState::Stale,
        paragraph: None,
        word: None,
        char_offset: 0,
    }
}

fn unavailable() -> ResolvedBookmark {
    ResolvedBookmark {
        state: BookmarkState::Unavailable,
        paragraph: None,
        word: None,
        char_offset: 0,
    }
}

pub fn paragraph_key(text: &str) -> String {
    let normalised = text.split_whitespace().collect::<Vec<_>>().join(" ");
    content_hash(normalised.as_bytes())
}

fn clamp_word(text: &str, word: usize) -> usize {
    word.min(word_ranges(text).len().saturating_sub(1))
}

fn clamp_offset(text: &str, offset: usize) -> usize {
    offset.min(text.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paragraphs(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    fn plan_document_hash() -> String {
        "document-hash".to_owned()
    }

    fn anchor(paragraphs: &[String], paragraph: usize, word: Option<usize>) -> BookmarkAnchor {
        anchor_at(&plan_document_hash(), paragraphs, paragraph, word, 4).unwrap()
    }

    #[test]
    fn same_document_resolves_exactly() {
        let paragraphs = paragraphs(&["Preface.", "Bookmarked paragraph.", "Middle."]);
        let anchor = anchor(&paragraphs, 1, Some(1));

        let resolved = resolve(&plan_document_hash(), &paragraphs, &anchor);

        assert_eq!(resolved.state, BookmarkState::Exact);
        assert_eq!(resolved.paragraph, Some(1));
        assert_eq!(
            resolved.paragraph.map(|index| &paragraphs[index]),
            Some(&paragraphs[1])
        );
    }

    #[test]
    fn inserted_paragraphs_rekey_by_text() {
        let original = paragraphs(&["Preface.", "Bookmarked paragraph.", "Middle."]);
        let anchor = anchor(&original, 1, None);
        let edited = paragraphs(&[
            "A new introduction.",
            "Preface.",
            "Bookmarked paragraph.",
            "Middle.",
        ]);

        let resolved = resolve("changed-hash", &edited, &anchor);

        assert_eq!(resolved.state, BookmarkState::Rekeyed);
        assert_eq!(resolved.paragraph, Some(2));
    }

    #[test]
    fn rewritten_paragraph_falls_back_to_the_ordinal() {
        let original = paragraphs(&["Preface.", "Bookmarked paragraph.", "Middle."]);
        let anchor = anchor(&original, 1, None);
        let edited = paragraphs(&[
            "Preface.",
            "The publisher rewrote this paragraph.",
            "Middle.",
        ]);

        let resolved = resolve("changed-hash", &edited, &anchor);

        assert_eq!(resolved.state, BookmarkState::Approximate);
        assert_eq!(resolved.paragraph, Some(1));
    }

    #[test]
    fn a_shorter_document_marks_the_anchor_stale() {
        let original = paragraphs(&["Preface.", "Bookmarked paragraph.", "Middle."]);
        let anchor = anchor(&original, 2, None);

        let resolved = resolve("changed-hash", &paragraphs(&["Preface."]), &anchor);

        assert_eq!(resolved.state, BookmarkState::Stale);
        assert_eq!(resolved.paragraph, None);
    }

    #[test]
    fn duplicate_paragraph_text_stays_exact_with_the_same_hash() {
        let paragraphs = paragraphs(&[
            "Preface.",
            "Bookmarked paragraph.",
            "Bookmarked paragraph.",
            "Middle.",
        ]);
        let anchor = anchor(&paragraphs, 2, None);

        let resolved = resolve(&plan_document_hash(), &paragraphs, &anchor);

        assert_eq!(resolved.state, BookmarkState::Exact);
        assert_eq!(resolved.paragraph, Some(2));
    }

    #[test]
    fn a_missing_document_keeps_the_anchor_unavailable() {
        let paragraphs = paragraphs(&["Preface.", "Bookmarked paragraph."]);
        let anchor = anchor(&paragraphs, 1, None);

        let resolved = resolve(&plan_document_hash(), &[], &anchor);

        assert_eq!(resolved.state, BookmarkState::Unavailable);
        assert_eq!(resolved.paragraph, None);
    }

    #[test]
    fn word_and_character_offsets_clamp_to_a_shorter_paragraph() {
        let original = paragraphs(&["one two three four five six seven"]);
        let anchor = anchor(&original, 0, Some(5));
        let edited = paragraphs(&["one two"]);
        let mut edited_anchor = anchor.clone();
        edited_anchor.paragraph_key = paragraph_key(&edited[0]);

        let resolved = resolve("changed-hash", &edited, &edited_anchor);

        assert_eq!(resolved.word, Some(1));
        assert_eq!(resolved.char_offset, 4);
    }

    #[test]
    fn a_legacy_row_without_a_key_uses_the_ordinal() {
        let paragraphs = paragraphs(&["Preface.", "Bookmarked paragraph."]);
        let anchor = BookmarkAnchor {
            document_hash: String::new(),
            paragraph_key: String::new(),
            paragraph: 1,
            word: None,
            char_offset: 0,
        };

        let resolved = resolve(&plan_document_hash(), &paragraphs, &anchor);

        assert_eq!(resolved.state, BookmarkState::Approximate);
        assert_eq!(resolved.paragraph, Some(1));
    }

    #[test]
    fn paragraph_keys_ignore_whitespace_runs() {
        assert_eq!(
            paragraph_key(" one  two\nthree "),
            paragraph_key("one two three")
        );
    }

    #[test]
    fn out_of_range_anchor_positions_are_rejected_when_built() {
        assert!(anchor_at("hash", &paragraphs(&["one"]), 4, None, 0).is_none());
    }
}
