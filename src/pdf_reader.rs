use std::fmt;
use std::path::Path;

use crate::app_data::AppData;
use crate::chapters::{Chapter, ChapterTarget};
use crate::document::Document;
use crate::pdf::{PdfEngine, PdfError, PdfOutlineEntry, PdfPage, PdfPageImage, PdfiumEngine};
use crate::pdf_layout::{PdfCharSource, PdfLine, PdfParagraph};
use crate::pdf_skip;
use crate::pdf_text::{self, PdfTextError};
use crate::reading::word_ranges;

/// Fixed render scale for page images, in pixels per PDF point.
const PAGE_IMAGE_SCALE: f32 = 2.0;
/// Upper bound so a pathological page does not allocate an enormous texture.
const MAX_PAGE_IMAGE_WIDTH: u32 = 4096;

/// How a reader page can be displayed. Text pages use the reconstructed
/// paragraphs; scanned pages fall back to a rendered page image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReaderPageState {
    /// Page metadata is known, but its text layer has not been extracted yet.
    Pending,
    Text,
    Scanned {
        image: Option<PdfPageImage>,
    },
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

    pub fn is_pending(&self) -> bool {
        matches!(self.state, ReaderPageState::Pending)
    }

    pub fn image(&self) -> Option<&PdfPageImage> {
        match &self.state {
            ReaderPageState::Scanned { image } => image.as_ref(),
            ReaderPageState::Pending | ReaderPageState::Text => None,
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
    chapters: Vec<Chapter>,
    /// Engine retained for pages that have not been extracted yet.
    engine: Option<Box<dyn PdfEngine>>,
    skip_stats: pdf_skip::SkipStats,
    /// Number of leading pages that have been extracted.
    extracted_through: usize,
}

/// Pages extracted eagerly when a PDF opens. Two pages establish the repeated
/// margin and body-font statistics without parsing the whole document.
const WARMUP_PAGES: usize = 2;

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
    /// Opens a PDF and extracts only the first pages. The rest are extracted
    /// on demand by [`Self::ensure_through`], so a large file does not block
    /// the first frame.
    pub fn open(path: &Path, app_data: &AppData) -> Result<Self, PdfReaderError> {
        let engine = PdfiumEngine::open(path, app_data)?;
        Self::from_lazy_engine(Box::new(engine))
    }

    /// Opens a PDF through any engine, extracting only the warm-up pages.
    pub fn from_lazy_engine(engine: Box<dyn PdfEngine>) -> Result<Self, PdfReaderError> {
        let page_count = engine.page_count();
        let chapters = pdf_chapters(&engine.outline(), page_count);
        if page_count == 0 {
            return Ok(Self {
                texts: Vec::new(),
                paragraphs: Vec::new(),
                pages: Vec::new(),
                chapters,
                engine: Some(engine),
                skip_stats: pdf_skip::SkipStats::default(),
                extracted_through: 0,
            });
        }

        let first = engine.page(0)?;
        let pages = (0..page_count)
            .map(|index| ReaderPage {
                index,
                width: first.width,
                height: first.height,
                state: ReaderPageState::Pending,
                paragraphs: Vec::new(),
            })
            .collect();

        let mut document = Self {
            texts: Vec::new(),
            paragraphs: Vec::new(),
            pages,
            chapters,
            engine: Some(engine),
            skip_stats: pdf_skip::SkipStats::default(),
            extracted_through: 0,
        };
        let warmup = WARMUP_PAGES.min(page_count);
        document.ensure_through(warmup - 1)?;
        Ok(document)
    }

    /// Extracts every page from the first unloaded page through `last_page`.
    /// Paragraph indices never change for pages already extracted.
    pub fn ensure_through(&mut self, last_page: usize) -> Result<(), PdfReaderError> {
        if self.engine.is_none() || self.pages.is_empty() {
            return Ok(());
        }
        let last = last_page.min(self.pages.len() - 1);

        for index in self.extracted_through..=last {
            let Some(engine) = self.engine.as_deref() else {
                break;
            };
            let page = engine.page(index)?;
            let lines = pdf_skip::page_lines(&page);
            self.skip_stats.add_page(&page, &lines);
            let filtered = self.skip_stats.filter_page(&page, lines);
            let runs = pdf_text::push_page(&mut self.paragraphs, index, &page, filtered)?;
            self.texts = self
                .paragraphs
                .iter()
                .map(|paragraph| paragraph.text.clone())
                .collect();

            // Page images are rendered lazily by the reading view for the
            // pages that are actually visible. Extraction only classifies the
            // page so a large document never rasterizes at open.
            let state = if pdf_text::has_text(&page) {
                ReaderPageState::Text
            } else {
                ReaderPageState::Scanned { image: None }
            };

            let reader_page = &mut self.pages[index];
            reader_page.width = page.width;
            reader_page.height = page.height;
            reader_page.state = state;
            reader_page.paragraphs = runs
                .into_iter()
                .map(|(paragraph, lines)| PageParagraph { paragraph, lines })
                .collect();
            self.extracted_through = index + 1;
        }

        Ok(())
    }

    /// Extracts the whole document. Playback builds one schedule for the
    /// document, so it needs every paragraph before it starts.
    pub fn ensure_all(&mut self) -> Result<(), PdfReaderError> {
        self.ensure_through(self.pages.len().saturating_sub(1))
    }

    /// True when no page extraction remains.
    pub fn is_fully_extracted(&self) -> bool {
        self.engine.is_none() || self.pages.is_empty() || self.extracted_through >= self.pages.len()
    }

    /// Extracts exactly one pending page. The caller slices a full extraction
    /// across frames so the UI keeps painting and the spinner keeps moving.
    pub fn ensure_next_page(&mut self) -> Result<(), PdfReaderError> {
        if self.is_fully_extracted() {
            return Ok(());
        }
        self.ensure_through(self.extracted_through)
    }

    /// Extracts every page eagerly. Kept for tests and for callers that already
    /// hold all page data.
    pub fn from_engine(engine: &dyn PdfEngine) -> Result<Self, PdfReaderError> {
        let page_count = engine.page_count();
        let mut pages = Vec::with_capacity(page_count);
        for index in 0..page_count {
            let page = engine.page(index)?;
            pages.push(page);
        }
        let mut document = Self::from_pages(&pages)?;
        document.chapters = pdf_chapters(&engine.outline(), page_count);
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
            chapters: Vec::new(),
            engine: None,
            skip_stats: pdf_skip::SkipStats::default(),
            extracted_through: pages.len(),
        })
    }

    pub fn pages(&self) -> &[ReaderPage] {
        &self.pages
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Rasterizes one page for display. The reading view calls this only for
    /// pages that are visible and caches the result as a texture, so pages
    /// outside the viewport never allocate an image.
    pub fn render_page_image(&self, index: usize, target_width: u32) -> Option<PdfPageImage> {
        self.engine
            .as_deref()?
            .render_page(index, target_width)
            .ok()
    }

    /// True when at least one page carries extractable text. A mixed document
    /// stays readable; a fully scanned document shows the zero-text state.
    /// Pages that have not been extracted remain unknown, so the zero-text
    /// state waits for them instead of hiding readable pages.
    pub fn has_text(&self) -> bool {
        self.pages
            .iter()
            .any(|page| page.is_text() || page.is_pending())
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
    /// First paragraph on `page_index` or the next page with text. Pages are
    /// extracted on demand, so a chapter jump loads only what it needs.
    pub fn first_paragraph_on_or_after_page(
        &mut self,
        page_index: usize,
    ) -> Result<Option<usize>, PdfReaderError> {
        if self.pages.is_empty() {
            return Ok(None);
        }
        self.ensure_through(page_index.min(self.pages.len() - 1))?;

        Ok(self
            .pages
            .iter()
            .skip(page_index)
            .find_map(|page| page.paragraphs.first().map(|paragraph| paragraph.paragraph)))
    }

    pub fn chapters(&self) -> &[Chapter] {
        &self.chapters
    }

    /// Maps a point in PDF page coordinates to the exact speech character
    /// under it. Selection uses this instead of the word target.
    pub fn char_at(&self, page_index: usize, x: f32, y: f32) -> Option<(usize, usize)> {
        let page = self.pages.get(page_index)?;

        for page_paragraph in &page.paragraphs {
            let paragraph = page_paragraph.paragraph;
            let Some(sources) = self.paragraph_sources(paragraph) else {
                continue;
            };
            for (index, source) in sources.iter().enumerate() {
                let Some(source) = source else {
                    continue;
                };
                if source.page_index == page_index && source.bounds.contains(x, y) {
                    return Some((paragraph, index));
                }
            }

            for line in &page_paragraph.lines {
                if !line.bounds.contains(x, y) {
                    continue;
                }
                let first = sources.iter().position(|source| {
                    source.is_some_and(|source| {
                        source.page_index == page_index
                            && source_y(source) >= line.bounds.bottom - 1.0
                            && source_y(source) <= line.bounds.top + 1.0
                    })
                });
                if let Some(index) = first {
                    return Some((paragraph, index));
                }
            }
        }

        None
    }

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

    fn chapters(&self) -> &[Chapter] {
        &self.chapters
    }

    fn pdf_view(&self) -> Option<&PdfReaderDocument> {
        Some(self)
    }

    fn pdf_view_mut(&mut self) -> Option<&mut PdfReaderDocument> {
        Some(self)
    }
}

/// Vertical centre of a mapped character, in PDF page coordinates.
fn source_y(source: PdfCharSource) -> f32 {
    (source.bounds.bottom + source.bounds.top) / 2.0
}

/// Converts engine outline rows into chapter targets. Out-of-range pages are
/// dropped so a damaged outline cannot create an unreachable row.
fn pdf_chapters(outline: &[PdfOutlineEntry], page_count: usize) -> Vec<Chapter> {
    outline
        .iter()
        .filter(|entry| entry.page_index < page_count)
        .map(|entry| Chapter {
            title: entry.title.clone(),
            depth: entry.depth,
            target: ChapterTarget::PdfPage(entry.page_index),
        })
        .collect()
}

/// Pixel width used when rasterizing a PDF page for display. Two pixels per
/// PDF point is crisp at the default page card and capped so a pathological
/// page cannot allocate an enormous texture.
pub fn display_page_width(page_width: f32) -> u32 {
    let scaled = (page_width.max(1.0) * PAGE_IMAGE_SCALE).round();
    (scaled as u32).clamp(1, MAX_PAGE_IMAGE_WIDTH)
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
    fn character_targets_map_to_speech_offsets() {
        let document = document(&[page(&["Hi there"])]);

        let target = document.char_at(0, 91.0, 706.0);

        assert_eq!(target, Some((0, 3)));
        assert_eq!(document.paragraphs()[0].chars().nth(3), Some('t'));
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

    struct OutlineEngine {
        pages: Vec<PdfPage>,
        outline: Vec<PdfOutlineEntry>,
    }

    impl PdfEngine for OutlineEngine {
        fn page_count(&self) -> usize {
            self.pages.len()
        }

        fn page(&self, index: usize) -> Result<PdfPage, PdfError> {
            Ok(self.pages[index].clone())
        }

        fn render_page(&self, _index: usize, _target_width: u32) -> Result<PdfPageImage, PdfError> {
            Ok(PdfPageImage {
                width: 1,
                height: 1,
                rgba: vec![255, 255, 255, 255],
            })
        }

        fn outline(&self) -> Vec<PdfOutlineEntry> {
            self.outline.clone()
        }
    }

    #[test]
    fn outline_bookmarks_become_page_chapters_and_jump_lazily() {
        let engine = OutlineEngine {
            pages: vec![
                page(&["Opening page."]),
                page(&["Middle page."]),
                page(&["Closing page."]),
            ],
            outline: vec![
                PdfOutlineEntry {
                    title: "Opening".to_owned(),
                    depth: 0,
                    page_index: 0,
                },
                PdfOutlineEntry {
                    title: "Closing".to_owned(),
                    depth: 0,
                    page_index: 2,
                },
                PdfOutlineEntry {
                    title: "Off the end".to_owned(),
                    depth: 0,
                    page_index: 9,
                },
            ],
        };

        let mut document = PdfReaderDocument::from_lazy_engine(Box::new(engine)).unwrap();

        assert_eq!(
            document.chapters(),
            [
                Chapter {
                    title: "Opening".to_owned(),
                    depth: 0,
                    target: ChapterTarget::PdfPage(0),
                },
                Chapter {
                    title: "Closing".to_owned(),
                    depth: 0,
                    target: ChapterTarget::PdfPage(2),
                },
            ]
        );
        assert!(document.pages()[2].is_pending());

        assert_eq!(
            document.first_paragraph_on_or_after_page(2).unwrap(),
            Some(2)
        );
        assert!(document.pages()[2].is_text());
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

    struct CountingEngine {
        pages: Vec<PdfPage>,
        page_loads: std::cell::Cell<usize>,
    }

    impl PdfEngine for CountingEngine {
        fn page_count(&self) -> usize {
            self.pages.len()
        }

        fn page(&self, index: usize) -> Result<PdfPage, PdfError> {
            self.page_loads.set(self.page_loads.get() + 1);
            Ok(self.pages[index].clone())
        }

        fn render_page(&self, _index: usize, _target_width: u32) -> Result<PdfPageImage, PdfError> {
            Ok(PdfPageImage {
                width: 1,
                height: 1,
                rgba: vec![0, 0, 0, 255],
            })
        }
    }

    #[test]
    fn lazy_open_extracts_only_the_warmup_pages() {
        let engine = CountingEngine {
            pages: vec![
                page(&["First page."]),
                page(&["Second page."]),
                page(&["Third page."]),
            ],
            page_loads: std::cell::Cell::new(0),
        };

        let mut document =
            PdfReaderDocument::from_lazy_engine(Box::new(engine)).expect("lazy document");

        assert_eq!(document.page_count(), 3);
        assert_eq!(document.paragraphs(), ["First page.", "Second page."]);
        assert!(document.pages()[2].is_pending());

        document.ensure_through(2).expect("extract third page");

        assert_eq!(
            document.paragraphs(),
            ["First page.", "Second page.", "Third page."]
        );
        assert!(document.pages()[2].is_text());
        assert_eq!(document.pages()[2].paragraphs[0].paragraph, 2);
    }

    #[test]
    fn ensure_next_page_extracts_one_page_and_reports_completion() {
        let engine = CountingEngine {
            pages: vec![
                page(&["First page."]),
                page(&["Second page."]),
                page(&["Third page."]),
                page(&["Fourth page."]),
            ],
            page_loads: std::cell::Cell::new(0),
        };

        let mut document =
            PdfReaderDocument::from_lazy_engine(Box::new(engine)).expect("lazy document");

        assert!(!document.is_fully_extracted());
        assert!(document.pages()[2].is_pending());
        assert!(document.pages()[3].is_pending());

        document.ensure_next_page().expect("extract one page");
        assert!(document.pages()[2].is_text());
        assert!(document.pages()[3].is_pending());
        assert!(!document.is_fully_extracted());

        document.ensure_next_page().expect("extract fourth page");
        assert!(document.pages()[3].is_text());
        assert!(document.is_fully_extracted());

        document
            .ensure_next_page()
            .expect("finished extraction is a no-op");
        assert_eq!(document.paragraphs().len(), 4);
    }

    #[test]
    fn lazy_extraction_stitches_a_later_page_into_the_previous_paragraph() {
        let engine = CountingEngine {
            pages: vec![
                page(&["Page one."]),
                page(&["The sentence continues"]),
                page(&["on the next page."]),
            ],
            page_loads: std::cell::Cell::new(0),
        };

        let mut document =
            PdfReaderDocument::from_lazy_engine(Box::new(engine)).expect("lazy document");
        assert_eq!(document.paragraphs().len(), 2);

        document.ensure_through(2).expect("extract third page");

        assert_eq!(document.paragraphs().len(), 2);
        assert_eq!(
            document.paragraphs()[1],
            "The sentence continues on the next page."
        );
        assert_eq!(document.pages()[2].paragraphs[0].paragraph, 1);
    }

    #[test]
    fn opening_through_an_engine_defers_all_page_images() {
        let engine = FakeEngine {
            pages: vec![page(&[]), page(&["Readable text."])],
        };

        let document =
            PdfReaderDocument::from_lazy_engine(Box::new(engine)).expect("pdf reader document");

        assert!(document.pages().iter().all(|page| page.image().is_none()));
        assert_eq!(
            document.render_page_image(0, 64),
            Some(PdfPageImage {
                width: 2,
                height: 1,
                rgba: vec![255, 0, 0, 255, 0, 255, 0, 255],
            })
        );
    }
}
