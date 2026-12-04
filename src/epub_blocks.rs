//! Semantic EPUB block extraction.
//!
//! Publisher CSS is ignored in v1. Each spine chapter's XHTML is flattened into
//! headings, paragraphs, list items, quotes, code, image placeholders, and
//! rules. The same blocks produce the reading view and the spoken paragraphs.

use roxmltree::{Document, Node};

/// Inline formatting carried by one text run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InlineStyle {
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub link: bool,
}

/// One styled text run inside a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineSpan {
    pub text: String,
    pub style: InlineStyle,
}

/// A display block from one EPUB chapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockKind {
    Heading {
        level: u8,
        spans: Vec<InlineSpan>,
    },
    Paragraph(Vec<InlineSpan>),
    ListItem {
        ordered: bool,
        number: usize,
        depth: usize,
        spans: Vec<InlineSpan>,
    },
    Quote(Vec<InlineSpan>),
    Code(String),
    Image {
        alt: String,
        src: String,
    },
    Rule,
}

impl BlockKind {
    /// Text spoken for this block, or `None` for non-speech blocks.
    pub fn speech_text(&self) -> Option<String> {
        let text = match self {
            Self::Heading { spans, .. }
            | Self::Paragraph(spans)
            | Self::Quote(spans)
            | Self::ListItem { spans, .. } => plain_text(spans),
            Self::Code(text) => text.clone(),
            Self::Image { .. } | Self::Rule => return None,
        };
        (!text.is_empty()).then_some(text)
    }

    /// Text painted for this block, before list markers or quote chrome.
    pub fn display_text(&self) -> Option<String> {
        match self {
            Self::Heading { spans, .. }
            | Self::Paragraph(spans)
            | Self::Quote(spans)
            | Self::ListItem { spans, .. } => Some(span_text(spans)),
            Self::Code(text) => Some(text.clone()),
            Self::Image { .. } | Self::Rule => None,
        }
    }

    pub fn spans(&self) -> Option<&[InlineSpan]> {
        match self {
            Self::Heading { spans, .. }
            | Self::Paragraph(spans)
            | Self::Quote(spans)
            | Self::ListItem { spans, .. } => Some(spans),
            Self::Code(_) | Self::Image { .. } | Self::Rule => None,
        }
    }
}

/// Parses one chapter's XHTML into display blocks.
pub fn parse_chapter(xhtml: &str) -> Result<Vec<BlockKind>, roxmltree::Error> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let document = Document::parse_with_options(xhtml, options)?;
    let body = document
        .descendants()
        .find(|node| node.is_element() && node.tag_name().name() == "body")
        .or_else(|| document.root_element().into());
    let mut blocks = Vec::new();
    if let Some(body) = body {
        walk_blocks(body, &mut blocks);
    }
    Ok(blocks)
}

fn walk_blocks(node: Node<'_, '_>, blocks: &mut Vec<BlockKind>) {
    for child in node.children() {
        if child.is_text() {
            if let Some(text) = child.text() {
                let spans = span_from_text(text, InlineStyle::default());
                if !spans.is_empty() {
                    blocks.push(BlockKind::Paragraph(spans));
                }
            }
            continue;
        }
        if !child.is_element() {
            continue;
        }

        let name = child.tag_name().name();
        match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let level = name[1..].parse::<u8>().unwrap_or(1);
                let spans = collect_inline_spans(child, InlineStyle::default());
                if !spans.is_empty() {
                    blocks.push(BlockKind::Heading { level, spans });
                }
            }
            "p" => {
                let spans = collect_inline_spans(child, InlineStyle::default());
                if !spans.is_empty() {
                    blocks.push(BlockKind::Paragraph(spans));
                }
            }
            "ul" => parse_list(child, false, 0, blocks),
            "ol" => parse_list(child, true, 0, blocks),
            "li" => {
                let spans = collect_inline_spans(child, InlineStyle::default());
                if !spans.is_empty() {
                    blocks.push(BlockKind::ListItem {
                        ordered: false,
                        number: 1,
                        depth: 0,
                        spans,
                    });
                }
            }
            "pre" => {
                let text = child
                    .descendants()
                    .filter(Node::is_text)
                    .filter_map(|text| text.text())
                    .collect::<String>();
                let text = text.trim_matches('\n').trim_end().to_owned();
                if !text.is_empty() {
                    blocks.push(BlockKind::Code(text));
                }
            }
            "blockquote" => {
                let mut inner = Vec::new();
                walk_blocks(child, &mut inner);
                for block in inner {
                    match block {
                        BlockKind::Paragraph(spans) => blocks.push(BlockKind::Quote(spans)),
                        other => blocks.push(other),
                    }
                }
            }
            "figure" => {
                if let Some(image) = child
                    .descendants()
                    .find(|node| node.is_element() && node.tag_name().name() == "img")
                {
                    blocks.push(image_block(image));
                }
                if let Some(caption) = child
                    .descendants()
                    .find(|node| node.is_element() && node.tag_name().name() == "figcaption")
                {
                    let spans = collect_inline_spans(caption, InlineStyle::default());
                    if !spans.is_empty() {
                        blocks.push(BlockKind::Paragraph(spans));
                    }
                }
            }
            "img" => blocks.push(image_block(child)),
            "table" => parse_table(child, blocks),
            "hr" => blocks.push(BlockKind::Rule),
            "script" | "style" | "head" | "title" | "meta" | "link" => {}
            _ => {
                if is_block_tag(name) {
                    if has_block_child(child) {
                        walk_blocks(child, blocks);
                    } else {
                        let spans = collect_inline_spans(child, InlineStyle::default());
                        if !spans.is_empty() {
                            blocks.push(BlockKind::Paragraph(spans));
                        }
                    }
                } else {
                    let spans = collect_inline_spans(child, InlineStyle::default());
                    if !spans.is_empty() {
                        blocks.push(BlockKind::Paragraph(spans));
                    }
                }
            }
        }
    }
}

fn parse_list(node: Node<'_, '_>, ordered: bool, depth: usize, blocks: &mut Vec<BlockKind>) {
    for (number, item) in (1..).zip(
        node.children()
            .filter(|child| child.is_element() && child.tag_name().name() == "li"),
    ) {
        let spans = collect_inline_spans(item, InlineStyle::default());
        if !spans.is_empty() {
            blocks.push(BlockKind::ListItem {
                ordered,
                number,
                depth,
                spans,
            });
        }
        for nested in item
            .children()
            .filter(|child| child.is_element() && child.tag_name().name() == "ul")
        {
            parse_list(nested, false, depth + 1, blocks);
        }
        for nested in item
            .children()
            .filter(|child| child.is_element() && child.tag_name().name() == "ol")
        {
            parse_list(nested, true, depth + 1, blocks);
        }
    }
}

fn parse_table(node: Node<'_, '_>, blocks: &mut Vec<BlockKind>) {
    for row in node
        .descendants()
        .filter(|child| child.is_element() && child.tag_name().name() == "tr")
    {
        let mut spans = Vec::new();
        for (index, cell) in row
            .children()
            .filter(|child| child.is_element() && matches!(child.tag_name().name(), "th" | "td"))
            .enumerate()
        {
            if index > 0 {
                push_span(&mut spans, " | ", InlineStyle::default());
            }
            for span in collect_inline_spans(cell, InlineStyle::default()) {
                push_span(&mut spans, &span.text, span.style);
            }
        }
        trim_spans(&mut spans);
        if !spans.is_empty() {
            blocks.push(BlockKind::Paragraph(spans));
        }
    }
}

fn image_block(node: Node<'_, '_>) -> BlockKind {
    let alt = node.attribute("alt").unwrap_or_default().trim();
    let src = node.attribute("src").unwrap_or_default().trim();
    BlockKind::Image {
        alt: if alt.is_empty() {
            "Image".to_owned()
        } else {
            alt.to_owned()
        },
        src: src.to_owned(),
    }
}

fn collect_inline_spans(node: Node<'_, '_>, style: InlineStyle) -> Vec<InlineSpan> {
    let mut spans = Vec::new();
    collect_inline(node, style, &mut spans);
    trim_spans(&mut spans);
    spans
}

fn collect_inline(node: Node<'_, '_>, style: InlineStyle, spans: &mut Vec<InlineSpan>) {
    for child in node.children() {
        if child.is_text() {
            if let Some(text) = child.text() {
                push_span(spans, text, style);
            }
            continue;
        }
        if !child.is_element() {
            continue;
        }

        let name = child.tag_name().name();
        if matches!(
            name,
            "script" | "style" | "ul" | "ol" | "pre" | "blockquote" | "table" | "figure"
        ) {
            continue;
        }

        let mut next = style;
        match name {
            "em" | "i" | "cite" | "dfn" => next.italic = true,
            "strong" | "b" => next.bold = true,
            "code" | "kbd" | "samp" | "tt" => next.code = true,
            "a" => next.link = true,
            "br" => {
                spans.push(InlineSpan {
                    text: "\n".to_owned(),
                    style: InlineStyle::default(),
                });
                continue;
            }
            "img" => {
                let alt = child.attribute("alt").unwrap_or("image").trim();
                push_span(spans, &format!("[{alt}]"), next);
                continue;
            }
            _ => {}
        }
        collect_inline(child, next, spans);
    }
}

fn push_span(spans: &mut Vec<InlineSpan>, raw: &str, style: InlineStyle) {
    let text = normalize_text(raw);
    if text.is_empty() {
        return;
    }
    if let Some(last) = spans.last_mut()
        && last.style == style
    {
        last.text.push_str(&text);
    } else {
        spans.push(InlineSpan { text, style });
    }
}

fn normalize_text(raw: &str) -> String {
    let leading = raw.chars().next().is_some_and(char::is_whitespace);
    let trailing = raw.chars().last().is_some_and(char::is_whitespace);
    let core = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if core.is_empty() {
        return if leading || trailing {
            " ".to_owned()
        } else {
            String::new()
        };
    }

    let mut text = String::new();
    if leading {
        text.push(' ');
    }
    text.push_str(&core);
    if trailing {
        text.push(' ');
    }
    text
}

fn trim_spans(spans: &mut Vec<InlineSpan>) {
    if let Some(first) = spans.first_mut() {
        first.text = first.text.trim_start().to_owned();
    }
    if let Some(last) = spans.last_mut() {
        last.text = last.text.trim_end().to_owned();
    }
    spans.retain(|span| !span.text.is_empty());

    let mut merged: Vec<InlineSpan> = Vec::with_capacity(spans.len());
    for span in spans.drain(..) {
        if let Some(last) = merged.last_mut()
            && last.style == span.style
        {
            last.text.push_str(&span.text);
            continue;
        }
        merged.push(span);
    }
    *spans = merged;
}

fn span_from_text(raw: &str, style: InlineStyle) -> Vec<InlineSpan> {
    let mut spans = Vec::new();
    push_span(&mut spans, raw, style);
    trim_spans(&mut spans);
    spans
}

/// Concatenates spans for display.
fn span_text(spans: &[InlineSpan]) -> String {
    spans
        .iter()
        .map(|span| span.text.as_str())
        .collect::<String>()
}

/// Concatenates spans for speech. A visual line break becomes a space.
pub fn plain_text(spans: &[InlineSpan]) -> String {
    span_text(spans).replace('\n', " ").trim().to_owned()
}

fn has_block_child(node: Node<'_, '_>) -> bool {
    node.children()
        .any(|child| child.is_element() && is_block_tag(child.tag_name().name()))
}

fn is_block_tag(name: &str) -> bool {
    matches!(
        name,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "details"
            | "div"
            | "dl"
            | "dt"
            | "dd"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hr"
            | "li"
            | "main"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "table"
            | "ul"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inline_only_container_becomes_one_paragraph() {
        let blocks = parse_chapter(
            r#"<html><body><div>Hello <b>bold</b> and <i>italic</i>.</div></body></html>"#,
        )
        .unwrap();

        assert_eq!(
            blocks,
            [BlockKind::Paragraph(vec![
                InlineSpan {
                    text: "Hello ".to_owned(),
                    style: InlineStyle::default(),
                },
                InlineSpan {
                    text: "bold".to_owned(),
                    style: InlineStyle {
                        bold: true,
                        ..Default::default()
                    },
                },
                InlineSpan {
                    text: " and ".to_owned(),
                    style: InlineStyle::default(),
                },
                InlineSpan {
                    text: "italic".to_owned(),
                    style: InlineStyle {
                        italic: true,
                        ..Default::default()
                    },
                },
                InlineSpan {
                    text: ".".to_owned(),
                    style: InlineStyle::default(),
                },
            ])]
        );
    }

    #[test]
    fn a_dtd_is_allowed() {
        let blocks = parse_chapter(
            r#"<?xml version="1.0"?>
<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.1//EN" "http://www.w3.org/TR/xhtml11/DTD/xhtml11.dtd">
<html><body><p>Doctype works.</p></body></html>"#,
        )
        .unwrap();

        assert_eq!(
            blocks,
            [BlockKind::Paragraph(vec![InlineSpan {
                text: "Doctype works.".to_owned(),
                style: InlineStyle::default(),
            }])]
        );
    }

    #[test]
    fn a_hard_line_break_stays_visual_and_becomes_a_space_in_speech() {
        let blocks = parse_chapter("<html><body><p>One.<br/>Two.</p></body></html>").unwrap();

        assert_eq!(blocks[0].display_text().as_deref(), Some("One.\nTwo."));
        assert_eq!(blocks[0].speech_text().as_deref(), Some("One. Two."));
    }

    #[test]
    fn table_sections_are_unwrapped_into_row_paragraphs() {
        let blocks = parse_chapter(
            r#"<html><body><table><tbody><tr><td>A</td><td>B</td></tr></tbody></table></body></html>"#,
        )
        .unwrap();

        assert_eq!(
            blocks,
            [BlockKind::Paragraph(vec![InlineSpan {
                text: "A | B".to_owned(),
                style: InlineStyle::default(),
            }])]
        );
    }

    #[test]
    fn image_placeholders_carry_alt_text_and_source() {
        let blocks = parse_chapter(
            r#"<html><body><img src="plate.png" alt="A plate"/><img src="empty.png"/></body></html>"#,
        )
        .unwrap();

        assert_eq!(
            blocks,
            [
                BlockKind::Image {
                    alt: "A plate".to_owned(),
                    src: "plate.png".to_owned(),
                },
                BlockKind::Image {
                    alt: "Image".to_owned(),
                    src: "empty.png".to_owned(),
                },
            ]
        );
        assert_eq!(blocks[0].speech_text(), None);
    }
}
