//! Chapter detection and the shared chapter model.
//!
//! EPUB and PDF provide their own outline data. Markdown and plain text are
//! parsed here while their visual paragraphs are built, so chapter targets stay
//! aligned with the paragraph stream used by the reading view and playback.

use std::path::Path;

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
pub fn markdown(text: &str) -> (Vec<String>, Vec<Chapter>) {
    let raw_lines = text.lines().collect::<Vec<_>>();
    let lines = raw_lines.iter().map(|line| line.trim()).collect::<Vec<_>>();
    let mut paragraphs = Vec::new();
    let mut chapters = Vec::new();
    let mut current = String::new();
    let mut in_fence = false;
    let mut index = 0;

    while index < lines.len() {
        let line = lines[index];

        if is_fence(line) {
            in_fence = !in_fence;
            push_line(&mut current, line);
            index += 1;
            continue;
        }

        if !in_fence {
            if let Some((level, title)) = atx_heading(raw_lines[index]) {
                flush(&mut current, &mut paragraphs);
                paragraphs.push(line.to_owned());
                push_chapter(&mut chapters, title, depth(level), paragraphs.len() - 1);
                index += 1;
                continue;
            }

            if !line.is_empty()
                && index + 1 < lines.len()
                && setext_level(lines[index + 1]).is_some()
            {
                let level = setext_level(lines[index + 1]).unwrap_or(1);
                flush(&mut current, &mut paragraphs);
                paragraphs.push(line.to_owned());
                push_chapter(
                    &mut chapters,
                    line.to_owned(),
                    depth(level),
                    paragraphs.len() - 1,
                );
                index += 2;
                continue;
            }
        }

        if line.is_empty() {
            flush(&mut current, &mut paragraphs);
        } else {
            push_line(&mut current, line);
        }
        index += 1;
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

fn depth(level: u8) -> usize {
    usize::from(level.saturating_sub(1))
}

fn flush(current: &mut String, paragraphs: &mut Vec<String>) {
    if !current.is_empty() {
        paragraphs.push(std::mem::take(current));
    }
}

fn push_line(current: &mut String, line: &str) {
    if !current.is_empty() {
        current.push(' ');
    }
    current.push_str(line);
}

fn is_fence(line: &str) -> bool {
    line.starts_with("```") || line.starts_with("~~~")
}

fn atx_heading(line: &str) -> Option<(u8, String)> {
    let indent = line
        .chars()
        .take_while(|character| *character == ' ')
        .count();
    if indent > 3 {
        return None;
    }
    let line = &line[indent..];
    let hashes = line
        .chars()
        .take_while(|character| *character == '#')
        .count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &line[hashes..];
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let title = rest.trim().trim_end_matches('#').trim();
    (!title.is_empty()).then(|| (hashes as u8, title.to_owned()))
}

fn setext_level(line: &str) -> Option<u8> {
    let line = line.trim();
    if !line.is_empty() && line.chars().all(|character| character == '=') {
        Some(1)
    } else if !line.is_empty() && line.chars().all(|character| character == '-') {
        Some(2)
    } else {
        None
    }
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

        assert_eq!(paragraphs, ["# One", "text", "## Part Two ##", "more"]);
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

        assert_eq!(paragraphs, ["``` # Not a heading ```", "# Heading"]);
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
