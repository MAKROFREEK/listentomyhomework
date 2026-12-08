use crate::pdf::{PdfBox, PdfChar, PdfPage};

/// A reconstructed visual line in reading order.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfLine {
    pub text: String,
    pub bounds: PdfBox,
    pub baseline: f32,
    pub font_size: f32,
    pub column: usize,
    pub spans_columns: bool,
    pub chars: Vec<PdfChar>,
    /// Page index for the line. `pdf_layout` is page-local, so this starts at
    /// zero and the document assembler assigns the real page.
    pub page_index: usize,
    /// One entry per character in `text`: the index into `chars`. Inserted
    /// spaces have no source character.
    pub text_sources: Vec<Option<usize>>,
}

/// The source position of one spoken character. Bounds are in PDF points on
/// the page named by `page_index`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfCharSource {
    pub page_index: usize,
    pub bounds: PdfBox,
}

/// A reconstructed visual paragraph. Lines stay attached for verse and
/// highlight mapping later.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfParagraph {
    pub text: String,
    pub lines: Vec<PdfLine>,
    pub column: usize,
    /// True when the lines form verse, so line breaks carry meaning.
    pub verse: bool,
    /// One entry per character in `text`: the PDF character box that produced
    /// it. Inserted spaces, hyphens removed by de-hyphenation, and verse
    /// newlines have no box.
    pub char_sources: Vec<Option<PdfCharSource>>,
}

/// Reconstructs lines in geometric reading order: spanning lines first when
/// they sit above the columns, then each column top-to-bottom, left-to-right.
pub fn lines(page: &PdfPage) -> Vec<PdfLine> {
    let ranks = structure_ranks(page);
    let uses_structure = ranks
        .as_ref()
        .is_some_and(|ranks| ranks.iter().any(Option::is_some));
    let clustered = cluster_lines(&page.chars, ranks.as_deref());
    let mut lines: Vec<PdfLine> = if uses_structure {
        let mut ranked = clustered;
        ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| descending_top(&a.1, &b.1)));
        ranked.into_iter().map(|(_, line)| line).collect()
    } else {
        clustered.into_iter().map(|(_, line)| line).collect()
    };
    if lines.is_empty() {
        return lines;
    }

    let content_left = lines
        .iter()
        .map(|line| line.bounds.left)
        .fold(f32::INFINITY, f32::min);
    let content_right = lines
        .iter()
        .map(|line| line.bounds.right)
        .fold(f32::NEG_INFINITY, f32::max);
    let content_width = (content_right - content_left).max(1.0);
    let median_font = median(lines.iter().map(|line| line.font_size).collect::<Vec<_>>());

    let boundaries = column_boundaries(&lines, content_width, median_font);
    let columns = boundaries.len() + 1;

    for line in &mut lines {
        let (column, spans) = assign_column(line, &boundaries, content_left, content_width);
        line.column = column;
        line.spans_columns = spans && columns > 1;
    }

    if uses_structure {
        return lines;
    }

    let body_top = lines
        .iter()
        .filter(|line| !line.spans_columns)
        .map(|line| line.bounds.top)
        .fold(f32::NEG_INFINITY, f32::max);

    let mut spanning_before = Vec::new();
    let mut column_lines = Vec::new();
    let mut spanning_after = Vec::new();
    for line in lines {
        if line.spans_columns {
            if line.bounds.top >= body_top - 1.0 {
                spanning_before.push(line);
            } else {
                spanning_after.push(line);
            }
        } else {
            column_lines.push(line);
        }
    }

    spanning_before.sort_by(descending_top);
    column_lines.sort_by(|a, b| a.column.cmp(&b.column).then_with(|| descending_top(a, b)));
    spanning_after.sort_by(descending_top);

    spanning_before
        .into_iter()
        .chain(column_lines)
        .chain(spanning_after)
        .collect()
}

/// Reconstructs visual paragraphs from the ordered lines.
pub fn paragraphs(page: &PdfPage) -> Vec<PdfParagraph> {
    paragraphs_from(lines(page), page.width)
}

/// Reconstructs visual paragraphs from lines that a caller has already
/// reconstructed and filtered.
pub fn paragraphs_from(lines: Vec<PdfLine>, page_width: f32) -> Vec<PdfParagraph> {
    if lines.is_empty() {
        return Vec::new();
    }

    let mut body_left: Vec<f32> = Vec::new();
    for line in &lines {
        if line.spans_columns {
            continue;
        }
        if body_left.len() <= line.column {
            body_left.resize(line.column + 1, f32::INFINITY);
        }
        body_left[line.column] = body_left[line.column].min(line.bounds.left);
    }

    let mut paragraphs = Vec::new();
    let mut current: Vec<PdfLine> = Vec::new();

    for line in lines {
        if current.is_empty() {
            current.push(line);
            continue;
        }

        let previous = current.last().expect("non-empty paragraph");
        if starts_new_paragraph(previous, &line, &body_left) {
            paragraphs.push(make_paragraph(std::mem::take(&mut current)));
        }
        current.push(line);
    }

    if !current.is_empty() {
        paragraphs.push(make_paragraph(current));
    }

    mark_verse(&mut paragraphs, page_width);
    paragraphs
}

/// Marks short, left-aligned stanzas as verse. Two neighbouring stanzas must be
/// separated by a stanza gap; a single run of short lines is not enough, which
/// keeps wrapped prose with a short last line from becoming verse.
fn mark_verse(paragraphs: &mut [PdfParagraph], page_width: f32) {
    let candidates: Vec<bool> = paragraphs
        .iter()
        .map(|paragraph| verse_shape(paragraph, page_width))
        .collect();

    let mut verse = vec![false; paragraphs.len()];
    for index in 0..paragraphs.len().saturating_sub(1) {
        if candidates[index]
            && candidates[index + 1]
            && stanza_gap(&paragraphs[index], &paragraphs[index + 1])
        {
            verse[index] = true;
            verse[index + 1] = true;
        }
    }

    for (paragraph, is_verse) in paragraphs.iter_mut().zip(verse) {
        paragraph.verse = is_verse;
    }
}

fn verse_shape(paragraph: &PdfParagraph, page_width: f32) -> bool {
    if paragraph.lines.len() < 2 {
        return false;
    }

    let font = median(
        paragraph
            .lines
            .iter()
            .map(|line| line.font_size)
            .collect::<Vec<_>>(),
    );
    let tolerance = font.max(1.0);

    let mut minimum_left = f32::INFINITY;
    let mut maximum_left = f32::NEG_INFINITY;
    for line in &paragraph.lines {
        if line.column != paragraph.column
            || !is_short_verse_line(line, page_width)
            || line.spans_columns
        {
            return false;
        }
        minimum_left = minimum_left.min(line.bounds.left);
        maximum_left = maximum_left.max(line.bounds.left);
    }

    maximum_left - minimum_left <= tolerance
}

fn is_short_verse_line(line: &PdfLine, page_width: f32) -> bool {
    const MAX_CHARS: usize = 45;
    const MAX_WIDTH: f32 = 0.55;

    let characters = line
        .text
        .chars()
        .filter(|character| !character.is_whitespace())
        .count();
    characters <= MAX_CHARS && line.bounds.width() <= MAX_WIDTH * page_width.max(1.0)
}

fn stanza_gap(previous: &PdfParagraph, next: &PdfParagraph) -> bool {
    if previous.column != next.column {
        return false;
    }
    let (Some(last), Some(first)) = (previous.lines.last(), next.lines.first()) else {
        return false;
    };
    let reference = last.font_size.max(first.font_size).max(1.0);
    last.baseline - first.baseline >= 1.5 * reference
}

fn starts_new_paragraph(previous: &PdfLine, line: &PdfLine, body_left: &[f32]) -> bool {
    if previous.column != line.column
        || previous.spans_columns != line.spans_columns
        || semantic_font_change(previous.font_size, line.font_size)
    {
        return true;
    }

    let reference = previous.font_size.max(line.font_size).max(1.0);
    let baseline_gap = previous.baseline - line.baseline;
    if baseline_gap > 1.9 * reference || -baseline_gap > reference {
        return true;
    }

    let left = body_left
        .get(line.column)
        .copied()
        .unwrap_or(line.bounds.left);
    let previous_left = body_left
        .get(previous.column)
        .copied()
        .unwrap_or(previous.bounds.left);
    let indent = line.bounds.left - left;
    let previous_indent = previous.bounds.left - previous_left;

    indent > 0.75 * reference && previous_indent <= 0.75 * previous.font_size.max(1.0)
}

fn make_paragraph(lines: Vec<PdfLine>) -> PdfParagraph {
    let column = lines.first().map(|line| line.column).unwrap_or(0);
    let mut text = String::new();
    let mut char_sources = Vec::new();

    for line in &lines {
        if line.text.is_empty() {
            continue;
        }
        if !text.is_empty() {
            text.push(' ');
            char_sources.push(None);
        }
        for (position, character) in line.text.chars().enumerate() {
            text.push(character);
            char_sources.push(
                line.text_sources
                    .get(position)
                    .copied()
                    .flatten()
                    .map(|source| PdfCharSource {
                        page_index: line.page_index,
                        bounds: line.chars[source].bounds,
                    }),
            );
        }
    }

    PdfParagraph {
        text,
        lines,
        column,
        verse: false,
        char_sources,
    }
}

fn semantic_font_change(a: f32, b: f32) -> bool {
    let reference = a.max(b).max(1.0);
    (a - b).abs() / reference > 0.15
}

fn descending_top(a: &PdfLine, b: &PdfLine) -> std::cmp::Ordering {
    b.bounds
        .top
        .partial_cmp(&a.bounds.top)
        .unwrap_or(std::cmp::Ordering::Equal)
        .then_with(|| {
            a.bounds
                .left
                .partial_cmp(&b.bounds.left)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

fn structure_ranks(page: &PdfPage) -> Option<Vec<Option<usize>>> {
    let order = page.structure_order.as_ref()?;
    let mut ranks = vec![None; page.chars.len()];
    for (rank, &index) in order.iter().enumerate() {
        if let Some(slot) = ranks.get_mut(index)
            && slot.is_none()
        {
            *slot = Some(rank);
        }
    }
    Some(ranks)
}

/// One candidate line while characters are clustered by baseline. The summary
/// fields are recomputed when a character joins, so a page with many lines does
/// not rescan every group for every character.
struct LineGroup {
    members: Vec<(usize, PdfChar)>,
    baseline: f32,
    font_size: f32,
    left: f32,
    right: f32,
}

impl LineGroup {
    fn new(index: usize, character: PdfChar) -> Self {
        Self {
            baseline: character.origin_y,
            font_size: character.font_size,
            left: character.bounds.left,
            right: character.bounds.right,
            members: vec![(index, character)],
        }
    }

    fn push(&mut self, index: usize, character: PdfChar) {
        self.members.push((index, character));
        self.recompute();
    }

    fn recompute(&mut self) {
        self.baseline = median(self.members.iter().map(|(_, item)| item.origin_y).collect());
        self.font_size = median(
            self.members
                .iter()
                .map(|(_, item)| item.font_size)
                .collect(),
        );
        self.left = self
            .members
            .iter()
            .map(|(_, item)| item.bounds.left)
            .fold(f32::INFINITY, f32::min);
        self.right = self
            .members
            .iter()
            .map(|(_, item)| item.bounds.right)
            .fold(f32::NEG_INFINITY, f32::max);
    }
}

fn cluster_lines(chars: &[PdfChar], ranks: Option<&[Option<usize>]>) -> Vec<(usize, PdfLine)> {
    let mut ordered: Vec<(usize, &PdfChar)> = chars.iter().enumerate().collect();
    ordered.sort_by(|a, b| {
        b.1.origin_y
            .partial_cmp(&a.1.origin_y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                a.1.bounds
                    .left
                    .partial_cmp(&b.1.bounds.left)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    let mut groups: Vec<LineGroup> = Vec::new();

    for (index, character) in ordered {
        let mut best: Option<(usize, f32)> = None;
        for (group_index, group) in groups.iter().enumerate() {
            let tolerance = 0.3 * group.font_size.max(character.font_size).max(1.0);
            if (group.baseline - character.origin_y).abs() > tolerance {
                continue;
            }

            let gap = horizontal_gap(character, group.left, group.right);
            let max_gap = 2.5 * group.font_size.max(character.font_size).max(1.0) + 2.0;
            if gap > max_gap {
                continue;
            }

            let distance = (group.baseline - character.origin_y).abs();
            if best.is_none_or(|(_, current)| distance < current) {
                best = Some((group_index, distance));
            }
        }

        match best {
            Some((group_index, _)) => groups[group_index].push(index, character.clone()),
            None => groups.push(LineGroup::new(index, character.clone())),
        }
    }

    groups
        .into_iter()
        .filter_map(|mut group| {
            let mut members = std::mem::take(&mut group.members);
            members.sort_by(|a, b| {
                a.1.bounds
                    .left
                    .partial_cmp(&b.1.bounds.left)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let characters = members
                .iter()
                .map(|(_, item)| item.clone())
                .collect::<Vec<_>>();
            let (text, text_sources) = line_text_and_sources(&characters);
            if text.is_empty() {
                return None;
            }
            let rank = members
                .iter()
                .filter_map(|(index, _)| {
                    ranks.and_then(|ranks| ranks.get(*index)).copied().flatten()
                })
                .min()
                .unwrap_or(usize::MAX);
            let bounds = union_bounds(characters.iter().map(|item| item.bounds));
            let font_size = median(
                characters
                    .iter()
                    .map(|item| item.font_size)
                    .collect::<Vec<_>>(),
            );
            let baseline = median(
                characters
                    .iter()
                    .map(|item| item.origin_y)
                    .collect::<Vec<_>>(),
            );

            Some((
                rank,
                PdfLine {
                    text,
                    bounds,
                    baseline,
                    font_size,
                    column: 0,
                    spans_columns: false,
                    chars: characters,
                    page_index: 0,
                    text_sources,
                },
            ))
        })
        .collect()
}

fn horizontal_gap(character: &PdfChar, left: f32, right: f32) -> f32 {
    if character.bounds.left >= right {
        character.bounds.left - right
    } else if character.bounds.right <= left {
        left - character.bounds.right
    } else {
        0.0
    }
}

/// Builds the line text and, for every emitted character, the index of the
/// source character in `chars`. Inserted spaces map to no source.
pub(crate) fn line_text_and_sources(chars: &[PdfChar]) -> (String, Vec<Option<usize>>) {
    let mut text = String::new();
    let mut sources = Vec::new();
    let mut previous: Option<&PdfChar> = None;

    for (index, character) in chars.iter().enumerate() {
        if let Some(previous) = previous {
            let gap = character.bounds.left - previous.bounds.right;
            let threshold = 0.18 * character.font_size.max(previous.font_size).max(1.0);
            if gap > threshold
                && !previous.text.is_whitespace()
                && !character.text.is_whitespace()
                && !text.ends_with(' ')
            {
                text.push(' ');
                sources.push(None);
            }
        }
        text.push(character.text);
        sources.push(Some(index));
        previous = Some(character);
    }

    let leading = text.chars().count() - text.trim_start().chars().count();
    let trimmed = text.trim().chars().count();
    if leading > 0 || trimmed < text.chars().count() {
        text = text.chars().skip(leading).take(trimmed).collect::<String>();
        sources = sources
            .into_iter()
            .skip(leading)
            .take(trimmed)
            .collect::<Vec<_>>();
    }

    (text, sources)
}

fn union_bounds(bounds: impl Iterator<Item = PdfBox>) -> PdfBox {
    let mut left = f32::INFINITY;
    let mut bottom = f32::INFINITY;
    let mut right = f32::NEG_INFINITY;
    let mut top = f32::NEG_INFINITY;

    for item in bounds {
        left = left.min(item.left);
        bottom = bottom.min(item.bottom);
        right = right.max(item.right);
        top = top.max(item.top);
    }

    PdfBox {
        left,
        bottom,
        right,
        top,
    }
}

fn column_boundaries(lines: &[PdfLine], content_width: f32, median_font: f32) -> Vec<f32> {
    let mut intervals: Vec<(f32, f32)> = lines
        .iter()
        .filter(|line| line.bounds.width() <= 0.75 * content_width)
        .map(|line| (line.bounds.left, line.bounds.right))
        .collect();

    if intervals.len() < 2 {
        return Vec::new();
    }

    intervals.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut merged: Vec<(f32, f32)> = Vec::new();
    for (left, right) in intervals {
        if let Some(last) = merged.last_mut()
            && left <= last.1 + 1.0
        {
            last.1 = last.1.max(right);
            continue;
        }
        merged.push((left, right));
    }

    let minimum_gutter = 1.25 * median_font.max(1.0);
    let minimum_column = 0.2 * content_width;
    let mut boundaries = Vec::new();

    for pair in merged.windows(2) {
        let left_gap = pair[0].1;
        let right_gap = pair[1].0;
        let gutter = right_gap - left_gap;
        let left_width = pair[0].1 - pair[0].0;
        let right_width = pair[1].1 - pair[1].0;
        if gutter >= minimum_gutter && left_width >= minimum_column && right_width >= minimum_column
        {
            boundaries.push((left_gap + right_gap) / 2.0);
        }
    }

    boundaries
}

fn assign_column(
    line: &PdfLine,
    boundaries: &[f32],
    content_left: f32,
    content_width: f32,
) -> (usize, bool) {
    if boundaries.is_empty() {
        return (0, false);
    }

    let mut overlap = vec![0.0_f32; boundaries.len() + 1];
    let mut starts = Vec::with_capacity(boundaries.len() + 1);
    starts.push(content_left);
    starts.extend(boundaries.iter().copied());
    starts.push(content_left + content_width);

    for index in 0..overlap.len() {
        let left = starts[index].max(line.bounds.left);
        let right = starts[index + 1].min(line.bounds.right);
        overlap[index] = (right - left).max(0.0);
    }

    let spanned = overlap
        .iter()
        .filter(|value| **value > 0.1 * line.bounds.width())
        .count();
    let spans = spanned > 1 && line.bounds.width() >= 0.6 * content_width;
    let column = if spans {
        0
    } else {
        overlap
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(index, _)| index)
            .unwrap_or(0)
    };

    (column, spans)
}

fn median(mut values: Vec<f32>) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    values[values.len() / 2]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    use serde_json::Value;

    fn fixture_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pdf_layout")
    }

    fn load_page(name: &str) -> PdfPage {
        let raw = fs::read_to_string(fixture_root().join(format!("{name}.chars.json"))).unwrap();
        let value: Value = serde_json::from_str(&raw).unwrap();

        let chars = value["chars"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| PdfChar {
                text: item["text"].as_str().unwrap().chars().next().unwrap(),
                bounds: PdfBox {
                    left: item["left"].as_f64().unwrap() as f32,
                    bottom: item["bottom"].as_f64().unwrap() as f32,
                    right: item["right"].as_f64().unwrap() as f32,
                    top: item["top"].as_f64().unwrap() as f32,
                },
                origin_x: item["origin_x"].as_f64().unwrap() as f32,
                origin_y: item["origin_y"].as_f64().unwrap() as f32,
                font_size: item["font_size"].as_f64().unwrap() as f32,
                rotation_degrees: item["rotation_degrees"].as_f64().unwrap_or(0.0) as f32,
            })
            .collect();

        PdfPage {
            text: String::new(),
            chars,
            width: value["width"].as_f64().unwrap() as f32,
            height: value["height"].as_f64().unwrap() as f32,
            structure_order: value["structure_order"].as_array().map(|order| {
                order
                    .iter()
                    .map(|index| index.as_u64().unwrap() as usize)
                    .collect()
            }),
        }
    }

    fn expected(name: &str) -> Value {
        let raw = fs::read_to_string(fixture_root().join(format!("{name}.expected.json"))).unwrap();
        serde_json::from_str(&raw).unwrap()
    }

    fn text_page(lines: &[(&str, f32, f32)]) -> PdfPage {
        let font_size = 12.0;
        let mut chars = Vec::new();
        for (text, left, baseline) in lines {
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
                    font_size,
                    rotation_degrees: 0.0,
                });
                x += width;
            }
        }

        PdfPage {
            text: lines
                .iter()
                .map(|(text, _, _)| *text)
                .collect::<Vec<_>>()
                .join("\n"),
            chars,
            width: 612.0,
            height: 792.0,
            structure_order: None,
        }
    }

    #[test]
    fn short_left_aligned_stanzas_are_verse() {
        let page = text_page(&[
            ("Roses are red", 72.0, 700.0),
            ("Violets are blue", 72.0, 684.0),
            ("Sugar is sweet", 72.0, 668.0),
            ("And so are you", 72.0, 620.0),
            ("A second stanza", 72.0, 604.0),
            ("Follows here.", 72.0, 588.0),
        ]);

        let paragraphs = paragraphs(&page);

        assert_eq!(paragraphs.len(), 2);
        assert!(paragraphs.iter().all(|paragraph| paragraph.verse));
    }

    #[test]
    fn two_line_stanzas_split_by_a_stanza_gap_are_verse() {
        let page = text_page(&[
            ("Roses are red", 72.0, 700.0),
            ("Violets are blue", 72.0, 684.0),
            ("Sugar is sweet", 72.0, 640.0),
            ("And so are you", 72.0, 624.0),
        ]);

        let paragraphs = paragraphs(&page);

        assert_eq!(paragraphs.len(), 2);
        assert!(paragraphs.iter().all(|paragraph| paragraph.verse));
    }

    #[test]
    fn prose_with_a_short_last_line_is_not_verse() {
        let page = text_page(&[
            (
                "This prose sentence runs across most of the column so it reads as ordinary wrapped prose",
                72.0,
                700.0,
            ),
            (
                "and it continues on a second long line that fills the measured width of the text area",
                72.0,
                684.0,
            ),
            ("The end.", 72.0, 668.0),
        ]);

        let paragraphs = paragraphs(&page);

        assert_eq!(paragraphs.len(), 1);
        assert!(!paragraphs[0].verse);
    }

    #[test]
    fn short_lines_with_an_inconsistent_margin_are_not_verse() {
        let page = text_page(&[
            ("One short line", 100.0, 700.0),
            ("Two short lines", 72.0, 684.0),
            ("Three short lines", 100.0, 668.0),
        ]);

        let paragraphs = paragraphs(&page);

        assert!(paragraphs.iter().all(|paragraph| !paragraph.verse));
    }

    #[test]
    fn existing_prose_fixtures_are_not_verse() {
        for name in [
            "simple",
            "paragraphs",
            "two-column",
            "two-column-heading",
            "headings",
            "tagged",
        ] {
            let page = load_page(name);

            assert!(
                paragraphs(&page).iter().all(|paragraph| !paragraph.verse),
                "unexpected verse in {name}"
            );
        }
    }

    fn strings(value: &Value, key: &str) -> Vec<String> {
        value[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item.as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn golden_fixtures_pin_lines_columns_and_paragraphs() {
        for name in [
            "simple",
            "paragraphs",
            "two-column",
            "two-column-heading",
            "headings",
            "tagged",
        ] {
            let page = load_page(name);
            let expected = expected(name);

            let reconstructed = lines(&page);
            assert_eq!(
                reconstructed
                    .iter()
                    .map(|line| line.text.clone())
                    .collect::<Vec<_>>(),
                strings(&expected, "lines"),
                "lines in {name}"
            );
            assert_eq!(
                reconstructed
                    .iter()
                    .map(|line| line.column)
                    .collect::<Vec<_>>(),
                expected["columns"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|item| item.as_u64().unwrap() as usize)
                    .collect::<Vec<_>>(),
                "columns in {name}"
            );
            assert_eq!(
                paragraphs(&page)
                    .iter()
                    .map(|paragraph| paragraph.text.clone())
                    .collect::<Vec<_>>(),
                strings(&expected, "paragraphs"),
                "paragraphs in {name}"
            );
        }
    }

    #[test]
    fn reconstruction_is_deterministic() {
        for name in [
            "simple",
            "paragraphs",
            "two-column",
            "two-column-heading",
            "headings",
            "tagged",
        ] {
            let page = load_page(name);

            assert_eq!(lines(&page), lines(&page), "lines in {name}");
            assert_eq!(paragraphs(&page), paragraphs(&page), "paragraphs in {name}");
        }
    }

    #[test]
    fn invalid_structure_order_falls_back_to_geometric_order() {
        let mut page = load_page("tagged");
        page.structure_order = Some(vec![999]);

        let reconstructed = lines(&page);
        assert_eq!(
            reconstructed
                .iter()
                .map(|line| line.text.clone())
                .collect::<Vec<_>>(),
            ["First paragraph.", "Second paragraph."]
        );
    }

    #[test]
    fn empty_page_has_no_lines_or_paragraphs() {
        let page = PdfPage {
            text: String::new(),
            chars: Vec::new(),
            width: 612.0,
            height: 792.0,
            structure_order: None,
        };

        assert!(lines(&page).is_empty());
        assert!(paragraphs(&page).is_empty());
    }
}
