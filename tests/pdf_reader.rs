use std::path::{Path, PathBuf};

use listentomyhomework::app_data::AppData;
use listentomyhomework::chapters::{Chapter, ChapterTarget};
use listentomyhomework::document::Document;
use listentomyhomework::pdf::{PDFIUM_LIBRARY_ENV, PdfError};
use listentomyhomework::pdf_reader::{PdfReaderDocument, PdfReaderError, display_page_width};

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

#[test]
fn an_outline_pdf_exposes_page_chapters_and_jumps_lazily() {
    let Some(mut document) = open_pdf("outline.pdf") else {
        return;
    };

    assert_eq!(
        document.chapters(),
        [
            Chapter {
                title: "Opening".to_owned(),
                depth: 0,
                target: ChapterTarget::PdfPage(0),
            },
            Chapter {
                title: "Section One".to_owned(),
                depth: 1,
                target: ChapterTarget::PdfPage(1),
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
fn a_second_pdf_reuses_the_process_pdfium_bindings() {
    let Some(first) = open_pdf("simple.pdf") else {
        return;
    };
    let Some(second) = open_pdf("mixed.pdf") else {
        return;
    };

    assert_eq!(first.page_count(), 2);
    assert_eq!(second.page_count(), 2);
    assert_eq!(second.paragraphs(), ["Text page."]);
}

#[test]
fn a_scanned_page_renders_its_image_and_keeps_its_place() {
    let Some(document) = open_pdf("mixed.pdf") else {
        return;
    };

    assert_eq!(document.page_count(), 2);
    assert!(document.has_text());
    assert_eq!(document.first_text_page(), Some(1));
    assert!(document.pages()[0].is_scanned());
    assert!(document.pages()[0].paragraphs.is_empty());
    assert!(document.pages()[1].is_text());
    assert_eq!(document.paragraphs(), ["Text page."]);

    // Page images are rendered on demand by the reading view.
    assert!(document.pages()[0].image().is_none());
    let image = document
        .render_page_image(0, display_page_width(document.pages()[0].width))
        .expect("rendered page image");
    assert!(image.width > 0);
    assert!(image.height > 0);
    assert_eq!(
        image.rgba.len(),
        image.width as usize * image.height as usize * 4
    );
    assert!(document.render_page_image(1, 64).is_some());
}

#[test]
fn a_fully_scanned_document_reports_no_text() {
    let Some(document) = open_pdf("scanned.pdf") else {
        return;
    };

    assert_eq!(document.page_count(), 1);
    assert!(!document.has_text());
    assert!(document.paragraphs().is_empty());
    assert!(document.pages()[0].is_scanned());
    assert!(document.pages()[0].image().is_none());
    assert!(
        document
            .render_page_image(0, display_page_width(document.pages()[0].width))
            .is_some()
    );
    assert_eq!(document.first_text_page(), None);
}
