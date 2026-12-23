use std::env;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use pdfium_render::prelude::{
    FPDF_DOCUMENT, FPDF_PAGE, FPDF_STRUCTELEMENT, PdfBookmark, PdfDocument, PdfRenderConfig,
    Pdfium, PdfiumError, PdfiumLibraryBindings, PdfiumLibraryBindingsAccessor,
};

use crate::app_data::AppData;

pub const PDFIUM_LIBRARY_ENV: &str = "LISTENTOMYHOMEWORK_PDFIUM";

/// An axis-aligned PDF rectangle in PDF points. The origin is the bottom-left
/// corner of the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfBox {
    pub left: f32,
    pub bottom: f32,
    pub right: f32,
    pub top: f32,
}

impl PdfBox {
    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    pub fn height(&self) -> f32 {
        self.top - self.bottom
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.left && x <= self.right && y >= self.bottom && y <= self.top
    }
}

/// One extracted character and the geometry needed to reconstruct reading
/// order and paint highlights.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfChar {
    pub text: char,
    pub bounds: PdfBox,
    pub origin_x: f32,
    pub origin_y: f32,
    pub font_size: f32,
    /// Rotation of the glyph in degrees. Upright text is near zero.
    pub rotation_degrees: f32,
}

/// The geometric extraction result for one page.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfPage {
    pub text: String,
    pub chars: Vec<PdfChar>,
    pub width: f32,
    pub height: f32,
    /// Indices into `chars` in tagged structure-tree order. `None` when the
    /// page has no usable structure tree, in which case callers fall back to
    /// geometric order.
    pub structure_order: Option<Vec<usize>>,
}

/// A rendered page image as tightly packed RGBA8 pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfPageImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// One document-outline row with its destination page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfOutlineEntry {
    pub title: String,
    pub depth: usize,
    pub page_index: usize,
}

/// Seam over a PDF extraction backend. Reading order and paragraph
/// reconstruction belong to the caller, not the engine.
pub trait PdfEngine {
    fn page_count(&self) -> usize;
    fn page(&self, index: usize) -> Result<PdfPage, PdfError>;

    /// Renders one page to RGBA8 at the requested pixel width. Scanned pages
    /// use this instead of a text layer.
    fn render_page(&self, index: usize, target_width: u32) -> Result<PdfPageImage, PdfError>;

    /// Document outline in depth-first reading order. Empty when the PDF has
    /// no usable outline.
    fn outline(&self) -> Vec<PdfOutlineEntry> {
        Vec::new()
    }
}

#[derive(Debug)]
pub enum PdfError {
    LibraryNotFound { searched: Vec<PathBuf> },
    Library { path: PathBuf, source: PdfiumError },
    Io { path: PathBuf, source: io::Error },
    Pdfium(PdfiumError),
    PageOutOfBounds { index: usize, page_count: usize },
}

impl fmt::Display for PdfError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LibraryNotFound { searched } => {
                write!(formatter, "PDFium library not found")?;
                if !searched.is_empty() {
                    write!(formatter, "; searched")?;
                    for path in searched {
                        write!(formatter, " {}", path.display())?;
                    }
                }
                Ok(())
            }
            Self::Library { path, source } => {
                write!(
                    formatter,
                    "Cannot load PDFium library {}: {source}",
                    path.display()
                )
            }
            Self::Io { path, source } => {
                write!(formatter, "Cannot read PDF {}: {source}", path.display())
            }
            Self::Pdfium(source) => write!(formatter, "PDFium error: {source}"),
            Self::PageOutOfBounds { index, page_count } => write!(
                formatter,
                "PDF page {index} is out of bounds for {page_count} pages"
            ),
        }
    }
}

impl std::error::Error for PdfError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Library { source, .. } => Some(source),
            Self::Io { source, .. } => Some(source),
            Self::Pdfium(source) => Some(source),
            _ => None,
        }
    }
}

impl From<PdfiumError> for PdfError {
    fn from(source: PdfiumError) -> Self {
        Self::Pdfium(source)
    }
}

pub struct PdfiumEngine {
    document: PdfDocument<'static>,
    structure: Option<StructureDocument>,
}

/// One leaked, process-wide Pdfium instance. `pdfium-render` permits binding
/// only once per process, so every later engine reuses this instance and the
/// first library path wins.
static PDFIUM: OnceLock<&'static Pdfium> = OnceLock::new();

/// A second, low-level handle to the same file. The high-level `PdfDocument`
/// does not expose its page handles, but the structure tree walk needs one.
struct StructureDocument {
    document: FPDF_DOCUMENT,
    bindings: &'static dyn PdfiumLibraryBindings,
}

impl Drop for StructureDocument {
    fn drop(&mut self) {
        unsafe {
            self.bindings.FPDF_CloseDocument(self.document);
        }
    }
}

impl PdfiumEngine {
    /// Opens a PDF using the library selected by `LISTENTOMYHOMEWORK_PDFIUM`,
    /// a packaged copy, or the system PDFium.
    pub fn open(path: &Path, app_data: &AppData) -> Result<Self, PdfError> {
        if let Some(library) = env::var_os(PDFIUM_LIBRARY_ENV) {
            return Self::open_with_library(path, Path::new(&library));
        }

        let candidates = library_candidates(app_data);
        for library in &candidates {
            if library.is_file() {
                return Self::open_with_library(path, library);
            }
        }

        Self::open_with_system_library(path).map_err(|error| match error {
            PdfError::Library { .. } => PdfError::LibraryNotFound {
                searched: candidates,
            },
            other => other,
        })
    }

    pub fn open_with_library(path: &Path, library: &Path) -> Result<Self, PdfError> {
        if let Some(pdfium) = PDFIUM.get() {
            return Self::from_pdfium(path, pdfium);
        }

        let bindings = Pdfium::bind_to_library(library).map_err(|source| PdfError::Library {
            path: library.to_owned(),
            source,
        })?;
        Self::from_bindings(path, bindings)
    }

    fn open_with_system_library(path: &Path) -> Result<Self, PdfError> {
        if let Some(pdfium) = PDFIUM.get() {
            return Self::from_pdfium(path, pdfium);
        }

        let bindings = Pdfium::bind_to_system_library().map_err(|source| PdfError::Library {
            path: PathBuf::from(Pdfium::pdfium_platform_library_name()),
            source,
        })?;
        Self::from_bindings(path, bindings)
    }

    fn from_bindings(
        path: &Path,
        bindings: Box<dyn PdfiumLibraryBindings>,
    ) -> Result<Self, PdfError> {
        // PdfDocument borrows its Pdfium instance for the document's whole
        // lifetime. One leaked, process-wide instance keeps that borrow valid.
        let pdfium = PDFIUM.get_or_init(|| Box::leak(Box::new(Pdfium::new(bindings))));
        Self::from_pdfium(path, pdfium)
    }

    fn from_pdfium(path: &Path, pdfium: &'static Pdfium) -> Result<Self, PdfError> {
        let bytes = fs::read(path).map_err(|source| PdfError::Io {
            path: path.to_owned(),
            source,
        })?;

        let bindings = pdfium.bindings();
        let structure = StructureDocument::open(path, bindings);
        let document = pdfium.load_pdf_from_byte_vec(bytes, None)?;

        Ok(Self {
            document,
            structure,
        })
    }

    fn structure_order(
        &self,
        page_index: usize,
        text_indices: &[usize],
        char_count: usize,
    ) -> Option<Vec<usize>> {
        let structure = self.structure.as_ref()?;
        let bindings = structure.bindings;
        let index = i32::try_from(page_index).ok()?;

        unsafe {
            let page = bindings.FPDF_LoadPage(structure.document, index);
            if page.is_null() {
                return None;
            }
            let order = structure_order_for_page(bindings, page, text_indices, char_count);
            bindings.FPDF_ClosePage(page);
            order
        }
    }
}

impl StructureDocument {
    fn open(path: &Path, bindings: &'static dyn PdfiumLibraryBindings) -> Option<Self> {
        let path = path.to_str()?;
        let document = unsafe { bindings.FPDF_LoadDocument(path, None) };
        if document.is_null() {
            return None;
        }
        Some(Self { document, bindings })
    }
}

unsafe fn structure_order_for_page(
    bindings: &dyn PdfiumLibraryBindings,
    page: FPDF_PAGE,
    text_indices: &[usize],
    char_count: usize,
) -> Option<Vec<usize>> {
    if text_indices.is_empty() {
        return None;
    }

    let tree = unsafe { bindings.FPDF_StructTree_GetForPage(page) };
    if tree.is_null() {
        return None;
    }

    let mut marked_content = Vec::new();
    let children = unsafe { bindings.FPDF_StructTree_CountChildren(tree) };
    if children > 0 {
        for index in 0..children {
            let element = unsafe { bindings.FPDF_StructTree_GetChildAtIndex(tree, index) };
            if !element.is_null() {
                unsafe { collect_marked_content(bindings, element, 0, &mut marked_content) };
            }
        }
    }
    unsafe { bindings.FPDF_StructTree_Close(tree) };

    if marked_content.is_empty() {
        return None;
    }

    let text_page = unsafe { bindings.FPDFText_LoadPage(page) };
    if text_page.is_null() {
        return None;
    }

    let text_count = unsafe { bindings.FPDFText_CountChars(text_page) }.max(0);
    let mut marked_content_by_text = vec![-1; text_count as usize];
    for text_index in 0..text_count {
        let object = unsafe { bindings.FPDFText_GetTextObject(text_page, text_index) };
        if object.is_null() {
            continue;
        }
        marked_content_by_text[text_index as usize] =
            unsafe { bindings.FPDFPageObj_GetMarkedContentID(object) };
    }
    unsafe { bindings.FPDFText_ClosePage(text_page) };

    let mut order = Vec::with_capacity(char_count);
    let mut seen = vec![false; char_count];
    for marked_content_id in marked_content {
        for (char_index, &text_index) in text_indices.iter().enumerate() {
            if seen[char_index] || char_index >= char_count {
                continue;
            }
            if marked_content_by_text.get(text_index).copied() == Some(marked_content_id) {
                seen[char_index] = true;
                order.push(char_index);
            }
        }
    }

    if order.is_empty() {
        return None;
    }

    for (index, was_seen) in seen.into_iter().enumerate() {
        if !was_seen {
            order.push(index);
        }
    }

    Some(order)
}

unsafe fn collect_marked_content(
    bindings: &dyn PdfiumLibraryBindings,
    element: FPDF_STRUCTELEMENT,
    depth: usize,
    marked_content: &mut Vec<i32>,
) {
    const MAX_DEPTH: usize = 64;
    if depth > MAX_DEPTH {
        return;
    }

    let children = unsafe { bindings.FPDF_StructElement_CountChildren(element) };
    if children <= 0 {
        let marked_count =
            unsafe { bindings.FPDF_StructElement_GetMarkedContentIdCount(element) }.max(0);
        for index in 0..marked_count {
            let id =
                unsafe { bindings.FPDF_StructElement_GetMarkedContentIdAtIndex(element, index) };
            if id >= 0 {
                marked_content.push(id);
            }
        }
        let id = unsafe { bindings.FPDF_StructElement_GetMarkedContentID(element) };
        if id >= 0 && !marked_content.contains(&id) {
            marked_content.push(id);
        }
        return;
    }

    for index in 0..children {
        let child = unsafe { bindings.FPDF_StructElement_GetChildAtIndex(element, index) };
        if child.is_null() {
            let id = unsafe { bindings.FPDF_StructElement_GetChildMarkedContentID(element, index) };
            if id >= 0 {
                marked_content.push(id);
            }
        } else {
            unsafe { collect_marked_content(bindings, child, depth + 1, marked_content) };
        }
    }
}

impl PdfEngine for PdfiumEngine {
    fn page_count(&self) -> usize {
        usize::try_from(self.document.pages().len()).unwrap_or(0)
    }

    fn page(&self, index: usize) -> Result<PdfPage, PdfError> {
        let page_count = self.page_count();
        if index >= page_count {
            return Err(PdfError::PageOutOfBounds { index, page_count });
        }

        let page = self.document.pages().get(index as i32)?;
        let size = page.page_size();
        let text = page.text()?;
        let all = text.all();

        let mut chars = Vec::with_capacity(all.chars().count());
        let mut text_indices = Vec::with_capacity(all.chars().count());
        for character in text.chars().iter() {
            let Some(value) = character.unicode_char() else {
                continue;
            };
            // PDFium generates synthetic spaces and line breaks. Their boxes are
            // not glyph geometry and can sort into the middle of a word; layout
            // inserts word spaces from real glyph gaps instead.
            if character.is_generated()? {
                continue;
            }
            let bounds = character.tight_bounds()?;
            let (origin_x, origin_y) = character.origin()?;
            let rotation_degrees = character.angle_degrees().unwrap_or(0.0);
            chars.push(PdfChar {
                text: value,
                bounds: PdfBox {
                    left: bounds.left().value,
                    bottom: bounds.bottom().value,
                    right: bounds.right().value,
                    top: bounds.top().value,
                },
                origin_x: origin_x.value,
                origin_y: origin_y.value,
                font_size: character.scaled_font_size().value,
                rotation_degrees,
            });
            text_indices.push(character.index());
        }

        let structure_order = self.structure_order(index, &text_indices, chars.len());

        Ok(PdfPage {
            text: all,
            chars,
            width: size.width().value,
            height: size.height().value,
            structure_order,
        })
    }

    fn render_page(&self, index: usize, target_width: u32) -> Result<PdfPageImage, PdfError> {
        let page_count = self.page_count();
        if index >= page_count {
            return Err(PdfError::PageOutOfBounds { index, page_count });
        }

        let page = self.document.pages().get(index as i32)?;
        let width = i32::try_from(target_width).unwrap_or(1).max(1);
        let config = PdfRenderConfig::new().set_target_width(width);
        let bitmap = page.render_with_config(&config)?;

        Ok(PdfPageImage {
            width: u32::try_from(bitmap.width()).unwrap_or(0),
            height: u32::try_from(bitmap.height()).unwrap_or(0),
            rgba: bitmap.as_rgba_bytes(),
        })
    }

    fn outline(&self) -> Vec<PdfOutlineEntry> {
        let mut entries = Vec::new();
        let mut top = self.document.bookmarks().root();
        let mut visited = 0;

        while let Some(bookmark) = top {
            if visited >= 10_000 {
                break;
            }
            visited += 1;
            collect_outline(&bookmark, 0, &mut entries);
            top = bookmark.next_sibling();
        }

        entries
    }
}

fn collect_outline(bookmark: &PdfBookmark<'_>, depth: usize, entries: &mut Vec<PdfOutlineEntry>) {
    if depth > 64 {
        return;
    }

    let title = bookmark
        .title()
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if !title.is_empty()
        && let Some(page_index) = bookmark_page(bookmark)
    {
        entries.push(PdfOutlineEntry {
            title,
            depth,
            page_index,
        });
    }

    for child in bookmark.iter_direct_children() {
        collect_outline(&child, depth + 1, entries);
    }
}

fn bookmark_page(bookmark: &PdfBookmark<'_>) -> Option<usize> {
    if let Some(destination) = bookmark.destination()
        && let Ok(page) = destination.page_index()
    {
        return Some(page as usize);
    }

    let action = bookmark.action()?;
    let local = action.as_local_destination_action()?;
    let destination = local.destination().ok()?;
    destination.page_index().ok().map(|page| page as usize)
}

/// Paths tried in order when no explicit PDFium library is supplied.
pub fn library_candidates(app_data: &AppData) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let name = Pdfium::pdfium_platform_library_name();

    if let Some(path) = env::var_os(PDFIUM_LIBRARY_ENV) {
        candidates.push(PathBuf::from(path));
    }
    candidates.push(app_data.root.join("pdfium").join(&name));

    if let Ok(executable) = env::current_exe()
        && let Some(directory) = executable.parent()
    {
        candidates.push(directory.join(&name));
    }

    #[cfg(debug_assertions)]
    candidates.push(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/pdfium/lib")
            .join(&name),
    );

    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_data() -> AppData {
        AppData::from_root("/tmp/ltmh-pdf-unit-app-data")
    }

    #[test]
    fn pdf_box_reports_dimensions() {
        let bounds = PdfBox {
            left: 10.0,
            bottom: 20.0,
            right: 14.0,
            top: 32.0,
        };

        assert_eq!(bounds.width(), 4.0);
        assert_eq!(bounds.height(), 12.0);
        assert!(bounds.contains(12.0, 26.0));
        assert!(!bounds.contains(9.9, 26.0));
    }

    #[test]
    fn page_out_of_bounds_is_typed() {
        let error = PdfError::PageOutOfBounds {
            index: 2,
            page_count: 2,
        };

        assert_eq!(error.to_string(), "PDF page 2 is out of bounds for 2 pages");
    }

    #[test]
    fn library_candidates_include_the_packaged_path() {
        let root = PathBuf::from("/tmp/ltmh-pdf-unit");
        let candidates = library_candidates(&AppData::from_root(&root));

        assert!(
            candidates.contains(
                &root
                    .join("pdfium")
                    .join(Pdfium::pdfium_platform_library_name())
            )
        );
    }

    #[test]
    fn missing_library_name_is_reported() {
        let error = PdfError::LibraryNotFound {
            searched: vec![PathBuf::from("/missing/libpdfium.so")],
        };

        assert!(error.to_string().contains("/missing/libpdfium.so"));
    }

    #[test]
    fn app_data_root_is_used_for_the_packaged_library() {
        let candidates = library_candidates(&app_data());

        assert!(
            candidates.contains(
                &PathBuf::from("/tmp/ltmh-pdf-unit-app-data/pdfium")
                    .join(Pdfium::pdfium_platform_library_name())
            )
        );
    }
}
