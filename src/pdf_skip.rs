use std::collections::{HashMap, HashSet};

use crate::pdf::PdfPage;
use crate::pdf_layout::{self, PdfLine};

/// Removes non-prose blocks from every page before paragraph reconstruction.
///
/// The result is parallel to `pages`: one line list per page, in reading order.
pub fn document(pages: &[PdfPage]) -> Vec<Vec<PdfLine>> {
    let mut lines: Vec<Vec<PdfLine>> = pages.iter().map(page_lines).collect();
    let mut stats = SkipStats::default();
    for (page, page_lines) in pages.iter().zip(&lines) {
        stats.add_page(page, page_lines);
    }

    for (page, page_lines) in pages.iter().zip(lines.iter_mut()) {
        *page_lines = stats.filter_page(page, std::mem::take(page_lines));
    }

    lines
}

/// Reads and strips one page's lines without applying prose filters.
pub(crate) fn page_lines(page: &PdfPage) -> Vec<PdfLine> {
    strip_superscripts(pdf_layout::lines(page))
}

/// Cross-page statistics used to filter prose blocks. Lazy extraction adds a
/// page at a time, so the same counters must work incrementally.
#[derive(Debug, Default)]
pub(crate) struct SkipStats {
    font_weights: HashMap<i32, usize>,
    margin_counts: HashMap<String, usize>,
    large_counts: HashMap<(u32, String), usize>,
    page_count: usize,
}

impl SkipStats {
    pub(crate) fn add_page(&mut self, page: &PdfPage, lines: &[PdfLine]) {
        self.page_count += 1;

        for line in lines {
            let key = (line.font_size.max(1.0) * 10.0).round() as i32;
            let weight = line
                .text
                .chars()
                .filter(|character| !character.is_whitespace())
                .count()
                .max(1);
            *self.font_weights.entry(key).or_default() += weight;

            let repeated = repeat_key(&line.text);
            if repeated.is_empty() {
                continue;
            }
            if in_margin(line, page) {
                *self.margin_counts.entry(repeated.clone()).or_default() += 1;
            }
            // The body font is not known until enough pages have been added,
            // so keep each line's size and filter on the current body font.
            *self
                .large_counts
                .entry((line.font_size.to_bits(), repeated))
                .or_default() += 1;
        }
    }

    pub(crate) fn filter_page(&self, page: &PdfPage, lines: Vec<PdfLine>) -> Vec<PdfLine> {
        let body_font = self.body_font();
        let needed = self.page_count.div_ceil(2).max(2);
        let repeated_margins = self
            .margin_counts
            .iter()
            .filter(|(_, count)| **count >= needed)
            .map(|(key, _)| key.clone())
            .collect::<HashSet<_>>();
        let repeated_large = self
            .large_counts
            .iter()
            .filter(|((font, _), count)| {
                f32::from_bits(*font) >= 1.5 * body_font && **count >= needed
            })
            .map(|((_, key), _)| key.clone())
            .collect::<HashSet<_>>();

        let mut lines = lines;
        filter_page(
            page,
            &mut lines,
            body_font,
            &repeated_margins,
            &repeated_large,
        );
        lines
    }

    fn body_font(&self) -> f32 {
        self.font_weights
            .iter()
            .max_by(|a, b| a.1.cmp(b.1).then_with(|| a.0.cmp(b.0)))
            .map(|(font, _)| *font as f32 / 10.0)
            .unwrap_or(12.0)
    }
}

fn filter_page(
    page: &PdfPage,
    lines: &mut Vec<PdfLine>,
    body_font: f32,
    repeated_margins: &HashSet<String>,
    repeated_large: &HashSet<String>,
) {
    let table_lines = table_line_indices(lines);
    let mut kept = Vec::with_capacity(lines.len());

    for (index, line) in std::mem::take(lines).into_iter().enumerate() {
        let key = repeat_key(&line.text);
        let in_margin = in_margin(&line, page);

        if is_rotated(&line)
            || line.font_size >= 2.5 * body_font
            || is_small_label(&line, body_font, page)
            || table_lines.contains(&index)
            || has_table_gaps(&line)
        {
            continue;
        }

        if in_margin && (repeated_margins.contains(&key) || is_page_number(&line.text)) {
            continue;
        }

        if line.font_size >= 1.5 * body_font && repeated_large.contains(&key) {
            continue;
        }

        kept.push(line);
    }

    *lines = kept;
}

fn strip_superscripts(lines: Vec<PdfLine>) -> Vec<PdfLine> {
    lines
        .into_iter()
        .filter_map(|mut line| {
            if line.text.trim().is_empty() {
                return None;
            }

            let reference = line.font_size.max(1.0);
            let chars = line
                .chars
                .iter()
                .filter(|character| {
                    !(character.font_size <= 0.85 * reference
                        && character.origin_y >= line.baseline + 0.12 * reference)
                })
                .cloned()
                .collect::<Vec<_>>();

            if chars.len() == line.chars.len() {
                return Some(line);
            }
            if chars.is_empty() {
                return None;
            }

            let (text, text_sources) = pdf_layout::line_text_and_sources(&chars);
            line.text = text;
            line.chars = chars;
            line.text_sources = text_sources;
            (!line.text.is_empty()).then_some(line)
        })
        .collect()
}

fn in_margin(line: &PdfLine, page: &PdfPage) -> bool {
    const MARGIN: f32 = 0.12;
    line.bounds.top >= page.height * (1.0 - MARGIN) || line.bounds.bottom <= page.height * MARGIN
}

fn is_small_label(line: &PdfLine, body_font: f32, page: &PdfPage) -> bool {
    let ratio = line.font_size.max(1.0) / body_font.max(1.0);
    ratio <= 0.85 || (ratio <= 0.9 && line.bounds.top <= 0.35 * page.height)
}

fn is_rotated(line: &PdfLine) -> bool {
    let mut angles = line
        .chars
        .iter()
        .map(|character| {
            let angle = character.rotation_degrees.rem_euclid(360.0);
            if angle > 180.0 { 360.0 - angle } else { angle }
        })
        .collect::<Vec<_>>();
    if angles.is_empty() {
        return false;
    }
    angles.sort_by(f32::total_cmp);
    angles[angles.len() / 2] > 15.0
}

fn table_line_indices(lines: &[PdfLine]) -> HashSet<usize> {
    let mut skip = HashSet::new();

    let mut by_baseline: HashMap<i32, Vec<usize>> = HashMap::new();
    let mut by_column_baseline: HashMap<(usize, i32), Vec<usize>> = HashMap::new();
    for (index, line) in lines.iter().enumerate() {
        let baseline = (line.baseline * 2.0).round() as i32;
        by_baseline.entry(baseline).or_default().push(index);
        by_column_baseline
            .entry((line.column, baseline))
            .or_default()
            .push(index);
    }

    for group in by_baseline.values() {
        if group.len() >= 3 && group.iter().all(|index| is_short(&lines[*index])) {
            skip.extend(group.iter().copied());
        }
    }
    for group in by_column_baseline.values() {
        if group.len() >= 2 && group.iter().all(|index| is_short(&lines[*index])) {
            skip.extend(group.iter().copied());
        }
    }

    skip
}

fn is_short(line: &PdfLine) -> bool {
    line.text
        .chars()
        .filter(|character| !character.is_whitespace())
        .count()
        <= 40
}

fn has_table_gaps(line: &PdfLine) -> bool {
    let threshold = 1.8 * line.font_size.max(1.0);
    line.chars
        .windows(2)
        .filter(|pair| pair[1].bounds.left - pair[0].bounds.right > threshold)
        .count()
        >= 2
}

fn is_page_number(text: &str) -> bool {
    let tokens = text
        .to_lowercase()
        .split(|character: char| {
            character.is_whitespace() || matches!(character, '-' | '–' | '—' | '/' | '|' | '.')
        })
        .filter(|token| !token.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();

    if tokens.is_empty() {
        return false;
    }

    let mut has_number = false;
    for token in &tokens {
        if matches!(token.as_str(), "page" | "pages" | "p" | "of") {
            continue;
        }
        if token.chars().all(|character| character.is_ascii_digit()) {
            has_number = true;
            continue;
        }
        if is_roman_numeral(token) {
            has_number = true;
            continue;
        }
        return false;
    }
    has_number
}

fn is_roman_numeral(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= 8
        && token
            .chars()
            .all(|character| matches!(character, 'i' | 'v' | 'x' | 'l' | 'c' | 'd' | 'm'))
}

fn repeat_key(text: &str) -> String {
    let mut key = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_ascii_digit() {
            key.push('#');
        } else if character.is_alphanumeric() {
            key.extend(character.to_lowercase());
        } else if character.is_whitespace() {
            key.push(' ');
        }
    }
    key.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::{PdfBox, PdfChar, PdfPage};

    fn page(blocks: &[(&str, f32, f32, f32)]) -> PdfPage {
        let mut chars = Vec::new();
        for (text, left, baseline, font_size) in blocks {
            let mut x = *left;
            for character in text.chars() {
                let width = 0.5 * font_size;
                chars.push(PdfChar {
                    text: character,
                    bounds: PdfBox {
                        left: x,
                        bottom: *baseline,
                        right: x + width,
                        top: baseline + font_size,
                    },
                    origin_x: x,
                    origin_y: *baseline,
                    font_size: *font_size,
                    rotation_degrees: 0.0,
                });
                x += width;
            }
        }

        PdfPage {
            text: blocks
                .iter()
                .map(|(text, _, _, _)| *text)
                .collect::<Vec<_>>()
                .join("\n"),
            chars,
            width: 612.0,
            height: 792.0,
            structure_order: None,
        }
    }

    fn text_lines(lines: &[PdfLine]) -> Vec<&str> {
        lines.iter().map(|line| line.text.as_str()).collect()
    }

    #[test]
    fn repeated_headers_and_footers_are_skipped() {
        let first = page(&[
            ("Running header", 72.0, 770.0, 12.0),
            ("Body text on the first page.", 72.0, 650.0, 12.0),
            ("1", 72.0, 30.0, 12.0),
        ]);
        let second = page(&[
            ("Running header", 72.0, 770.0, 12.0),
            ("Body text on the second page.", 72.0, 650.0, 12.0),
            ("2", 72.0, 30.0, 12.0),
        ]);

        let pages = document(&[first, second]);

        assert_eq!(text_lines(&pages[0]), ["Body text on the first page."]);
        assert_eq!(text_lines(&pages[1]), ["Body text on the second page."]);
    }

    #[test]
    fn a_single_page_number_is_skipped_without_repetition() {
        let page = page(&[
            ("A body paragraph.", 72.0, 650.0, 12.0),
            ("Page 7 of 20", 72.0, 30.0, 12.0),
        ]);

        assert_eq!(text_lines(&document(&[page])[0]), ["A body paragraph."]);
    }

    #[test]
    fn a_footnote_block_and_superscript_are_skipped() {
        let page = page(&[
            ("Body text with a note", 72.0, 650.0, 12.0),
            ("A second body line here.", 72.0, 630.0, 12.0),
            ("And a third body line.", 72.0, 610.0, 12.0),
            ("1", 200.0, 660.0, 7.0),
            ("1 Footnote text at the bottom.", 72.0, 180.0, 9.0),
        ]);

        assert_eq!(
            text_lines(&document(&[page])[0]),
            [
                "Body text with a note",
                "A second body line here.",
                "And a third body line."
            ]
        );
    }

    #[test]
    fn table_rows_and_figure_labels_are_skipped() {
        let page = page(&[
            ("Body text before the table.", 72.0, 680.0, 12.0),
            ("Name", 72.0, 620.0, 12.0),
            ("Qty", 200.0, 620.0, 12.0),
            ("Price", 300.0, 620.0, 12.0),
            ("Figure 1", 72.0, 520.0, 8.0),
            ("Body text after the table.", 72.0, 480.0, 12.0),
        ]);

        assert_eq!(
            text_lines(&document(&[page])[0]),
            ["Body text before the table.", "Body text after the table."]
        );
    }

    #[test]
    fn rotated_and_watermark_text_are_skipped() {
        let mut watermark_page = page(&[
            ("Body text.", 72.0, 650.0, 12.0),
            ("DRAFT", 72.0, 400.0, 40.0),
        ]);
        watermark_page
            .chars
            .extend("Rotated".chars().enumerate().map(|(index, text)| PdfChar {
                text,
                bounds: PdfBox {
                    left: 72.0 + index as f32 * 6.0,
                    bottom: 300.0,
                    right: 78.0 + index as f32 * 6.0,
                    top: 312.0,
                },
                origin_x: 72.0 + index as f32 * 6.0,
                origin_y: 300.0,
                font_size: 12.0,
                rotation_degrees: 90.0,
            }));
        watermark_page.text.push_str("\nRotated");

        assert_eq!(text_lines(&document(&[watermark_page])[0]), ["Body text."]);
    }

    #[test]
    fn prose_lines_on_the_same_baseline_in_two_columns_survive() {
        let page = page(&[
            ("Left column text.", 72.0, 650.0, 12.0),
            ("Right column text.", 350.0, 650.0, 12.0),
        ]);

        assert_eq!(pdf_layout::lines(&page).len(), 2);
        assert_eq!(
            text_lines(&document(&[page])[0]),
            ["Left column text.", "Right column text."]
        );
    }

    #[test]
    fn page_number_patterns_are_recognized() {
        for text in ["12", "Page 12", "12 of 30", "- iv -", "p. 7"] {
            assert!(is_page_number(text), "{text}");
        }
        for text in ["The year 2024 began.", "Page one", "Chapter 12"] {
            assert!(!is_page_number(text), "{text}");
        }
    }

    #[test]
    fn repeated_text_keys_ignore_page_number_changes() {
        assert_eq!(repeat_key("Page 12"), repeat_key("Page 13"));
        assert_ne!(repeat_key("Page 12"), repeat_key("Chapter 12"));
    }
}
