use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::app_data::{AppData, content_hash};
use crate::library::Format;

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

pub trait Document {
    fn paragraphs(&self) -> &[String];
}

#[derive(Debug)]
pub enum DocumentError {
    UnsupportedFormat(PathBuf),
    Io { path: PathBuf, source: io::Error },
    InvalidUtf8(PathBuf),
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
        }
    }
}

impl std::error::Error for DocumentError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

struct LoadedDocument {
    paragraphs: Vec<String>,
}

impl Document for LoadedDocument {
    fn paragraphs(&self) -> &[String] {
        &self.paragraphs
    }
}

pub fn load(path: &Path, app_data: &AppData) -> Result<Box<dyn Document>, DocumentError> {
    match Format::from_path(path) {
        Some(Format::Txt | Format::Markdown) => {}
        _ => return Err(DocumentError::UnsupportedFormat(path.to_owned())),
    }

    let bytes = fs::read(path).map_err(|source| io_error(path, source))?;
    let hash = content_hash(&bytes);

    let text = read_or_create_parsed_cache(path, bytes, &hash, app_data)?;

    Ok(Box::new(LoadedDocument {
        paragraphs: split_paragraphs(&text),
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

    match fs::read_to_string(&cache_path) {
        Ok(text) => Ok(text),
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
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| io_error(parent, source))?;
    }

    let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let temporary = path.with_extension(format!("{}.{sequence}.tmp", std::process::id()));
    fs::write(&temporary, text).map_err(|source| io_error(&temporary, source))?;

    if let Err(source) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(io_error(path, source));
    }

    Ok(())
}

fn io_error(path: &Path, source: io::Error) -> DocumentError {
    DocumentError::Io {
        path: path.to_owned(),
        source,
    }
}

fn split_paragraphs(text: &str) -> Vec<String> {
    let mut paragraphs = Vec::new();
    let mut current = Vec::new();

    for line in text.lines() {
        if line.trim().is_empty() {
            flush_paragraph(&mut current, &mut paragraphs);
        } else {
            current.push(line.trim_end());
        }
    }

    flush_paragraph(&mut current, &mut paragraphs);
    paragraphs
}

fn flush_paragraph(current: &mut Vec<&str>, paragraphs: &mut Vec<String>) {
    if !current.is_empty() {
        paragraphs.push(current.join("\n"));
        current.clear();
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
                "First paragraph.\nStill first.",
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
        let source = write_source(&root, "book.pdf", "not really a PDF");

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
