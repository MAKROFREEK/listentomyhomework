use std::fmt;
use std::path::Path;

use crate::app_data::AppData;
use crate::document::Document;
use crate::pdf::{PdfEngine, PdfError, PdfPage, PdfPageImage, PdfiumEngine};
use crate::pdf_layout::{PdfCharSource, PdfLine, PdfParagraph};
use crate::pdf_text::{self, PdfTextError};
use crate::reading::word_ranges;

/// Fixed render scale for scanned page images, in pixels per PDF point.
const SCANNED_PAGE_SCALE: f32 = 2.0;
/// Upper bound so a pathological page does not allocate an enormous texture.
const MAX_SCANNED_PAGE_WIDTH: u32 = 4096;

/// How a reader page can be displayed. Text pages use the reconstructed
/// paragraphs; scanned pages fall back to a rendered page image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReaderPageState {
    Text,
    Scanned { image: Option<PdfPageImage> },
}

/// One page of a PDF reader document. Paragraphs are grouped by the page that
/// holds their source lines; a paragraph stitched across a page break appears
/// in both pages.
#[derive(Debug, Clone, PartialEq)]
pub struct ReaderPage {
    pub index: usize,
    pub width: f32,
    pub height: f32,
    pub state: ReaderPageState,
    pub paragraphs: Vec<PageParagraph>,
}

impl ReaderPage {
    pub fn is_text(&self) -> bool {
        matches!(self.state, ReaderPageState::Text)
    }

    pub fn is_scanned(&self) -> bool {
        matches!(self.state, ReaderPageState::Scanned { .. })
    }

    pub fn image(&self) -> Option<&PdfPageImage> {
        match &self.state {
            ReaderPageState::Scanned { image } => image.as_ref(),
            ReaderPageState::Text => None,
        }
    }
}

/// The lines of one visual paragraph that live on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct PageParagraph {
    /// Index into the document's paragraph list.
    pub paragraph: usize,
    pub lines: Vec<PdfLine>,
}

/// A PDF document prepared for the reading view. Speech text comes from the
/// reconstructed paragraphs; pages keep line geometry and source character
/// boxes for painting and click-to-seek.
pub struct PdfReaderDocument {
    texts: Vec<String>,
    paragraphs: Vec<PdfParagraph>,
    pages: Vec<ReaderPage>,
}

#[derive(Debug)]
pub enum PdfReaderError {
    Pdf(PdfError),
    Text(PdfTextError),
}

impl fmt::Display for PdfReaderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pdf(error) => write!(formatter, "{error}"),
            Self::Text(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for PdfReaderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Pdf(error) => Some(error),
            Self::Text(error) => Some(error),
        }
    }
}

impl From<PdfError> for PdfReaderError {
    fn from(source: PdfError) -> Self {
        Self::Pdf(source)
    }
}

impl From<PdfTextError> for PdfReaderError {
    fn from(source: PdfTextError) -> Self {
        Self::Text(source)
    }
}

impl PdfReaderDocument {
    pub fn open(path: &Path, app_data: &AppData) -> Result<Self, PdfReaderError> {
        let engine = PdfiumEngine::open(path, app_data)?;
        Self::from_engine(&engine)
    }

    pub fn from_engine(engine: &dyn PdfEngine) -> Result<Self, PdfReaderError> {
        let page_count = engine.page_count();
        let mut pages = Vec::with_capacity(page_count);
        for index in 0..page_count {
            let page = engine.page(index)?;
            pages.push(page);
        }
        let mut document = Self::from_pages(&pages)?;

        for reader_page in &mut document.pages {
            let Some(source) = pages.get(reader_page.index) else {
                continue;
            };
            if !reader_page.is_scanned() || reader_page.image().is_some() {
                continue;
            }
            let target_width = scanned_page_width(source.width);
            if let Ok(image) = engine.render_page(reader_page.index, target_width) {
                reader_page.state = ReaderPageState::Scanned { image: Some(image) };
            }
        }

        Ok(document)
    }

    pub fn from_pages(pages: &[PdfPage]) -> Result<Self, PdfReaderError> {
        let paragraphs = pdf_text::document(pages)?;
        let texts = paragraphs
            .iter()
            .map(|paragraph| paragraph.text.clone())
            .collect();

        let mut reader_pages = pages
            .iter()
            .enumerate()
            .map(|(index, page)| {
                let state = if pdf_text::has_text(page) {
                    ReaderPageState::Text
                } else {
                    ReaderPageState::Scanned { image: None }
                };
                ReaderPage {
                    index,
                    width: page.width,
                    height: page.height,
                    state,
                    paragraphs: Vec::new(),
                }
            })
            .collect::<Vec<_>>();

        for (paragraph_index, paragraph) in paragraphs.iter().enumerate() {
            for run in page_runs(&paragraph.lines) {
                if let Some(page) = reader_pages.get_mut(run.0) {
                    page.paragraphs.push(PageParagraph {
                        paragraph: paragraph_index,
                        lines: run.1,
                    });
                }
            }
        }

        Ok(Self {
            texts,
            paragraphs,
            pages: reader_pages,
        })
    }

    pub fn pages(&self) -> &[ReaderPage] {
        &self.pages
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// True when at least one page carries extractable text. A mixed document
    /// stays readable; a fully scanned document shows the zero-text state.
    pub fn has_text(&self) -> bool {
        self.pages.iter().any(ReaderPage::is_text)
    }

    /// First page that can receive a browse cursor. Cursor navigation is
    /// paragraph-based, so scanned pages are skipped automatically.
    pub fn first_text_page(&self) -> Option<usize> {
        self.pages
            .iter()
            .find(|page| page.is_text())
            .map(|page| page.index)
    }

    pub fn paragraph_sources(&self, index: usize) -> Option<&[Option<PdfCharSource>]> {
        self.paragraphs
            .get(index)
            .map(|paragraph| paragraph.char_sources.as_slice())
    }

    /// First page that renders the paragraph. Used to snap the viewport to the
    /// spoken paragraph.
    pub fn page_of_paragraph(&self, paragraph: usize) -> Option<usize> {
        self.pages.iter().find_map(|page| {
            page.paragraphs
                .iter()
                .any(|candidate| candidate.paragraph == paragraph)
                .then_some(page.index)
        })
    }

    /// Maps a point in PDF page coordinates to a visual paragraph and the word
    /// under it. Quotes and ligatures keep their position because the mapping
    /// runs through the normalized speech text and its source boxes.
    pub fn target_at(&self, page_index: usize, x: f32, y: f32) -> Option<(usize, Option<usize>)> {
        let page = self.pages.get(page_index)?;

        for page_paragraph in &page.paragraphs {
            let paragraph = page_paragraph.paragraph;
            let text = self.texts.get(paragraph)?;
            let words = word_ranges(text);

            if let Some(sources) = self.paragraph_sources(paragraph) {
                for (index, source) in sources.iter().enumerate() {
                    let Some(source) = source else {
                        continue;
                    };
                    if source.page_index == page_index && source.bounds.contains(x, y) {
                        let word = words
                            .iter()
                            .position(|range| range.contains(&index))
                            .or_else(|| (!words.is_empty()).then_some(0));
                        return Some((paragraph, word));
                    }
                }
            }

            if page_paragraph
                .lines
                .iter()
                .any(|line| line.bounds.contains(x, y))
            {
                return Some((paragraph, (!words.is_empty()).then_some(0)));
            }
        }

        None
    }
}

impl Document for PdfReaderDocument {
    fn paragraphs(&self) -> &[String] {
        &self.texts
    }

    fn pdf_view(&self) -> Option<&PdfReaderDocument> {
        Some(self)
    }
}

/// Pixel width used for a scanned page image.
fn scanned_page_width(page_width: f32) -> u32 {
    let scaled = (page_width.max(1.0) * SCANNED_PAGE_SCALE).round();
    (scaled as u32).clamp(1, MAX_SCANNED_PAGE_WIDTH)
}

/// Splits one paragraph's lines into consecutive runs that share a page.
fn page_runs(lines: &[PdfLine]) -> Vec<(usize, Vec<PdfLine>)> {
    let mut runs: Vec<(usize, Vec<PdfLine>)> = Vec::new();

    for line in lines {
        match runs.last_mut() {
            Some((page_index, run)) if *page_index == line.page_index => run.push(line.clone()),
            _ => runs.push((line.page_index, vec![line.clone()])),
        }
    }

    runs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::{PdfBox, PdfChar, PdfEngine, PdfError, PdfPageImage};

    fn page(lines: &[&str]) -> PdfPage {
        let font_size = 12.0;
        let mut chars = Vec::new();
        for (row, text) in lines.iter().enumerate() {
            let baseline = 700.0 - row as f32 * 18.0;
            let mut x = 72.0;
            for character in text.chars() {
                let width = 6.0;
                chars.push(PdfChar {
                    text: character,
                    bounds: PdfBox {
                        left: x,
                        bottom: baseline,
                        right: x + width,
                        top: baseline + font_size,
                    },
                    origin_x: x,
                    origin_y: baseline,
                    font_size,
                    rotation_degrees: 0.0,
                });
                x += width;
            }
        }

        PdfPage {
            text: lines.join("\n"),
            chars,
            width: 612.0,
            height: 792.0,
            structure_order: None,
        }
    }

    fn document(pages: &[PdfPage]) -> PdfReaderDocument {
        PdfReaderDocument::from_pages(pages).expect("pdf reader document")
    }

    #[test]
    fn text_pdf_becomes_speech_paragraphs_and_reader_pages() {
        let document = document(&[page(&["Hello, PDF.", "Second line."])]);

        assert_eq!(document.paragraphs(), ["Hello, PDF. Second line."]);
        assert_eq!(document.page_count(), 1);
        assert_eq!(document.pages()[0].paragraphs.len(), 1);
        assert_eq!(document.pages()[0].paragraphs[0].paragraph, 0);
        assert_eq!(
            document.pages()[0].paragraphs[0]
                .lines
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>(),
            ["Hello, PDF.", "Second line."]
        );
    }

    #[test]
    fn stitched_paragraph_appears_on_both_source_pages() {
        let first = page(&["The sentence continues"]);
        let second = page(&["on the next page."]);

        let document = document(&[first, second]);

        assert_eq!(document.paragraphs().len(), 1);
        assert_eq!(document.pages()[0].paragraphs[0].paragraph, 0);
        assert_eq!(document.pages()[1].paragraphs[0].paragraph, 0);
        assert_eq!(
            document.paragraphs()[0],
            "The sentence continues on the next page."
        );
    }

    #[test]
    fn source_boxes_follow_normalized_speech_characters() {
        let document = document(&[page(&["The ﬁnal word."])]);
        let text = &document.paragraphs()[0];
        let sources = document.paragraph_sources(0).expect("sources");

        assert_eq!(text, "The final word.");
        assert_eq!(sources.len(), text.chars().count());

        let start = text.find("final").expect("word");
        let word_sources = &sources[start..start + "final".chars().count()];
        assert!(word_sources.iter().all(Option::is_some));
        let first = word_sources[0].expect("fi source");
        let last = word_sources[word_sources.len() - 1].expect("al source");
        assert!(first.bounds.left < last.bounds.left);
        assert_eq!(first.page_index, 0);
    }

    #[test]
    fn page_of_paragraph_finds_the_rendering_page() {
        let document = document(&[
            page(&["First page ends with a sentence."]),
            page(&["Second page starts."]),
        ]);

        assert_eq!(document.page_of_paragraph(0), Some(0));
        assert_eq!(document.page_of_paragraph(1), Some(1));
        assert_eq!(document.page_of_paragraph(2), None);
    }

    #[test]
    fn a_click_maps_through_source_boxes_to_paragraph_and_word() {
        let document = document(&[page(&["Hello, PDF."])]);

        assert_eq!(document.target_at(0, 73.0, 706.0), Some((0, Some(0))));
        assert_eq!(document.target_at(0, 115.0, 706.0), Some((0, Some(1))));
        assert_eq!(document.target_at(0, 1.0, 1.0), None);
    }

    struct FakeEngine {
        pages: Vec<PdfPage>,
    }

    impl PdfEngine for FakeEngine {
        fn page_count(&self) -> usize {
            self.pages.len()
        }

        fn page(&self, index: usize) -> Result<PdfPage, PdfError> {
            Ok(self.pages[index].clone())
        }

        fn render_page(&self, _index: usize, _target_width: u32) -> Result<PdfPageImage, PdfError> {
            Ok(PdfPageImage {
                width: 2,
                height: 1,
                rgba: vec![255, 0, 0, 255, 0, 255, 0, 255],
            })
        }
    }

    #[test]
    fn scanned_pages_keep_their_place_and_skip_the_cursor() {
        let document = document(&[page(&[]), page(&["Readable text."])]);

        assert!(document.has_text());
        assert!(document.pages()[0].is_scanned());
        assert!(document.pages()[0].paragraphs.is_empty());
        assert!(document.pages()[1].is_text());
        assert_eq!(document.first_text_page(), Some(1));
        assert_eq!(document.page_of_paragraph(0), Some(1));
        assert_eq!(document.target_at(0, 1.0, 1.0), None);
    }

    #[test]
    fn a_document_with_no_text_pages_reports_no_text() {
        let document = document(&[page(&[]), page(&[])]);

        assert!(!document.has_text());
        assert!(document.paragraphs().is_empty());
        assert_eq!(document.first_text_page(), None);
        assert!(document.pages().iter().all(ReaderPage::is_scanned));
    }

    #[test]
    fn opening_through_an_engine_renders_only_scanned_pages() {
        let engine = FakeEngine {
            pages: vec![page(&[]), page(&["Readable text."])],
        };

        let document = PdfReaderDocument::from_engine(&engine).expect("pdf reader document");

        assert_eq!(
            document.pages()[0].image(),
            Some(&PdfPageImage {
                width: 2,
                height: 1,
                rgba: vec![255, 0, 0, 255, 0, 255, 0, 255],
            })
        );
        assert!(document.pages()[1].image().is_none());
    }
}
