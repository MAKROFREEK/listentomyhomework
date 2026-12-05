use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::app_data::{AppData, content_hash, write_atomic};
use crate::chapters::{self, Chapter};
use crate::epub_reader::{EpubReaderDocument, EpubReaderError};
use crate::library::Format;
use crate::pdf_reader::{self, PdfReaderDocument, PdfReaderError};

pub trait Document {
    fn paragraphs(&self) -> &[String];

    /// Chapter targets in reading order. Empty when the format has none.
    fn chapters(&self) -> &[Chapter] {
        &[]
    }

    /// Returns the PDF reading view when this document is a PDF.
    fn pdf_view(&self) -> Option<&PdfReaderDocument> {
        None
    }

    /// Mutable PDF reading view, used to extract pages that scroll into view.
    fn pdf_view_mut(&mut self) -> Option<&mut PdfReaderDocument> {
        None
    }

    /// Returns the EPUB reading view when this document is an EPUB.
    fn epub_view(&self) -> Option<&EpubReaderDocument> {
        None
    }
}

#[derive(Debug)]
pub enum DocumentError {
    UnsupportedFormat(PathBuf),
    Io {
        path: PathBuf,
        source: io::Error,
    },
    InvalidUtf8(PathBuf),
    Pdf {
        path: PathBuf,
        source: PdfReaderError,
    },
    Epub {
        path: PathBuf,
        source: EpubReaderError,
    },
}

impl fmt::Display for DocumentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFormat(path) => {
                write!(formatter, "Unsupported document format: {}", path.display())
            }
            Self::Io { path, source } => {
                write!(formatter, "Cannot read {}: {source}", path.display())
            }
            Self::InvalidUtf8(path) => {
                write!(formatter, "Document is not UTF-8: {}", path.display())
            }
            Self::Pdf { path, source } => {
                write!(formatter, "Cannot read PDF {}: {source}", path.display())
            }
            Self::Epub { path, source } => {
                write!(formatter, "Cannot read EPUB {}: {source}", path.display())
            }
        }
    }
}

impl std::error::Error for DocumentError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Pdf { source, .. } => Some(source),
            Self::Epub { source, .. } => Some(source),
            _ => None,
        }
    }
}

struct LoadedDocument {
    paragraphs: Vec<String>,
    chapters: Vec<Chapter>,
}

impl Document for LoadedDocument {
    fn paragraphs(&self) -> &[String] {
        &self.paragraphs
    }

    fn chapters(&self) -> &[Chapter] {
        &self.chapters
    }
}

pub fn load(path: &Path, app_data: &AppData) -> Result<Box<dyn Document>, DocumentError> {
    match Format::from_path(path) {
        Some(Format::Txt | Format::Markdown) => {}
        Some(Format::Pdf) => {
            return pdf_reader::PdfReaderDocument::open(path, app_data)
                .map(|document| Box::new(document) as Box<dyn Document>)
                .map_err(|source| DocumentError::Pdf {
                    path: path.to_owned(),
                    source,
                });
        }
        Some(Format::Epub) => {
            return EpubReaderDocument::open(path)
                .map(|document| Box::new(document) as Box<dyn Document>)
                .map_err(|source| DocumentError::Epub {
                    path: path.to_owned(),
                    source,
                });
        }
        _ => return Err(DocumentError::UnsupportedFormat(path.to_owned())),
    }

    let bytes = fs::read(path).map_err(|source| io_error(path, source))?;
    let hash = content_hash(&bytes);

    let text = read_or_create_parsed_cache(path, bytes, &hash, app_data)?;

    let (paragraphs, chapters) = match Format::from_path(path) {
        Some(Format::Markdown) => chapters::markdown(&text),
        _ => chapters::plain_text(&text),
    };

    Ok(Box::new(LoadedDocument {
        paragraphs,
        chapters,
    }))
}

fn read_or_create_parsed_cache(
    path: &Path,
    bytes: Vec<u8>,
    hash: &str,
    app_data: &AppData,
) -> Result<String, DocumentError> {
    let source =
        String::from_utf8(bytes).map_err(|_| DocumentError::InvalidUtf8(path.to_owned()))?;
    let cache_path = parsed_cache_path(app_data, hash);

    match fs::read(&cache_path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Ok(text),
            Err(_) => {
                // A corrupt parsed entry is a cache miss, not a load failure.
                write_parsed_cache(&cache_path, &source)?;
                Ok(source)
            }
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            write_parsed_cache(&cache_path, &source)?;
            Ok(source)
        }
        Err(source) => Err(io_error(&cache_path, source)),
    }
}

fn parsed_cache_path(app_data: &AppData, content_hash: &str) -> PathBuf {
    app_data.parsed_cache.join(format!("{content_hash}.txt"))
}

fn write_parsed_cache(path: &Path, text: &str) -> Result<(), DocumentError> {
    write_atomic(path, text.as_bytes()).map_err(|source| io_error(path, source))
}

fn io_error(path: &Path, source: io::Error) -> DocumentError {
    DocumentError::Io {
        path: path.to_owned(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(label: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("ltmh-doc-{label}-{}-{unique}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn write_source(root: &Path, name: &str, text: &str) -> PathBuf {
        let path = root.join(name);
        fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn empty_document_has_no_paragraphs() {
        let root = temp_root("empty");
        let app_data = AppData::from_root(&root);
        let source = write_source(&root, "empty.txt", "");

        let document = load(&source, &app_data).unwrap();

        assert!(document.paragraphs().is_empty());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn short_document_has_one_paragraph() {
        let root = temp_root("short");
        let app_data = AppData::from_root(&root);
        let source = write_source(&root, "short.md", "A short document.");

        let document = load(&source, &app_data).unwrap();

        assert_eq!(document.paragraphs(), ["A short document."]);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn blank_lines_separate_multi_paragraph_documents() {
        let root = temp_root("multi");
        let app_data = AppData::from_root(&root);
        let source = write_source(
            &root,
            "multi.txt",
            "First paragraph.\r\nStill first.\r\n\r\nSecond paragraph.\n\n\nThird.",
        );

        let document = load(&source, &app_data).unwrap();

        assert_eq!(
            document.paragraphs(),
            [
                "First paragraph. Still first.",
                "Second paragraph.",
                "Third."
            ]
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn parsed_output_is_cached_by_content_hash_and_reused() {
        let root = temp_root("cache");
        let app_data = AppData::from_root(&root);
        let source = write_source(&root, "cached.txt", "Source text.");
        let cache_path = app_data
            .parsed_cache
            .join("74b8d3f4b47dbe764f0653f2b4b79ac138d5c1cfaf28631aa46536d1a6a7641d.txt");

        fs::create_dir_all(&app_data.parsed_cache).unwrap();
        fs::write(&cache_path, "Cached text.").unwrap();

        let document = load(&source, &app_data).unwrap();

        assert_eq!(document.paragraphs(), ["Cached text."]);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_corrupt_parsed_cache_regenerates_from_the_source() {
        let root = temp_root("corrupt-cache");
        let app_data = AppData::from_root(&root);
        let source = write_source(&root, "corrupt.txt", "Fresh source.");
        let hash = content_hash(b"Fresh source.");
        let cache_path = app_data.parsed_cache.join(format!("{hash}.txt"));
        fs::create_dir_all(&app_data.parsed_cache).unwrap();
        fs::write(&cache_path, [0xff, 0xfe, 0xfd]).unwrap();

        let document = load(&source, &app_data).unwrap();

        assert_eq!(document.paragraphs(), ["Fresh source."]);
        assert_eq!(fs::read_to_string(cache_path).unwrap(), "Fresh source.");

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn loading_writes_the_parsed_cache() {
        let root = temp_root("write-cache");
        let app_data = AppData::from_root(&root);
        let source = write_source(&root, "new.txt", "Fresh text.");
        let cache_path = app_data
            .parsed_cache
            .join("a5aff2b89992e35ca7ad3e62a14a7b7b5cf47984c262a068965b3b29bf4fe592.txt");

        load(&source, &app_data).unwrap();

        assert_eq!(fs::read_to_string(cache_path).unwrap(), "Fresh text.");

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn epub_loads_through_the_document_seam() {
        let root = temp_root("epub");
        let app_data = AppData::from_root(&root);
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/epub/single.epub");

        let document = load(&source, &app_data).unwrap();

        assert_eq!(
            document.paragraphs(),
            ["Chapter One", "Hello from a single chapter."]
        );
        assert!(document.epub_view().is_some());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn markdown_headings_load_as_chapters() {
        let root = temp_root("markdown-chapters");
        let app_data = AppData::from_root(&root);
        let source = write_source(&root, "book.md", "# One\nBody.\n\n## Two ##\nMore.");

        let document = load(&source, &app_data).unwrap();

        assert_eq!(document.paragraphs(), ["One", "Body.", "Two", "More."]);
        assert_eq!(document.chapters().len(), 2);
        assert_eq!(document.chapters()[0].title, "One");
        assert_eq!(document.chapters()[1].depth, 1);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_file_returns_a_typed_io_error() {
        let root = temp_root("missing");
        let app_data = AppData::from_root(&root);
        let missing = root.join("missing.txt");

        let error = load(&missing, &app_data).err().unwrap();

        assert!(matches!(error, DocumentError::Io { .. }));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unsupported_formats_return_a_typed_error() {
        let root = temp_root("unsupported");
        let app_data = AppData::from_root(&root);
        let source = write_source(&root, "book.docx", "not a document");

        let error = load(&source, &app_data).err().unwrap();

        assert!(matches!(error, DocumentError::UnsupportedFormat(_)));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_utf8_returns_a_typed_error() {
        let root = temp_root("utf8");
        let app_data = AppData::from_root(&root);
        let source = root.join("binary.txt");
        fs::write(&source, [0xff, 0xfe, 0xfd]).unwrap();

        let error = load(&source, &app_data).err().unwrap();

        assert!(matches!(error, DocumentError::InvalidUtf8(_)));

        fs::remove_dir_all(root).unwrap();
    }
}
