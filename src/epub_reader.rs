//! EPUB reader document: block output plus flattened speech paragraphs.

use std::fmt;
use std::path::Path;

use crate::chapters::{self, Chapter};
use crate::document::Document;
use crate::epub::{EpubDocument, EpubError};
use crate::epub_blocks::{BlockKind, parse_chapter};

/// One display block with its chapter and speech-paragraph mapping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpubBlock {
    pub chapter: usize,
    /// Index into [`EpubReaderDocument::paragraphs`], or `None` for images and
    /// rules.
    pub paragraph: Option<usize>,
    pub kind: BlockKind,
}

/// A parsed EPUB ready for the reading view and playback seams.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpubReaderDocument {
    epub: EpubDocument,
    blocks: Vec<EpubBlock>,
    paragraphs: Vec<String>,
    chapter_paragraph_starts: Vec<usize>,
    chapters: Vec<Chapter>,
}

#[derive(Debug)]
pub enum EpubReaderError {
    Epub(EpubError),
    Block {
        chapter: usize,
        href: String,
        source: roxmltree::Error,
    },
}

impl fmt::Display for EpubReaderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Epub(error) => error.fmt(formatter),
            Self::Block {
                chapter,
                href,
                source,
                ..
            } => write!(
                formatter,
                "Cannot render EPUB chapter {chapter} ({href}): {source}"
            ),
        }
    }
}

impl std::error::Error for EpubReaderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Epub(error) => Some(error),
            Self::Block { source, .. } => Some(source),
        }
    }
}

impl From<EpubError> for EpubReaderError {
    fn from(source: EpubError) -> Self {
        Self::Epub(source)
    }
}

impl EpubReaderDocument {
    pub fn open(path: &Path) -> Result<Self, EpubReaderError> {
        Self::from_document(EpubDocument::open(path)?)
    }

    pub fn from_document(epub: EpubDocument) -> Result<Self, EpubReaderError> {
        let mut blocks = Vec::new();
        let mut paragraphs = Vec::new();
        let mut chapter_paragraph_starts = Vec::with_capacity(epub.chapters.len());

        for chapter in &epub.chapters {
            chapter_paragraph_starts.push(paragraphs.len());
            let kinds =
                parse_chapter(&chapter.content).map_err(|source| EpubReaderError::Block {
                    chapter: chapter.index,
                    href: chapter.href.clone(),
                    source,
                })?;
            for kind in kinds {
                let paragraph = kind.speech_text().map(|text| {
                    let index = paragraphs.len();
                    paragraphs.push(text);
                    index
                });
                blocks.push(EpubBlock {
                    chapter: chapter.index,
                    paragraph,
                    kind,
                });
            }
        }

        Ok(Self {
            chapters: chapters::epub_chapters(&epub, &chapter_paragraph_starts, paragraphs.len()),
            epub,
            blocks,
            paragraphs,
            chapter_paragraph_starts,
        })
    }

    pub fn epub(&self) -> &EpubDocument {
        &self.epub
    }

    pub fn blocks(&self) -> &[EpubBlock] {
        &self.blocks
    }

    /// First speech paragraph of a spine chapter, used by chapter navigation.
    pub fn chapter_paragraph_start(&self, chapter: usize) -> Option<usize> {
        self.chapter_paragraph_starts.get(chapter).copied()
    }

    /// Block that paints the given speech paragraph.
    pub fn block_for_paragraph(&self, paragraph: usize) -> Option<&EpubBlock> {
        self.blocks
            .iter()
            .find(|block| block.paragraph == Some(paragraph))
    }
}

impl Document for EpubReaderDocument {
    fn paragraphs(&self) -> &[String] {
        &self.paragraphs
    }

    fn chapters(&self) -> &[Chapter] {
        &self.chapters
    }

    fn epub_view(&self) -> Option<&EpubReaderDocument> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chapters::ChapterTarget;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/epub")
            .join(name)
    }

    #[test]
    fn a_single_chapter_book_flattens_headings_and_paragraphs() {
        let document = EpubReaderDocument::open(&fixture("single.epub")).unwrap();

        assert_eq!(
            document.paragraphs(),
            ["Chapter One", "Hello from a single chapter."]
        );
        assert_eq!(document.blocks().len(), 2);
        assert_eq!(document.blocks()[0].paragraph, Some(0));
        assert_eq!(document.blocks()[1].paragraph, Some(1));
        assert_eq!(document.chapter_paragraph_start(0), Some(0));
        assert_eq!(document.block_for_paragraph(1), Some(&document.blocks()[1]));
    }

    #[test]
    fn a_multi_chapter_book_keeps_spine_order_and_chapter_starts() {
        let document = EpubReaderDocument::open(&fixture("multi.epub")).unwrap();

        assert_eq!(
            document.paragraphs(),
            [
                "Chapter One",
                "First chapter text.",
                "Chapter Two",
                "Second chapter text.",
                "Chapter Three",
                "Third chapter text.",
            ]
        );
        assert_eq!(document.chapter_paragraph_start(0), Some(0));
        assert_eq!(document.chapter_paragraph_start(1), Some(2));
        assert_eq!(document.chapter_paragraph_start(2), Some(4));
        assert_eq!(document.chapter_paragraph_start(3), None);
    }

    #[test]
    fn headings_lists_quotes_code_and_emphasis_survive_extraction() {
        let document = EpubReaderDocument::open(&fixture("rich.epub")).unwrap();
        let blocks = document.blocks();

        assert!(
            blocks
                .iter()
                .any(|block| matches!(&block.kind, BlockKind::Heading { level: 1, .. }))
        );
        assert!(
            blocks
                .iter()
                .any(|block| matches!(&block.kind, BlockKind::Heading { level: 2, .. }))
        );
        assert!(blocks.iter().any(|block| {
            let BlockKind::Paragraph(spans) = &block.kind else {
                return false;
            };
            spans
                .iter()
                .any(|span| span.style.bold && span.text == "strong text")
                && spans
                    .iter()
                    .any(|span| span.style.italic && span.text == "italic text")
                && spans
                    .iter()
                    .any(|span| span.style.code && span.text == "inline_code()")
                && spans
                    .iter()
                    .any(|span| span.style.link && span.text == "link")
        }));
        assert!(blocks.iter().any(|block| matches!(
            &block.kind,
            BlockKind::ListItem {
                ordered: true,
                depth: 0,
                number: 1,
                ..
            }
        )));
        assert!(blocks.iter().any(|block| matches!(
            &block.kind,
            BlockKind::ListItem {
                ordered: false,
                depth: 1,
                ..
            }
        )));
        assert!(blocks.iter().any(|block| matches!(
            &block.kind,
            BlockKind::Quote(spans) if spans.iter().any(|span| span.text.contains("quoted paragraph"))
        )));
        assert!(blocks.iter().any(|block| matches!(
            &block.kind,
            BlockKind::Code(text) if text.contains("kept verbatim")
        )));
    }

    #[test]
    fn every_speech_paragraph_maps_to_one_aligned_display_block() {
        let document = EpubReaderDocument::open(&fixture("rich.epub")).unwrap();

        for (paragraph, text) in document.paragraphs().iter().enumerate() {
            let blocks = document
                .blocks()
                .iter()
                .filter(|block| block.paragraph == Some(paragraph))
                .collect::<Vec<_>>();
            assert_eq!(blocks.len(), 1, "paragraph {paragraph} maps to one block");

            let display = blocks[0].kind.display_text().unwrap();
            assert_eq!(display.chars().count(), text.chars().count());
            for (display_char, speech_char) in display.chars().zip(text.chars()) {
                assert!(
                    display_char == speech_char || (display_char == '\n' && speech_char == ' '),
                    "paragraph {paragraph} text diverged at {display_char:?} vs {speech_char:?}"
                );
            }
        }
    }

    #[test]
    fn display_and_speech_word_ranges_share_offsets_for_clicks_and_highlights() {
        let document = EpubReaderDocument::open(&fixture("rich.epub")).unwrap();

        for (paragraph, text) in document.paragraphs().iter().enumerate() {
            let block = document.block_for_paragraph(paragraph).unwrap();
            let display = block.kind.display_text().unwrap();
            let speech_words = crate::reading::word_ranges(text);
            let display_words = crate::reading::word_ranges(&display);

            assert_eq!(speech_words, display_words, "paragraph {paragraph}");
        }
    }

    #[test]
    fn chapters_flatten_the_nested_toc_to_speech_paragraphs() {
        let document = EpubReaderDocument::open(&fixture("multi.epub")).unwrap();

        assert_eq!(
            document.chapters(),
            [
                Chapter {
                    title: "Chapter One".to_owned(),
                    depth: 0,
                    target: ChapterTarget::Paragraph(0),
                },
                Chapter {
                    title: "Chapter Two".to_owned(),
                    depth: 0,
                    target: ChapterTarget::Paragraph(2),
                },
                Chapter {
                    title: "Chapter Three".to_owned(),
                    depth: 1,
                    target: ChapterTarget::Paragraph(4),
                },
            ]
        );
    }

    #[test]
    fn an_epub_without_a_toc_falls_back_to_spine_chapters() {
        let mut epub = EpubDocument::open(&fixture("multi.epub")).unwrap();
        epub.toc.clear();
        for chapter in &mut epub.chapters {
            chapter.title = None;
        }
        let document = EpubReaderDocument::from_document(epub).unwrap();

        assert_eq!(document.chapters().len(), 3);
        assert_eq!(document.chapters()[0].title, "chapter1");
        assert_eq!(document.chapters()[2].target, ChapterTarget::Paragraph(4));
    }

    #[test]
    fn image_blocks_and_rules_do_not_create_speech_paragraphs() {
        let document = EpubReaderDocument::open(&fixture("rich.epub")).unwrap();
        let images = document
            .blocks()
            .iter()
            .filter(|block| matches!(&block.kind, BlockKind::Image { .. }))
            .collect::<Vec<_>>();

        assert_eq!(images.len(), 2);
        assert!(images.iter().all(|image| image.paragraph.is_none()));
        assert!(
            document
                .blocks()
                .iter()
                .any(|block| block.kind == BlockKind::Rule && block.paragraph.is_none())
        );
        assert!(document.paragraphs().iter().all(|text| !text.is_empty()));
    }

    #[test]
    fn a_rich_fixture_pins_the_block_output() {
        let document = EpubReaderDocument::open(&fixture("rich.epub")).unwrap();
        let actual = snapshot(&document);

        let expected = include_str!("../tests/fixtures/epub/rich.snap");
        assert_eq!(actual, expected);
    }

    #[test]
    fn malformed_chapter_xhtml_is_a_typed_block_error() {
        let epub = EpubDocument::open(&fixture("multi.epub")).unwrap();
        let mut broken = epub.clone();
        broken.chapters[1].content = "<html><body><p>unclosed</body></html>".to_owned();

        let error = EpubReaderDocument::from_document(broken).unwrap_err();

        match error {
            EpubReaderError::Block { chapter, href, .. } => {
                assert_eq!(chapter, 1);
                assert_eq!(href, "OEBPS/chapter2.xhtml");
            }
            EpubReaderError::Epub(error) => panic!("unexpected epub error: {error}"),
        }
    }

    fn snapshot(document: &EpubReaderDocument) -> String {
        let mut output = String::new();
        for block in document.blocks() {
            let paragraph = block
                .paragraph
                .map_or_else(|| "-".to_owned(), |index| index.to_string());
            output.push_str(&format!("chapter={} paragraph={paragraph} ", block.chapter));
            match &block.kind {
                BlockKind::Heading { level, spans } => {
                    output.push_str(&format!("H{level}: {}\n", snapshot_spans(spans)));
                }
                BlockKind::Paragraph(spans) => {
                    output.push_str(&format!("P: {}\n", snapshot_spans(spans)));
                }
                BlockKind::ListItem {
                    ordered,
                    number,
                    depth,
                    spans,
                } => {
                    output.push_str(&format!(
                        "LI depth={depth} ordered={ordered} number={number}: {}\n",
                        snapshot_spans(spans)
                    ));
                }
                BlockKind::Quote(spans) => {
                    output.push_str(&format!("QUOTE: {}\n", snapshot_spans(spans)));
                }
                BlockKind::Code(text) => {
                    output.push_str("CODE:\n");
                    output.push_str(text);
                    output.push('\n');
                }
                BlockKind::Image { alt, src } => {
                    output.push_str(&format!("IMAGE: {alt} ({src})\n"));
                }
                BlockKind::Rule => output.push_str("RULE\n"),
            }
        }

        output.push_str("\nspeech paragraphs:\n");
        for (index, paragraph) in document.paragraphs().iter().enumerate() {
            output.push_str(&format!("[{index}] {paragraph}\n"));
        }
        output
    }

    fn snapshot_spans(spans: &[crate::epub_blocks::InlineSpan]) -> String {
        spans
            .iter()
            .map(|span| {
                let mut flags = String::new();
                if span.style.bold {
                    flags.push('B');
                }
                if span.style.italic {
                    flags.push('I');
                }
                if span.style.code {
                    flags.push('C');
                }
                if span.style.link {
                    flags.push('L');
                }
                if flags.is_empty() {
                    span.text.replace('\n', "\\n")
                } else {
                    format!("{}{{{flags}}}", span.text.replace('\n', "\\n"))
                }
            })
            .collect()
    }
}
