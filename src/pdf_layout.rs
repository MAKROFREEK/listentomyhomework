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
}

/// A reconstructed visual paragraph. Lines stay attached for verse and
/// highlight mapping later.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfParagraph {
    pub text: String,
    pub lines: Vec<PdfLine>,
    pub column: usize,
}

/// Reconstructs lines in geometric reading order: spanning lines first when
/// they sit above the columns, then each column top-to-bottom, left-to-right.
pub fn lines(page: &PdfPage) -> Vec<PdfLine> {
    let mut lines = cluster_lines(&page.chars);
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
    let lines = lines(page);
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

    paragraphs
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
    if baseline_gap > 1.9 * reference {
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
    let text = lines
        .iter()
        .map(|line| line.text.as_str())
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" ");

    PdfParagraph {
        text,
        lines,
        column,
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

fn cluster_lines(chars: &[PdfChar]) -> Vec<PdfLine> {
    let mut ordered: Vec<&PdfChar> = chars.iter().collect();
    ordered.sort_by(|a, b| {
        b.origin_y
            .partial_cmp(&a.origin_y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                a.bounds
                    .left
                    .partial_cmp(&b.bounds.left)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    let mut groups: Vec<Vec<PdfChar>> = Vec::new();

    for character in ordered {
        let mut best: Option<(usize, f32)> = None;
        for (index, group) in groups.iter().enumerate() {
            let baseline = median(group.iter().map(|item| item.origin_y).collect::<Vec<_>>());
            let font = median(group.iter().map(|item| item.font_size).collect::<Vec<_>>());
            let tolerance = 0.3 * font.max(character.font_size).max(1.0);
            if (baseline - character.origin_y).abs() > tolerance {
                continue;
            }

            let left = group
                .iter()
                .map(|item| item.bounds.left)
                .fold(f32::INFINITY, f32::min);
            let right = group
                .iter()
                .map(|item| item.bounds.right)
                .fold(f32::NEG_INFINITY, f32::max);
            let gap = horizontal_gap(character, left, right);
            let max_gap = 2.5 * font.max(character.font_size).max(1.0) + 2.0;
            if gap > max_gap {
                continue;
            }

            let distance = (baseline - character.origin_y).abs();
            if best.is_none_or(|(_, current)| distance < current) {
                best = Some((index, distance));
            }
        }

        match best {
            Some((index, _)) => groups[index].push(character.clone()),
            None => groups.push(vec![character.clone()]),
        }
    }

    groups
        .into_iter()
        .filter_map(|mut group| {
            group.sort_by(|a, b| {
                a.bounds
                    .left
                    .partial_cmp(&b.bounds.left)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let text = line_text(&group);
            if text.is_empty() {
                return None;
            }
            let bounds = union_bounds(group.iter().map(|item| item.bounds));
            let font_size = median(group.iter().map(|item| item.font_size).collect::<Vec<_>>());
            let baseline = median(group.iter().map(|item| item.origin_y).collect::<Vec<_>>());

            Some(PdfLine {
                text,
                bounds,
                baseline,
                font_size,
                column: 0,
                spans_columns: false,
                chars: group,
            })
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

fn line_text(chars: &[PdfChar]) -> String {
    let mut text = String::new();
    let mut previous: Option<&PdfChar> = None;

    for character in chars {
        if let Some(previous) = previous {
            let gap = character.bounds.left - previous.bounds.right;
            let threshold = 0.18 * character.font_size.max(previous.font_size).max(1.0);
            if gap > threshold
                && !previous.text.is_whitespace()
                && !character.text.is_whitespace()
                && !text.ends_with(' ')
            {
                text.push(' ');
            }
        }
        text.push(character.text);
        previous = Some(character);
    }

    text.trim().to_owned()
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
            })
            .collect();

        PdfPage {
            text: String::new(),
            chars,
            width: value["width"].as_f64().unwrap() as f32,
            height: value["height"].as_f64().unwrap() as f32,
        }
    }

    fn expected(name: &str) -> Value {
        let raw = fs::read_to_string(fixture_root().join(format!("{name}.expected.json"))).unwrap();
        serde_json::from_str(&raw).unwrap()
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
        ] {
            let page = load_page(name);

            assert_eq!(lines(&page), lines(&page), "lines in {name}");
            assert_eq!(paragraphs(&page), paragraphs(&page), "paragraphs in {name}");
        }
    }

    #[test]
    fn empty_page_has_no_lines_or_paragraphs() {
        let page = PdfPage {
            text: String::new(),
            chars: Vec::new(),
            width: 612.0,
            height: 792.0,
        };

        assert!(lines(&page).is_empty());
        assert!(paragraphs(&page).is_empty());
    }
}
