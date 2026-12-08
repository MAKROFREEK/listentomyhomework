use std::ops::Range;

use sha2::{Digest, Sha256};

pub const SEGMENTATION_VERSION: u32 = 2;
pub const MAX_BLOCK_CHARS: usize = 450;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    text: String,
    /// Character range of the block in the trimmed paragraph it came from.
    source: Range<usize>,
}

impl Block {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn source(&self) -> &Range<usize> {
        &self.source
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheKey {
    content_hash: String,
    block_hash: String,
    voice: String,
    speed_percent: u16,
    /// Digest of the pronunciation overrides. Phoneme output can differ even
    /// when the source text does not.
    pronunciations: String,
    segmentation_version: u32,
}

impl CacheKey {
    pub fn new(
        content_hash: impl Into<String>,
        block_text: &str,
        voice: &str,
        speed_percent: u16,
        pronunciations: &str,
    ) -> Self {
        Self {
            content_hash: content_hash.into(),
            block_hash: crate::app_data::content_hash(block_text.as_bytes()),
            voice: voice.to_owned(),
            speed_percent,
            pronunciations: pronunciations.to_owned(),
            segmentation_version: SEGMENTATION_VERSION,
        }
    }

    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        for part in [
            self.content_hash.as_str(),
            self.block_hash.as_str(),
            self.voice.as_str(),
            self.pronunciations.as_str(),
        ] {
            hasher.update((part.len() as u64).to_le_bytes());
            hasher.update(part.as_bytes());
        }
        hasher.update(self.speed_percent.to_le_bytes());
        hasher.update(self.segmentation_version.to_le_bytes());

        hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

pub fn segment(paragraph: &str) -> Vec<Block> {
    let text = paragraph.trim();
    if text.is_empty() {
        return Vec::new();
    }

    let mut blocks = Vec::new();
    let mut line_start = 0;
    for (index, character) in text.char_indices() {
        if character == '\n' {
            segment_line(text, line_start, index, &mut blocks);
            line_start = index + character.len_utf8();
        }
    }
    segment_line(text, line_start, text.len(), &mut blocks);

    blocks
}

/// Segments one verse line. Newlines are hard block boundaries, so a line
/// never merges with its neighbour.
fn segment_line(text: &str, start: usize, end: usize, blocks: &mut Vec<Block>) {
    let line = &text[start..end];
    let sentences = sentence_ranges(line);
    let mut current: Option<(usize, usize)> = None;

    for range in sentences {
        let range_start = start + range.start;
        let range_end = start + range.end;
        let length = char_count(&line[range.start..range.end]);
        if length > MAX_BLOCK_CHARS {
            if let Some((current_start, current_end)) = current.take() {
                push_block(text, current_start, current_end, blocks);
            }
            split_long(text, range_start, range_end, blocks);
            continue;
        }

        match current {
            None => current = Some((range_start, range_end)),
            Some((current_start, current_end)) => {
                let merged = char_count(&text[current_start..range_end]);
                if merged <= MAX_BLOCK_CHARS {
                    current = Some((current_start, range_end));
                } else {
                    push_block(text, current_start, current_end, blocks);
                    current = Some((range_start, range_end));
                }
            }
        }
    }

    if let Some((current_start, current_end)) = current {
        push_block(text, current_start, current_end, blocks);
    }
}

fn sentence_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    const CLOSERS: &[char] = &['"', '\'', '”', '’', ')', ']', '}'];

    let mut ranges = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();

    while let Some((index, character)) = chars.next() {
        if !is_terminal(character) {
            continue;
        }

        let mut end = index + character.len_utf8();
        while let Some((next_index, next)) = chars.peek().copied() {
            if next.is_whitespace() {
                break;
            }
            if CLOSERS.contains(&next) {
                end = next_index + next.len_utf8();
                chars.next();
            } else {
                break;
            }
        }

        let next_is_break = chars.peek().is_none_or(|(_, next)| next.is_whitespace());
        if next_is_break {
            push_range(text, start, end, &mut ranges);
            start = end;
        }
    }

    push_range(text, start, text.len(), &mut ranges);
    ranges
}

fn push_range(text: &str, start: usize, end: usize, ranges: &mut Vec<std::ops::Range<usize>>) {
    let start = skip_whitespace(text, start, end);
    let end = trim_end_whitespace(text, start, end);
    if start < end {
        ranges.push(start..end);
    }
}

fn split_long(text: &str, start: usize, end: usize, blocks: &mut Vec<Block>) {
    let mut cursor = start;

    while char_count(&text[cursor..end]) > MAX_BLOCK_CHARS {
        let limit = byte_at_char_limit(text, cursor, end, MAX_BLOCK_CHARS);
        let cut = preferred_cut(text, cursor, limit).unwrap_or(limit);
        push_block(text, cursor, cut, blocks);
        cursor = skip_whitespace(text, cut, end);
    }

    push_block(text, cursor, end, blocks);
}

fn preferred_cut(text: &str, start: usize, limit: usize) -> Option<usize> {
    let half = byte_at_char_limit(text, start, limit, MAX_BLOCK_CHARS / 2);

    for (index, character) in text[start..limit].char_indices().rev() {
        let index = start + index;
        if index < half {
            break;
        }
        if is_clause_break(character) {
            return Some(index + character.len_utf8());
        }
    }

    for (index, character) in text[start..limit].char_indices().rev() {
        let index = start + index;
        if index < half {
            break;
        }
        if character.is_whitespace() {
            return Some(index);
        }
    }

    for (index, character) in text[start..limit].char_indices().rev() {
        let index = start + index;
        if is_clause_break(character) {
            return Some(index + character.len_utf8());
        }
    }

    text[start..limit]
        .char_indices()
        .rev()
        .find(|(_, character)| character.is_whitespace())
        .map(|(index, _)| start + index)
}

fn push_block(text: &str, start: usize, end: usize, blocks: &mut Vec<Block>) {
    let raw = &text[start..end];
    let lead = raw.len() - raw.trim_start().len();
    let trail = raw.len() - raw.trim_end().len();
    let piece = &text[start + lead..end - trail];
    if !piece.is_empty() {
        blocks.push(Block {
            text: piece.to_owned(),
            source: char_count(&text[..start + lead])..char_count(&text[..end - trail]),
        });
    }
}

fn skip_whitespace(text: &str, start: usize, end: usize) -> usize {
    text[start..end]
        .char_indices()
        .find(|(_, character)| !character.is_whitespace())
        .map_or(end, |(index, _)| start + index)
}

fn trim_end_whitespace(text: &str, start: usize, end: usize) -> usize {
    text[start..end]
        .char_indices()
        .rev()
        .find(|(_, character)| !character.is_whitespace())
        .map_or(start, |(index, character)| {
            start + index + character.len_utf8()
        })
}

fn byte_at_char_limit(text: &str, start: usize, end: usize, limit: usize) -> usize {
    text[start..end]
        .char_indices()
        .nth(limit)
        .map_or(end, |(index, _)| start + index)
}

fn char_count(text: &str) -> usize {
    text.chars().count()
}

fn is_terminal(character: char) -> bool {
    matches!(character, '.' | '!' | '?' | '…')
}

fn is_clause_break(character: char) -> bool {
    matches!(character, ',' | ';' | ':' | '—' | '–' | '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(blocks: &[Block]) -> Vec<&str> {
        blocks.iter().map(Block::text).collect()
    }

    #[test]
    fn empty_and_whitespace_paragraphs_have_no_blocks() {
        assert!(segment("").is_empty());
        assert!(segment(" \n\t ").is_empty());
    }

    #[test]
    fn a_short_paragraph_is_one_block() {
        let blocks = segment("  A short paragraph.  ");

        assert_eq!(texts(&blocks), ["A short paragraph."]);
    }

    #[test]
    fn verse_lines_become_separate_blocks() {
        let blocks = segment("Roses are red.\nViolets are blue.\nSugar is sweet.");

        assert_eq!(
            texts(&blocks),
            ["Roses are red.", "Violets are blue.", "Sugar is sweet."]
        );
    }

    #[test]
    fn verse_block_sources_point_across_line_breaks() {
        let paragraph = "Roses are red.\n\nViolets are blue.\nSugar is sweet.";

        assert_sources_match(paragraph, &segment(paragraph));
    }

    #[test]
    fn short_sentences_merge_into_one_block() {
        let blocks = segment("First sentence. Second sentence! Third sentence?");

        assert_eq!(
            texts(&blocks),
            ["First sentence. Second sentence! Third sentence?"]
        );
    }

    #[test]
    fn long_paragraphs_split_into_blocks_within_the_cap() {
        let sentence = "This sentence has enough words to fill part of the block. ";
        let paragraph = sentence.repeat(20);

        let blocks = segment(&paragraph);

        assert!(blocks.len() > 1);
        assert!(
            blocks
                .iter()
                .all(|block| block.text().chars().count() <= MAX_BLOCK_CHARS)
        );
        assert!(blocks.iter().all(|block| !block.text().is_empty()));
    }

    #[test]
    fn blocks_split_at_sentence_boundaries_before_the_cap() {
        let paragraph = "A short sentence. ".repeat(40);
        let blocks = segment(&paragraph);

        assert!(blocks.len() > 1);
        assert!(
            blocks
                .iter()
                .all(|block| block.text().ends_with('.') || block.text().chars().count() <= 2)
        );
    }

    #[test]
    fn a_long_sentence_splits_at_clause_punctuation() {
        let clause =
            "A clause with several words, then more words follow, and the sentence keeps going; ";
        let paragraph = format!("{clause}{}", "tail ".repeat(120));

        let blocks = segment(&paragraph);

        assert!(blocks.len() > 1);
        assert!(blocks[0].text().contains(',') || blocks[0].text().contains(';'));
        assert!(
            blocks
                .iter()
                .all(|block| block.text().chars().count() <= MAX_BLOCK_CHARS)
        );
    }

    #[test]
    fn a_sentence_without_boundaries_still_splits_within_the_cap() {
        let paragraph = "word ".repeat(500);
        let blocks = segment(&paragraph);

        assert!(blocks.len() > 1);
        assert!(
            blocks
                .iter()
                .all(|block| block.text().chars().count() <= MAX_BLOCK_CHARS)
        );
    }

    #[test]
    fn golden_fixture_pins_block_boundaries() {
        let text = std::fs::read_to_string("tests/fixtures/tts/paragraph.txt").unwrap();
        let expected = std::fs::read_to_string("tests/fixtures/tts/paragraph.expected").unwrap();
        let expected: Vec<&str> = expected.lines().collect();

        assert_eq!(texts(&segment(&text)), expected);
    }

    fn assert_sources_match(paragraph: &str, blocks: &[Block]) {
        let trimmed = paragraph.trim();
        let mut cursor = 0;

        for block in blocks {
            let length = block.text().chars().count();
            let start = block.source().start;
            let text: String = trimmed.chars().skip(start).take(length).collect();

            assert_eq!(text, block.text());
            assert!(start >= cursor);
            cursor = block.source().end;
        }
    }

    #[test]
    fn block_sources_point_into_the_trimmed_paragraph() {
        let paragraph = "  First sentence. Second sentence!  Third?  ";

        assert_sources_match(paragraph, &segment(paragraph));
    }

    #[test]
    fn split_block_sources_still_match_their_text() {
        let paragraph = "word ".repeat(500);

        assert_sources_match(&paragraph, &segment(&paragraph));
    }

    #[test]
    fn segmentation_is_deterministic() {
        let paragraph = "First sentence. Second sentence with more words. ".repeat(30);

        assert_eq!(segment(&paragraph), segment(&paragraph));
    }

    #[test]
    fn every_cache_key_component_changes_the_digest() {
        let base = CacheKey::new("abc", "block text", "af_heart", 100, "");

        assert_ne!(
            base.digest(),
            CacheKey::new("abd", "block text", "af_heart", 100, "").digest()
        );
        assert_ne!(
            base.digest(),
            CacheKey::new("abc", "other text", "af_heart", 100, "").digest()
        );
        assert_ne!(
            base.digest(),
            CacheKey::new("abc", "block text", "am_onyx", 100, "").digest()
        );
        assert_ne!(
            base.digest(),
            CacheKey::new("abc", "block text", "af_heart", 125, "").digest()
        );
        assert_ne!(
            base.digest(),
            CacheKey::new("abc", "block text", "af_heart", 100, "digest").digest()
        );
        assert_eq!(
            base.digest(),
            CacheKey::new("abc", "block text", "af_heart", 100, "").digest()
        );
    }

    #[test]
    fn cache_key_digest_matches_the_golden_value() {
        let key = CacheKey::new("abc123", "Hello world.", "af_heart", 100, "");

        assert_eq!(
            key.digest(),
            "cea36d650bd275d7bf9b7cedb9a5bcd85f404b567ee1026e54cd1d2199a53912"
        );
    }

    #[test]
    fn segmentation_version_bump_changes_the_digest() {
        let base = CacheKey::new("abc", "block text", "af_heart", 100, "");
        let mut bumped = base.clone();
        bumped.segmentation_version += 1;

        assert_eq!(base.segmentation_version, SEGMENTATION_VERSION);
        assert_ne!(base.digest(), bumped.digest());
    }
}
