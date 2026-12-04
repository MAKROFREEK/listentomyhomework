use std::path::PathBuf;
use std::time::Instant;

use listentomyhomework::app_data::{AppData, content_hash};
use listentomyhomework::pdf::{PDFIUM_LIBRARY_ENV, PdfError};
use listentomyhomework::pdf_reader::{PdfReaderDocument, PdfReaderError};

const FIRST_PAGE_BUDGET: f64 = 1.5;

fn perf_document() -> Option<PathBuf> {
    let path = std::env::var_os("LISTENTOMYHOMEWORK_PDF_PERF_DOC")?;
    Some(PathBuf::from(path))
}

#[test]
#[ignore = "requires a 100 MB fixture and a release build; see .agents/docs/manual-pdf-first-page.md"]
fn a_large_pdf_shows_its_first_page_inside_the_budget() {
    let Some(path) = perf_document() else {
        eprintln!("skipping PDF first-page benchmark: set LISTENTOMYHOMEWORK_PDF_PERF_DOC");
        return;
    };
    let app_data = AppData::from_root(std::env::temp_dir().join("ltmh-pdf-first-page"));

    let started = Instant::now();
    // The app hashes the source before it loads the PDF; include that work.
    let bytes = std::fs::read(&path).expect("read fixture");
    let _hash = content_hash(&bytes);
    drop(bytes);
    let document = match PdfReaderDocument::open(&path, &app_data) {
        Ok(document) => document,
        Err(PdfReaderError::Pdf(PdfError::LibraryNotFound { searched })) => {
            eprintln!(
                "skipping PDF first-page benchmark: library not found. Set \
                 {PDFIUM_LIBRARY_ENV} or run scripts/install-pdfium.sh; searched {searched:?}"
            );
            return;
        }
        Err(error) => panic!("failed to open PDF: {error}"),
    };
    let elapsed = started.elapsed().as_secs_f64();

    let extracted = document
        .pages()
        .iter()
        .filter(|page| !page.is_pending())
        .count();
    println!(
        "first page ready in {:.3}s; {} of {} pages extracted at open",
        elapsed,
        extracted,
        document.page_count()
    );

    assert!(
        document.page_count() > extracted,
        "the whole document was parsed at open"
    );
    assert!(
        elapsed <= FIRST_PAGE_BUDGET,
        "first page took {elapsed:.3}s, budget is {FIRST_PAGE_BUDGET:.1}s"
    );
}
