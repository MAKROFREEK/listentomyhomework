//! Drag selection over visual paragraphs.
//!
//! Positions are character offsets, not bytes, so the model stays aligned with
//! `reading::word_ranges` and the painted glyph rects.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TextPosition {
    pub paragraph: usize,
    pub character: usize,
}

impl TextPosition {
    pub fn new(paragraph: usize, character: usize) -> Self {
        Self {
            paragraph,
            character,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextSelection {
    anchor: TextPosition,
    focus: TextPosition,
}

impl TextSelection {
    pub fn new(position: TextPosition) -> Self {
        Self {
            anchor: position,
            focus: position,
        }
    }

    pub fn update(&mut self, position: TextPosition) {
        self.focus = position;
    }

    pub fn anchor(&self) -> TextPosition {
        self.anchor
    }

    pub fn focus(&self) -> TextPosition {
        self.focus
    }

    /// True until the user drags beyond the anchor character.
    pub fn is_empty(&self) -> bool {
        self.anchor == self.focus
    }

    pub fn normalized(&self) -> (TextPosition, TextPosition) {
        if self.anchor <= self.focus {
            (self.anchor, self.focus)
        } else {
            (self.focus, self.anchor)
        }
    }

    pub fn text(&self, paragraphs: &[String]) -> String {
        let (start, end) = self.normalized();
        let Some(last) = paragraphs.len().checked_sub(1) else {
            return String::new();
        };
        let start = TextPosition::new(start.paragraph.min(last), start.character);
        let end = TextPosition::new(end.paragraph.min(last), end.character);
        let mut selected = Vec::new();

        for paragraph in start.paragraph..=end.paragraph {
            let Some(text) = paragraphs.get(paragraph) else {
                continue;
            };
            let chars = text.chars().count();
            let from = if paragraph == start.paragraph {
                start.character.min(chars)
            } else {
                0
            };
            let to = if paragraph == end.paragraph {
                end.character.min(chars)
            } else {
                chars
            };
            if from < to {
                selected.push(slice_chars(text, from..to));
            }
        }

        selected.join("\n\n")
    }

    /// Character range selected inside one paragraph, for painting.
    pub fn range_in(&self, paragraph: usize, char_count: usize) -> Option<Range<usize>> {
        let (start, end) = self.normalized();
        if paragraph < start.paragraph || paragraph > end.paragraph {
            return None;
        }
        let from = if paragraph == start.paragraph {
            start.character
        } else {
            0
        };
        let to = if paragraph == end.paragraph {
            end.character
        } else {
            char_count
        };
        let from = from.min(char_count);
        let to = to.min(char_count);
        (from < to).then_some(from..to)
    }
}

pub fn slice_chars(text: &str, range: Range<usize>) -> String {
    text.chars()
        .skip(range.start)
        .take(range.end.saturating_sub(range.start))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paragraphs() -> Vec<String> {
        vec![
            "First paragraph.".to_owned(),
            "Second paragraph.".to_owned(),
            "Third.".to_owned(),
        ]
    }

    #[test]
    fn a_single_paragraph_copies_its_character_range() {
        let mut selection = TextSelection::new(TextPosition::new(0, 6));
        selection.update(TextPosition::new(0, 15));

        assert_eq!(selection.text(&paragraphs()), "paragraph");
    }

    #[test]
    fn dragging_upwards_uses_the_same_range() {
        let mut selection = TextSelection::new(TextPosition::new(0, 15));
        selection.update(TextPosition::new(0, 6));

        assert_eq!(selection.text(&paragraphs()), "paragraph");
        assert_eq!(selection.normalized().0, TextPosition::new(0, 6));
    }

    #[test]
    fn a_multi_paragraph_selection_joins_paragraphs() {
        let mut selection = TextSelection::new(TextPosition::new(0, 6));
        selection.update(TextPosition::new(1, 6));

        assert_eq!(selection.text(&paragraphs()), "paragraph.\n\nSecond");
    }

    #[test]
    fn an_empty_selection_copies_nothing() {
        let selection = TextSelection::new(TextPosition::new(1, 3));

        assert!(selection.is_empty());
        assert_eq!(selection.text(&paragraphs()), "");
    }

    #[test]
    fn ranges_are_clamped_to_each_paragraph_length() {
        let mut selection = TextSelection::new(TextPosition::new(0, 0));
        selection.update(TextPosition::new(2, 99));

        assert_eq!(selection.range_in(0, 16), Some(0..16));
        assert_eq!(selection.range_in(1, 17), Some(0..17));
        assert_eq!(selection.range_in(2, 6), Some(0..6));
        assert_eq!(selection.range_in(9, 4), None);
    }

    #[test]
    fn unicode_positions_count_characters_not_bytes() {
        let paragraphs = vec!["héllo wörld".to_owned()];
        let mut selection = TextSelection::new(TextPosition::new(0, 1));
        selection.update(TextPosition::new(0, 5));

        assert_eq!(selection.text(&paragraphs), "éllo");
    }
}
