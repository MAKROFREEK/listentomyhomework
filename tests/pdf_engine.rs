use std::path::{Path, PathBuf};

use listentomyhomework::app_data::AppData;
use listentomyhomework::pdf::{
    PDFIUM_LIBRARY_ENV, PdfEngine, PdfError, PdfOutlineEntry, PdfiumEngine,
};
use listentomyhomework::pdf_layout;
use listentomyhomework::pdf_text;

fn fixture() -> PathBuf {
    fixture_named("simple.pdf")
}

fn fixture_named(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/pdf")
        .join(name)
}

fn open_fixture() -> Option<PdfiumEngine> {
    open_pdf("simple.pdf")
}

fn open_pdf(name: &str) -> Option<PdfiumEngine> {
    let app_data = AppData::from_root(std::env::temp_dir().join("ltmh-pdf-engine-tests"));
    match PdfiumEngine::open(&fixture_named(name), &app_data) {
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
fn pdfium_generated_whitespace_is_not_returned_as_glyphs() {
    let Some(engine) = open_fixture() else {
        return;
    };

    let first = engine.page(0).expect("first page");
    assert!(
        first
            .chars
            .iter()
            .all(|character| !matches!(character.text, '\r' | '\n')),
        "generated line breaks leaked into page chars"
    );

    let lines = pdf_layout::lines(&first);
    let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(texts, vec!["Hello, PDF.", "Second line."]);
}

#[test]
fn pronunciation_fixture_keeps_was_and_j_words_whole() {
    let Some(engine) = open_pdf("pronunciation.pdf") else {
        return;
    };

    let page = engine.page(0).expect("first page");
    let paragraphs = pdf_text::document(&[page]).expect("text document");
    let text: String = paragraphs
        .iter()
        .map(|paragraph| paragraph.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    assert!(text.contains("It was clear."), "extracted {text:?}");
    assert!(
        text.contains("The janitor drank juice with justice."),
        "extracted {text:?}"
    );
    assert!(
        text.contains("Jump, judge, and magic."),
        "extracted {text:?}"
    );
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
    assert!(
        first
            .chars
            .iter()
            .all(|character| character.rotation_degrees.abs() < 1.0)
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
fn nested_pdf_outline_entries_report_titles_depths_and_pages() {
    let Some(engine) = open_pdf("outline.pdf") else {
        return;
    };

    assert_eq!(
        engine.outline(),
        [
            PdfOutlineEntry {
                title: "Opening".to_owned(),
                depth: 0,
                page_index: 0,
            },
            PdfOutlineEntry {
                title: "Section One".to_owned(),
                depth: 1,
                page_index: 1,
            },
            PdfOutlineEntry {
                title: "Closing".to_owned(),
                depth: 0,
                page_index: 2,
            },
        ]
    );
}

#[test]
fn a_later_library_path_reuses_the_initial_bindings() {
    let Some(_engine) = open_fixture() else {
        return;
    };
    let missing = PathBuf::from("/nonexistent/libpdfium.so");

    let reopened = PdfiumEngine::open_with_library(&fixture(), &missing)
        .expect("later library paths reuse the process bindings");

    assert_eq!(reopened.page_count(), 2);
}

#[test]
fn tagged_pdf_uses_structure_tree_order() {
    let Some(engine) = open_pdf("tagged-structure.pdf") else {
        return;
    };

    let page = engine.page(0).expect("tagged page");
    let order = page
        .structure_order
        .as_ref()
        .expect("tagged page should expose structure order");
    assert_eq!(order.len(), page.chars.len());

    let lines = pdf_layout::lines(&page);
    assert_eq!(
        lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>(),
        ["Second paragraph.", "First paragraph."]
    );
}

#[test]
fn untagged_pdf_has_no_structure_order() {
    let Some(engine) = open_fixture() else {
        return;
    };

    let page = engine.page(0).expect("first page");
    assert!(page.structure_order.is_none());
    assert_eq!(
        pdf_layout::lines(&page)
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>(),
        ["Hello, PDF.", "Second line."]
    );
}

#[test]
fn malformed_structure_tree_falls_back_to_geometry() {
    let Some(engine) = open_pdf("malformed-structure.pdf") else {
        return;
    };

    let page = engine.page(0).expect("malformed tagged page");
    assert!(page.structure_order.is_none());
    assert_eq!(
        pdf_layout::lines(&page)
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>(),
        ["First paragraph.", "Second paragraph."]
    );
}

#[test]
fn a_scanned_page_renders_to_rgba_pixels() {
    let Some(engine) = open_pdf("scanned.pdf") else {
        return;
    };

    let image = engine.render_page(0, 200).expect("rendered page");

    assert_eq!(image.width, 200);
    assert!(image.height > 0);
    assert_eq!(
        image.rgba.len(),
        image.width as usize * image.height as usize * 4
    );
    assert!(
        image
            .rgba
            .chunks(4)
            .any(|pixel| pixel[1] > pixel[0] && pixel[1] > pixel[2]),
        "expected the green page rectangle in the rendering"
    );
}

#[test]
fn rendering_an_out_of_bounds_page_is_a_typed_error() {
    let Some(engine) = open_fixture() else {
        return;
    };

    let error = engine
        .render_page(2, 200)
        .expect_err("out-of-bounds page image");

    assert!(matches!(
        error,
        PdfError::PageOutOfBounds {
            index: 2,
            page_count: 2
        }
    ));
}
