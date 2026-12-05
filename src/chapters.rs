//! Chapter detection and the shared chapter model.
//!
//! EPUB and PDF provide their own outline data. Markdown and plain text are
//! parsed here while their visual paragraphs are built, so chapter targets stay
//! aligned with the paragraph stream used by the reading view and playback.

use std::path::Path;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::epub::EpubDocument;

/// One jump target in reading order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChapterTarget {
    /// Paragraph index in the `Document` paragraph stream.
    Paragraph(usize),
    /// PDF page index. Resolved to a paragraph when the page is extracted.
    PdfPage(usize),
}

/// One chapter row for `[`/`]` navigation and the table-of-contents overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub title: String,
    /// Nesting depth for the TOC overlay. Top-level chapters are 0.
    pub depth: usize,
    pub target: ChapterTarget,
}

/// Splits Markdown into visual paragraphs and heading chapters.
///
/// CommonMark inline markup is parsed away here: the reading view and TTS both
/// see the visible text only. Inline images are skipped, while code blocks stay
/// visible and speakable.
pub fn markdown(text: &str) -> (Vec<String>, Vec<Chapter>) {
    let mut paragraphs = Vec::new();
    let mut chapters = Vec::new();
    let mut current = String::new();
    let mut skip_image = 0usize;

    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_TASKLISTS;
    for event in Parser::new_ext(text, options) {
        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { .. } => {
                    flush(&mut current, &mut paragraphs);
                }
                Tag::Paragraph
                | Tag::Item
                | Tag::DefinitionListTitle
                | Tag::DefinitionListDefinition => {
                    flush(&mut current, &mut paragraphs);
                }
                Tag::BlockQuote(_)
                | Tag::FootnoteDefinition(_)
                | Tag::TableRow
                | Tag::TableHead => {
                    flush(&mut current, &mut paragraphs);
                }
                Tag::CodeBlock(_) => {
                    flush(&mut current, &mut paragraphs);
                }
                Tag::Image { .. } => skip_image += 1,
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Heading(level) => {
                    if let Some(title) = flush(&mut current, &mut paragraphs) {
                        push_chapter(
                            &mut chapters,
                            title,
                            heading_depth(level),
                            paragraphs.len() - 1,
                        );
                    }
                }
                TagEnd::Paragraph
                | TagEnd::Item
                | TagEnd::DefinitionListTitle
                | TagEnd::DefinitionListDefinition
                | TagEnd::BlockQuote(_)
                | TagEnd::FootnoteDefinition
                | TagEnd::Table
                | TagEnd::TableHead
                | TagEnd::TableRow => {
                    flush(&mut current, &mut paragraphs);
                }
                TagEnd::CodeBlock => {
                    flush_code(&mut current, &mut paragraphs);
                }
                TagEnd::Image => skip_image = skip_image.saturating_sub(1),
                TagEnd::TableCell => push_space(&mut current),
                _ => {}
            },
            Event::Text(value) | Event::Code(value) => {
                if skip_image == 0 {
                    current.push_str(&value);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if skip_image == 0 {
                    push_space(&mut current);
                }
            }
            Event::Rule => {
                flush(&mut current, &mut paragraphs);
            }
            Event::Html(_)
            | Event::InlineHtml(_)
            | Event::FootnoteReference(_)
            | Event::TaskListMarker(_) => {}
            _ => {}
        }
    }

    flush(&mut current, &mut paragraphs);
    (paragraphs, chapters)
}

/// Splits plain text into visual paragraphs and conservative chapter headings.
pub fn plain_text(text: &str) -> (Vec<String>, Vec<Chapter>) {
    let mut paragraphs = Vec::new();
    let mut chapters = Vec::new();
    let mut current = String::new();

    for line in text.lines().map(str::trim) {
        if line.is_empty() {
            flush(&mut current, &mut paragraphs);
            continue;
        }

        if plain_text_heading(line) {
            flush(&mut current, &mut paragraphs);
            paragraphs.push(line.to_owned());
            push_chapter(&mut chapters, line.to_owned(), 0, paragraphs.len() - 1);
            continue;
        }

        push_line(&mut current, line);
    }

    flush(&mut current, &mut paragraphs);
    (paragraphs, chapters)
}

/// Builds EPUB chapters from the TOC, falling back to linear spine chapters.
pub fn epub_chapters(
    epub: &EpubDocument,
    chapter_starts: &[usize],
    paragraph_count: usize,
) -> Vec<Chapter> {
    let mut chapters = Vec::new();
    flatten_toc(&epub.toc, 0, chapter_starts, paragraph_count, &mut chapters);

    if chapters.is_empty() {
        for chapter in &epub.chapters {
            if !chapter.linear {
                continue;
            }
            let Some(start) = chapter_start(chapter_starts, chapter.index, paragraph_count) else {
                continue;
            };
            let title = chapter
                .title
                .as_deref()
                .filter(|title| !title.trim().is_empty())
                .map(str::to_owned)
                .or_else(|| {
                    Path::new(&chapter.href)
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .map(str::to_owned)
                })
                .unwrap_or_else(|| format!("Chapter {}", chapter.index + 1));
            chapters.push(Chapter {
                title,
                depth: 0,
                target: ChapterTarget::Paragraph(start),
            });
        }
    }

    chapters
}

fn flatten_toc(
    entries: &[crate::epub::TocEntry],
    depth: usize,
    chapter_starts: &[usize],
    paragraph_count: usize,
    chapters: &mut Vec<Chapter>,
) {
    for entry in entries {
        if !entry.title.trim().is_empty()
            && let Some(chapter) = entry.chapter
            && let Some(start) = chapter_start(chapter_starts, chapter, paragraph_count)
        {
            chapters.push(Chapter {
                title: entry.title.clone(),
                depth,
                target: ChapterTarget::Paragraph(start),
            });
        }
        flatten_toc(
            &entry.children,
            depth + 1,
            chapter_starts,
            paragraph_count,
            chapters,
        );
    }
}

fn chapter_start(starts: &[usize], chapter: usize, paragraph_count: usize) -> Option<usize> {
    let start = *starts.get(chapter)?;
    let end = starts.get(chapter + 1).copied().unwrap_or(paragraph_count);
    (start < end).then_some(start)
}

fn push_chapter(chapters: &mut Vec<Chapter>, title: String, depth: usize, paragraph: usize) {
    if title.trim().is_empty() {
        return;
    }
    chapters.push(Chapter {
        title: title.trim().to_owned(),
        depth,
        target: ChapterTarget::Paragraph(paragraph),
    });
}

fn heading_depth(level: HeadingLevel) -> usize {
    match level {
        HeadingLevel::H1 => 0,
        HeadingLevel::H2 => 1,
        HeadingLevel::H3 => 2,
        HeadingLevel::H4 => 3,
        HeadingLevel::H5 => 4,
        HeadingLevel::H6 => 5,
    }
}

fn flush(current: &mut String, paragraphs: &mut Vec<String>) -> Option<String> {
    let text = current.split_whitespace().collect::<Vec<_>>().join(" ");
    current.clear();
    if text.is_empty() {
        None
    } else {
        paragraphs.push(text.clone());
        Some(text)
    }
}

fn flush_code(current: &mut String, paragraphs: &mut Vec<String>) {
    let text = current.trim().to_owned();
    current.clear();
    if !text.is_empty() {
        paragraphs.push(text);
    }
}

fn push_space(current: &mut String) {
    if !current.is_empty() && !current.ends_with(char::is_whitespace) {
        current.push(' ');
    }
}

fn push_line(current: &mut String, line: &str) {
    if !current.is_empty() {
        current.push(' ');
    }
    current.push_str(line);
}

fn plain_text_heading(line: &str) -> bool {
    if line.chars().count() > 80 || line.ends_with(['.', ',', ';', ':', '!', '?']) {
        return false;
    }
    let mut words = line.split_whitespace();
    let Some(label) = words.next() else {
        return false;
    };
    if !matches!(
        label.to_ascii_lowercase().as_str(),
        "chapter" | "part" | "book" | "volume" | "section"
    ) {
        return false;
    }
    let Some(number) = words.next() else {
        return false;
    };
    if number.ends_with(['.', ',', ';', ':', '!', '?']) {
        return false;
    }
    number.starts_with(|character: char| character.is_ascii_digit())
        || is_roman(number)
        || is_number_word(number)
}

fn is_roman(word: &str) -> bool {
    !word.is_empty()
        && word.chars().all(|character| {
            matches!(
                character.to_ascii_uppercase(),
                'I' | 'V' | 'X' | 'L' | 'C' | 'D' | 'M'
            )
        })
}

fn is_number_word(word: &str) -> bool {
    matches!(
        word.to_ascii_lowercase().as_str(),
        "one"
            | "two"
            | "three"
            | "four"
            | "five"
            | "six"
            | "seven"
            | "eight"
            | "nine"
            | "ten"
            | "eleven"
            | "twelve"
            | "thirteen"
            | "fourteen"
            | "fifteen"
            | "sixteen"
            | "seventeen"
            | "eighteen"
            | "nineteen"
            | "twenty"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(chapters: &[Chapter]) -> Vec<(&str, usize)> {
        chapters
            .iter()
            .map(|chapter| (chapter.title.as_str(), chapter.depth))
            .collect()
    }

    #[test]
    fn markdown_atx_heads_split_from_body_text() {
        let (paragraphs, chapters) = markdown("# One\ntext\n\n## Part Two ##\nmore");

        assert_eq!(paragraphs, ["One", "text", "Part Two", "more"]);
        assert_eq!(titles(&chapters), [("One", 0), ("Part Two", 1)]);
        assert_eq!(chapters[0].target, ChapterTarget::Paragraph(0));
        assert_eq!(chapters[1].target, ChapterTarget::Paragraph(2));
    }

    #[test]
    fn markdown_setext_heads_use_the_line_above_the_underline() {
        let (paragraphs, chapters) = markdown("Title\n=====\n\nBody\n\nSub\n---");

        assert_eq!(paragraphs, ["Title", "Body", "Sub"]);
        assert_eq!(titles(&chapters), [("Title", 0), ("Sub", 1)]);
    }

    #[test]
    fn markdown_fences_suppress_heading_detection() {
        let (paragraphs, chapters) = markdown("```\n# Not a heading\n```\n# Heading");

        assert_eq!(paragraphs, ["# Not a heading", "Heading"]);
        assert_eq!(titles(&chapters), [("Heading", 0)]);
    }

    #[test]
    fn markdown_indented_code_is_not_a_heading() {
        let (_, chapters) = markdown("    # Not a heading\n\n# Heading");

        assert_eq!(titles(&chapters), [("Heading", 0)]);
    }

    #[test]
    fn markdown_without_headings_has_no_chapters() {
        let (paragraphs, chapters) = markdown("Just body text.\nStill body.");

        assert_eq!(paragraphs, ["Just body text. Still body."]);
        assert!(chapters.is_empty());
    }

    #[test]
    fn markdown_inline_markup_is_removed_from_display_and_speech_text() {
        let (paragraphs, _) = markdown(
            "**example highlight**\n\n\
             ***both*** and **bold with *italic* inside**, snake_case_name,\n\
             \\*literal asterisks\\*, `**not bold**`, and **unfinished\n\n\
             [label](https://example.com) ![alt](image.png)\n\n\
             `**code**`",
        );

        assert_eq!(
            paragraphs,
            [
                "example highlight",
                "both and bold with italic inside, snake_case_name, *literal asterisks*, **not bold**, and **unfinished",
                "label",
                "**code**",
            ]
        );
    }

    #[test]
    fn markdown_rich_fixture_matches_the_golden_output() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chapters");
        let markdown_text = std::fs::read_to_string(root.join("rich.md")).unwrap();
        let expected = std::fs::read_to_string(root.join("rich.snap")).unwrap();

        let (paragraphs, chapters) = markdown(&markdown_text);
        let mut actual = String::from("PARAGRAPHS\n");
        for (index, paragraph) in paragraphs.iter().enumerate() {
            actual.push_str(&format!("{index}|{paragraph}\n"));
        }
        actual.push_str("CHAPTERS\n");
        for chapter in &chapters {
            let target = match chapter.target {
                ChapterTarget::Paragraph(paragraph) => paragraph,
                ChapterTarget::PdfPage(_) => unreachable!(),
            };
            actual.push_str(&format!("{}|{}|{target}\n", chapter.title, chapter.depth));
        }

        assert_eq!(actual, expected);
    }

    #[test]
    fn plain_text_accepts_label_and_numeral_forms() {
        for line in [
            "Chapter One",
            "CHAPTER 12",
            "Part IV",
            "Book two",
            "Volume 3",
            "Section I",
        ] {
            assert!(plain_text_heading(line), "{line}");
        }
    }

    #[test]
    fn plain_text_rejects_body_sentences_and_long_lines() {
        for line in [
            "Chapter one is the beginning.",
            "Chapter",
            "Chapters One",
            "Sectional 4",
            "Chapter 1; The Start",
            &"Chapter One ".repeat(10),
        ] {
            assert!(!plain_text_heading(line), "{line}");
        }
    }

    #[test]
    fn plain_text_splits_a_heading_without_a_blank_line() {
        let (paragraphs, chapters) =
            plain_text("Chapter One\nBody starts here.\n\nChapter Two\nMore.");

        assert_eq!(
            paragraphs,
            ["Chapter One", "Body starts here.", "Chapter Two", "More."]
        );
        assert_eq!(titles(&chapters), [("Chapter One", 0), ("Chapter Two", 0)]);
    }

    #[test]
    fn plain_text_without_headings_matches_paragraph_segmentation() {
        let text = "First paragraph.\r\nStill first.\r\n\r\nSecond paragraph.";
        let (paragraphs, chapters) = plain_text(text);

        assert_eq!(paragraphs, crate::paragraph::segment(text));
        assert!(chapters.is_empty());
    }

    #[test]
    fn manual_chapter_fixtures_pin_the_documented_titles() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chapters");

        let markdown_text = std::fs::read_to_string(root.join("headings.md")).unwrap();
        let (_, markdown_chapters) = markdown(&markdown_text);
        assert_eq!(
            titles(&markdown_chapters),
            [("One", 0), ("Two", 1), ("Setext Three", 1)]
        );

        let plain_text_input = std::fs::read_to_string(root.join("plain.txt")).unwrap();
        let (_, plain_chapters) = plain_text(&plain_text_input);
        assert_eq!(
            titles(&plain_chapters),
            [("Chapter One", 0), ("CHAPTER II", 0), ("Chapter Three", 0)]
        );
    }
}
