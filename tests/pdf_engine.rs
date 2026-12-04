use std::path::{Path, PathBuf};

use listentomyhomework::app_data::AppData;
use listentomyhomework::pdf::{PDFIUM_LIBRARY_ENV, PdfEngine, PdfError, PdfiumEngine};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pdf/simple.pdf")
}

fn open_fixture() -> Option<PdfiumEngine> {
    let app_data = AppData::from_root(std::env::temp_dir().join("ltmh-pdf-engine-tests"));
    match PdfiumEngine::open(&fixture(), &app_data) {
        Ok(engine) => Some(engine),
        Err(PdfError::LibraryNotFound { searched }) => {
            eprintln!(
                "skipping PDFium fixture test: library not found. Set {PDFIUM_LIBRARY_ENV} \
                 or run scripts/install-pdfium.sh; searched {searched:?}"
            );
            None
        }
        Err(error) => panic!("failed to open PDF fixture: {error}"),
    }
}

#[test]
fn text_pdf_reports_page_count() {
    let Some(engine) = open_fixture() else {
        return;
    };

    assert_eq!(engine.page_count(), 2);
}

#[test]
fn page_text_and_character_boxes_are_available() {
    let Some(engine) = open_fixture() else {
        return;
    };

    let first = engine.page(0).expect("first page");
    assert_eq!(first.width, 612.0);
    assert_eq!(first.height, 792.0);
    assert!(
        first.text.contains("Hello, PDF."),
        "unexpected page text: {:?}",
        first.text
    );
    assert!(!first.chars.is_empty());
    assert_eq!(first.chars[0].text, 'H');
    assert!(
        first
            .chars
            .iter()
            .all(|character| character.font_size > 0.0)
    );
    assert!(
        first
            .chars
            .iter()
            .any(|character| character.bounds.width() > 0.0)
    );

    let second = engine.page(1).expect("second page");
    assert!(
        second.text.contains("Second page."),
        "unexpected page text: {:?}",
        second.text
    );
    assert_eq!(second.chars[0].text, 'S');
}

#[test]
fn page_index_out_of_bounds_is_a_typed_error() {
    let Some(engine) = open_fixture() else {
        return;
    };

    let error = engine.page(2).expect_err("out-of-bounds page");

    assert!(matches!(
        error,
        PdfError::PageOutOfBounds {
            index: 2,
            page_count: 2
        }
    ));
}

#[test]
fn explicit_library_path_reports_a_load_error() {
    let missing = PathBuf::from("/nonexistent/libpdfium.so");

    let Err(error) = PdfiumEngine::open_with_library(&fixture(), &missing) else {
        panic!("missing library should fail");
    };

    assert!(matches!(error, PdfError::Library { .. }));
}
