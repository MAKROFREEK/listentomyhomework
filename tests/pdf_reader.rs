use std::path::{Path, PathBuf};

use listentomyhomework::app_data::AppData;
use listentomyhomework::document::Document;
use listentomyhomework::pdf::{PDFIUM_LIBRARY_ENV, PdfError};
use listentomyhomework::pdf_reader::{PdfReaderDocument, PdfReaderError};

fn fixture_named(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/pdf")
        .join(name)
}

fn open_pdf(name: &str) -> Option<PdfReaderDocument> {
    let app_data = AppData::from_root(std::env::temp_dir().join("ltmh-pdf-reader-tests"));
    match PdfReaderDocument::open(&fixture_named(name), &app_data) {
        Ok(document) => Some(document),
        Err(PdfReaderError::Pdf(PdfError::LibraryNotFound { searched })) => {
            eprintln!(
                "skipping PDF reader fixture test: library not found. Set \
                 {PDFIUM_LIBRARY_ENV} or run scripts/install-pdfium.sh; searched {searched:?}"
            );
            None
        }
        Err(error) => panic!("failed to open PDF fixture: {error}"),
    }
}

#[test]
fn a_text_pdf_becomes_speech_paragraphs_and_pages() {
    let Some(document) = open_pdf("simple.pdf") else {
        return;
    };

    assert_eq!(document.page_count(), 2);
    assert_eq!(document.paragraphs(), ["Hello, PDF. Second line."]);
    assert_eq!(document.pages()[0].paragraphs[0].paragraph, 0);
    assert!(document.pages()[1].paragraphs.is_empty());
}

#[test]
fn paragraph_sources_cover_the_normalized_speech_text() {
    let Some(document) = open_pdf("simple.pdf") else {
        return;
    };

    for (paragraph, text) in document.paragraphs().iter().enumerate() {
        let sources = document.paragraph_sources(paragraph).expect("sources");
        assert_eq!(sources.len(), text.chars().count(), "paragraph {paragraph}");
        assert!(sources.iter().any(Option::is_some));
    }
}

#[test]
fn columns_keep_their_reading_order() {
    let Some(document) = open_pdf("two-column.pdf") else {
        return;
    };

    let paragraphs = document.paragraphs();
    assert!(paragraphs[0].contains("Left"), "{paragraphs:?}");
    assert!(
        paragraphs.last().is_some_and(|text| text.contains("Right")),
        "{paragraphs:?}"
    );
}
