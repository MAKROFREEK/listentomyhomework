use std::fmt;

use crate::pdf::PdfPage;
use crate::pdf_layout::{self, PdfCharSource, PdfParagraph};
use crate::pdf_skip;

/// The minimum number of damaged characters before a page counts as an
/// unreadable text layer.
const MIN_DAMAGED_CHARS: usize = 8;
/// A page is unreadable when at least this share of its characters is damaged.
const DAMAGED_PERCENT: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdfTextError {
    /// The page has extractable text, but too much of it was not mapped to
    /// usable Unicode to narrate faithfully.
    UnreadableTextLayer { page_index: usize },
}

impl fmt::Display for PdfTextError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnreadableTextLayer { page_index } => {
                write!(
                    formatter,
                    "PDF text layer on page {page_index} is unreadable; the file may be damaged \
                     or its OCR layer corrupt. Try another copy of the document."
                )
            }
        }
    }
}

impl std::error::Error for PdfTextError {}

/// Reconstructs, normalises, and stitches every page into speech paragraphs.
///
/// Pages without extractable text are skipped; they belong to the scanned-page
/// state. A page whose text layer is mostly damaged returns a typed error
/// instead of producing mojibake narration.
pub fn document(pages: &[PdfPage]) -> Result<Vec<PdfParagraph>, PdfTextError> {
    let filtered = pdf_skip::document(pages);
    let mut paragraphs: Vec<PdfParagraph> = Vec::new();

    for (page_index, (page, page_lines)) in pages.iter().zip(filtered).enumerate() {
        push_page(&mut paragraphs, page_index, page, page_lines)?;
    }

    Ok(paragraphs)
}

/// Appends one page's speech paragraphs, stitching a continuation into the
/// previous page's last paragraph when the rules allow it.
///
/// Returns the paragraph runs that belong to this page, so a reader can map
/// the new lines back to their paragraph index.
pub(crate) fn push_page(
    paragraphs: &mut Vec<PdfParagraph>,
    page_index: usize,
    page: &PdfPage,
    mut page_lines: Vec<pdf_layout::PdfLine>,
) -> Result<Vec<(usize, Vec<pdf_layout::PdfLine>)>, PdfTextError> {
    if is_unreadable(page) {
        return Err(PdfTextError::UnreadableTextLayer { page_index });
    }
    for line in &mut page_lines {
        line.page_index = page_index;
    }

    let mut runs = Vec::new();
    for (paragraph_index, paragraph) in pdf_layout::paragraphs_from(page_lines, page.width)
        .into_iter()
        .enumerate()
    {
        let paragraph = normalize(&paragraph);
        if paragraph.text.is_empty() {
            continue;
        }

        if paragraph_index == 0
            && let Some(index) = paragraphs.len().checked_sub(1)
            && continues_across_page(&paragraphs[index], &paragraph)
        {
            let lines = paragraph.lines.clone();
            merge(&mut paragraphs[index], paragraph);
            runs.push((index, lines));
            continue;
        }

        let index = paragraphs.len();
        let lines = paragraph.lines.clone();
        paragraphs.push(paragraph);
        runs.push((index, lines));
    }

    Ok(runs)
}

/// Normalises one reconstructed paragraph for speech.
pub fn normalize(paragraph: &PdfParagraph) -> PdfParagraph {
    let mut text = String::new();
    let mut char_sources = Vec::new();
    for line in &paragraph.lines {
        let (line, line_sources) = normalize_line(line);
        if paragraph.verse {
            append_verse_line(&mut text, &mut char_sources, &line, &line_sources);
        } else {
            append_line(&mut text, &mut char_sources, &line, &line_sources);
        }
    }

    PdfParagraph {
        text,
        lines: paragraph.lines.clone(),
        column: paragraph.column,
        verse: paragraph.verse,
        char_sources,
    }
}

fn normalize_line(line: &pdf_layout::PdfLine) -> (String, Vec<Option<PdfCharSource>>) {
    let mut text = String::new();
    let mut sources = Vec::new();

    for (position, character) in line.text.chars().enumerate() {
        let source = line
            .text_sources
            .get(position)
            .copied()
            .flatten()
            .and_then(|index| line.chars.get(index))
            .map(|character| PdfCharSource {
                page_index: line.page_index,
                bounds: character.bounds,
            });
        push_normalized(&mut text, &mut sources, character, source);
    }

    (text, sources)
}

fn push_normalized(
    text: &mut String,
    sources: &mut Vec<Option<PdfCharSource>>,
    character: char,
    source: Option<PdfCharSource>,
) {
    match character {
        'ﬀ' => push_text(text, sources, "ff", source),
        'ﬁ' => push_text(text, sources, "fi", source),
        'ﬂ' => push_text(text, sources, "fl", source),
        'ﬃ' => push_text(text, sources, "ffi", source),
        'ﬄ' => push_text(text, sources, "ffl", source),
        'ﬅ' | 'ﬆ' => push_text(text, sources, "st", source),
        '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' | '\u{2032}' => {
            push_character(text, sources, '\'', source);
        }
        '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{201F}' | '\u{2033}' => {
            push_character(text, sources, '"', source);
        }
        '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2015}'
        | '\u{2212}' => push_character(text, sources, '-', source),
        '\u{00AD}' => {}
        _ => push_character(text, sources, character, source),
    }
}

fn push_text(
    text: &mut String,
    sources: &mut Vec<Option<PdfCharSource>>,
    value: &str,
    source: Option<PdfCharSource>,
) {
    text.push_str(value);
    sources.extend(std::iter::repeat_n(source, value.chars().count()));
}

fn push_character(
    text: &mut String,
    sources: &mut Vec<Option<PdfCharSource>>,
    character: char,
    source: Option<PdfCharSource>,
) {
    text.push(character);
    sources.push(source);
}

fn append_verse_line(
    text: &mut String,
    sources: &mut Vec<Option<PdfCharSource>>,
    line: &str,
    line_sources: &[Option<PdfCharSource>],
) {
    if line.is_empty() {
        return;
    }
    if !text.is_empty() {
        text.push('\n');
        sources.push(None);
    }
    text.push_str(line);
    sources.extend_from_slice(line_sources);
}

/// Returns true when a page carries extractable text. A scanned page has no
/// non-whitespace text and no mapped characters.
pub fn has_text(page: &PdfPage) -> bool {
    !page.text.trim().is_empty()
        || page
            .chars
            .iter()
            .any(|character| !character.text.is_whitespace())
}

/// Returns true when a page's extracted text is too damaged to narrate.
pub fn is_unreadable(page: &PdfPage) -> bool {
    if page.chars.is_empty() && !page.text.trim().is_empty() {
        return true;
    }

    let total = page.text.chars().count().max(page.chars.len());
    if total == 0 {
        return false;
    }

    let damaged = page
        .text
        .chars()
        .filter(|character| is_damaged(*character))
        .count();
    if damaged >= MIN_DAMAGED_CHARS && damaged * 100 >= total * DAMAGED_PERCENT {
        return true;
    }

    let markers = mojibake_markers(&page.text);
    markers >= MIN_DAMAGED_CHARS / 4 && markers * 100 >= total * 10
}

fn is_damaged(character: char) -> bool {
    character == '\u{FFFD}'
        || character.is_control() && !character.is_whitespace()
        || matches!(
            character,
            '\u{E000}'..='\u{F8FF}'
                | '\u{F0000}'..='\u{FFFFD}'
                | '\u{100000}'..='\u{10FFFD}'
        )
}

fn mojibake_markers(text: &str) -> usize {
    const MARKERS: &[&str] = &[
        "Ã©",
        "Ã¨",
        "Ã¢",
        "Ãª",
        "Ã ",
        "â€™",
        "â€œ",
        "â€\u{9d}",
        "â€“",
        "â€”",
        "ðŸ",
    ];
    MARKERS
        .iter()
        .map(|marker| text.matches(marker).count())
        .sum()
}

fn append_line(
    text: &mut String,
    sources: &mut Vec<Option<PdfCharSource>>,
    line: &str,
    line_sources: &[Option<PdfCharSource>],
) {
    if line.is_empty() {
        return;
    }

    if text.is_empty() {
        text.push_str(line);
        sources.extend_from_slice(line_sources);
        return;
    }

    if ends_with_word_hyphen(text) {
        if starts_lowercase(line) {
            text.pop();
            sources.pop();
        }
        text.push_str(line);
        sources.extend_from_slice(line_sources);
        return;
    }

    text.push(' ');
    sources.push(None);
    text.push_str(line);
    sources.extend_from_slice(line_sources);
}

fn ends_with_word_hyphen(text: &str) -> bool {
    let trailing = text.trim_end();
    trailing.ends_with('-')
        && trailing
            .chars()
            .rev()
            .nth(1)
            .is_some_and(|character| character.is_alphanumeric())
}

fn starts_lowercase(text: &str) -> bool {
    text.chars()
        .find(|character| character.is_alphabetic())
        .is_some_and(char::is_lowercase)
}

fn ends_sentence(text: &str) -> bool {
    for character in text.trim_end().chars().rev() {
        match character {
            '"' | '\'' | ')' | ']' | '}' | '»' | '›' => continue,
            '.' | '!' | '?' | '…' => return true,
            _ => return false,
        }
    }
    false
}

fn continues_across_page(previous: &PdfParagraph, next: &PdfParagraph) -> bool {
    if previous.verse
        || next.verse
        || previous.text.is_empty()
        || next.text.is_empty()
        || ends_sentence(&previous.text)
    {
        return false;
    }

    let previous_font = previous
        .lines
        .last()
        .map(|line| line.font_size)
        .unwrap_or(1.0);
    let next_font = next.lines.first().map(|line| line.font_size).unwrap_or(1.0);
    let reference = previous_font.max(next_font).max(1.0);
    (previous_font - next_font).abs() / reference <= 0.15
}

fn merge(previous: &mut PdfParagraph, next: PdfParagraph) {
    append_line(
        &mut previous.text,
        &mut previous.char_sources,
        &next.text,
        &next.char_sources,
    );
    previous.lines.extend(next.lines);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::{PdfBox, PdfChar};

    fn page(lines: &[&str]) -> PdfPage {
        page_with_font(lines, 12.0)
    }

    fn page_with_font(lines: &[&str], font_size: f32) -> PdfPage {
        let blocks = lines
            .iter()
            .enumerate()
            .map(|(row, line)| (*line, 700.0 - row as f32 * 18.0))
            .collect::<Vec<_>>();
        page_at(&blocks, font_size)
    }

    fn page_at(lines: &[(&str, f32)], font_size: f32) -> PdfPage {
        let mut chars = Vec::new();
        for (line, baseline) in lines {
            for (column, text) in line.chars().enumerate() {
                let left = 72.0 + column as f32 * 7.0;
                chars.push(PdfChar {
                    text,
                    bounds: PdfBox {
                        left,
                        bottom: *baseline,
                        right: left + 7.0,
                        top: baseline + font_size,
                    },
                    origin_x: left,
                    origin_y: *baseline,
                    font_size,
                    rotation_degrees: 0.0,
                });
            }
        }

        PdfPage {
            text: lines
                .iter()
                .map(|(line, _)| *line)
                .collect::<Vec<_>>()
                .join("\n"),
            chars,
            width: 612.0,
            height: 792.0,
            structure_order: None,
        }
    }

    fn paragraph(text: &str) -> PdfParagraph {
        let page = page(&[text]);
        pdf_layout::paragraphs(&page)
            .into_iter()
            .next()
            .expect("one paragraph")
    }

    #[test]
    fn ligatures_quotes_and_dashes_are_normalized() {
        let paragraph = paragraph("The ﬁnal “quote” isn’t an em—dash.");

        assert_eq!(
            normalize(&paragraph).text,
            "The final \"quote\" isn't an em-dash."
        );
    }

    #[test]
    fn wrapped_lines_join_and_line_end_hyphenation_is_removed() {
        let page = page(&["A hyphen-", "ated line wraps", "onto a third line."]);

        let paragraphs = document(&[page]).unwrap();

        assert_eq!(
            paragraphs[0].text,
            "A hyphenated line wraps onto a third line."
        );
        assert_eq!(paragraphs[0].lines.len(), 3);
    }

    #[test]
    fn verse_keeps_line_breaks_in_speech_text() {
        let page = page_at(
            &[
                ("Roses are red,", 700.0),
                ("Violets are blue,", 684.0),
                ("Sugar is sweet,", 640.0),
                ("And so are you.", 624.0),
            ],
            12.0,
        );

        let paragraphs = document(&[page]).unwrap();

        assert_eq!(paragraphs.len(), 2);
        assert!(paragraphs.iter().all(|paragraph| paragraph.verse));
        assert_eq!(
            paragraphs
                .iter()
                .map(|paragraph| paragraph.text.as_str())
                .collect::<Vec<_>>(),
            [
                "Roses are red,\nViolets are blue,",
                "Sugar is sweet,\nAnd so are you."
            ]
        );
    }

    #[test]
    fn verse_does_not_stitch_across_a_page_break() {
        let first = page_at(
            &[
                ("Roses are red,", 700.0),
                ("Violets are blue,", 684.0),
                ("Sugar is sweet,", 640.0),
                ("So listen close", 624.0),
            ],
            12.0,
        );
        let second = page(&["And so are you.", "A new page starts."]);

        let paragraphs = document(&[first, second]).unwrap();

        assert_eq!(paragraphs.len(), 3);
        assert!(paragraphs[0].verse);
        assert!(paragraphs[1].verse);
    }

    #[test]
    fn a_real_compound_hyphen_is_kept() {
        let page = page(&["The Anglo-", "Saxon text."]);

        let paragraphs = document(&[page]).unwrap();

        assert_eq!(paragraphs[0].text, "The Anglo-Saxon text.");
    }

    #[test]
    fn continuation_stitches_across_a_page_break() {
        let first = page(&["The sentence continues"]);
        let second = page(&["on the next page."]);

        let paragraphs = document(&[first, second]).unwrap();

        assert_eq!(paragraphs.len(), 1);
        assert_eq!(
            paragraphs[0].text,
            "The sentence continues on the next page."
        );
        assert_eq!(paragraphs[0].lines.len(), 2);
    }

    #[test]
    fn finished_sentences_do_not_stitch_across_a_page_break() {
        let first = page(&["The first page is finished."]);
        let second = page(&["A new page starts here."]);

        let paragraphs = document(&[first, second]).unwrap();

        assert_eq!(
            paragraphs
                .iter()
                .map(|paragraph| paragraph.text.as_str())
                .collect::<Vec<_>>(),
            ["The first page is finished.", "A new page starts here."]
        );
    }

    #[test]
    fn a_font_change_blocks_page_break_stitching() {
        let first = page(&["A heading without punctuation"]);
        let second = page_with_font(&["A body paragraph follows."], 15.0);

        let paragraphs = document(&[first, second]).unwrap();

        assert_eq!(paragraphs.len(), 2);
    }

    #[test]
    fn scanned_pages_are_skipped_without_an_error() {
        let empty = page(&[]);
        let text = page(&["Readable text."]);

        let paragraphs = document(&[empty, text]).unwrap();

        assert_eq!(paragraphs[0].text, "Readable text.");
    }

    #[test]
    fn a_damaged_text_layer_reports_a_typed_error() {
        let mut damaged = page(&[]);
        damaged.text = "�".repeat(20);
        damaged.chars = (0..20)
            .map(|index| PdfChar {
                text: '�',
                bounds: PdfBox {
                    left: index as f32 * 7.0,
                    bottom: 700.0,
                    right: index as f32 * 7.0 + 7.0,
                    top: 712.0,
                },
                origin_x: index as f32 * 7.0,
                origin_y: 700.0,
                font_size: 12.0,
                rotation_degrees: 0.0,
            })
            .collect();

        let error = document(&[damaged]).unwrap_err();

        assert_eq!(error, PdfTextError::UnreadableTextLayer { page_index: 0 });
        assert!(
            error
                .to_string()
                .starts_with("PDF text layer on page 0 is unreadable")
        );
    }

    #[test]
    fn a_mojibake_text_layer_reports_a_typed_error() {
        let mut damaged = page(&[]);
        damaged.text = "Ã©".repeat(10);
        damaged.chars = damaged
            .text
            .chars()
            .enumerate()
            .map(|(index, text)| PdfChar {
                text,
                bounds: PdfBox {
                    left: index as f32 * 7.0,
                    bottom: 700.0,
                    right: index as f32 * 7.0 + 7.0,
                    top: 712.0,
                },
                origin_x: index as f32 * 7.0,
                origin_y: 700.0,
                font_size: 12.0,
                rotation_degrees: 0.0,
            })
            .collect();

        assert!(is_unreadable(&damaged));
    }

    #[test]
    fn text_without_mapped_characters_is_unreadable() {
        let mut page = page(&[]);
        page.text = "Not mapped to characters.".to_owned();

        assert!(is_unreadable(&page));
    }

    #[test]
    fn ordinary_text_is_readable() {
        let page = page(&["Ordinary text, with punctuation!"]);

        assert!(!is_unreadable(&page));
        assert!(has_text(&page));
    }

    #[test]
    fn a_page_without_extractable_text_is_scanned() {
        assert!(!has_text(&page(&[])));

        let mut whitespace = page(&[]);
        whitespace.text = " \n\t".to_owned();
        assert!(!has_text(&whitespace));
    }
}
