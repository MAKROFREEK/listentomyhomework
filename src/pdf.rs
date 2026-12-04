use std::env;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use pdfium_render::prelude::{PdfDocument, Pdfium, PdfiumError, PdfiumLibraryBindings};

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
}

/// The geometric extraction result for one page.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfPage {
    pub text: String,
    pub chars: Vec<PdfChar>,
    pub width: f32,
    pub height: f32,
}

/// Seam over a PDF extraction backend. Reading order and paragraph
/// reconstruction belong to the caller, not the engine.
pub trait PdfEngine {
    fn page_count(&self) -> usize;
    fn page(&self, index: usize) -> Result<PdfPage, PdfError>;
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
        let bindings = Pdfium::bind_to_library(library).map_err(|source| PdfError::Library {
            path: library.to_owned(),
            source,
        })?;
        Self::from_bindings(path, bindings)
    }

    fn open_with_system_library(path: &Path) -> Result<Self, PdfError> {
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
        let bytes = fs::read(path).map_err(|source| PdfError::Io {
            path: path.to_owned(),
            source,
        })?;

        // PdfDocument borrows its Pdfium instance for the document's whole
        // lifetime. One leaked, process-wide instance keeps that borrow valid.
        static PDFIUM: OnceLock<&'static Pdfium> = OnceLock::new();
        let pdfium = PDFIUM.get_or_init(|| Box::leak(Box::new(Pdfium::new(bindings))));
        let document = pdfium.load_pdf_from_byte_vec(bytes, None)?;

        Ok(Self { document })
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
        for character in text.chars().iter() {
            let Some(value) = character.unicode_char() else {
                continue;
            };
            let bounds = character.tight_bounds()?;
            let (origin_x, origin_y) = character.origin()?;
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
            });
        }

        Ok(PdfPage {
            text: all,
            chars,
            width: size.width().value,
            height: size.height().value,
        })
    }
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
