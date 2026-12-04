# 45: scanned and mixed PDF states

Type: task

**What to build:** Handle pages without extractable text and documents with no text at all.

**Blocked by:** 44 (PDF read-aloud slice)

**Status:** resolved

- [x] A scanned page renders its image with 'No text on this page'.
- [x] Text pages in a mixed document remain readable and speakable.
- [x] A document with zero text pages shows 'No text found'.
- [x] Cursor navigation skips non-text pages safely.

## Comments

Completed in `c57020d`, with the process-wide PDFium reuse fix in `cae7171`.

`pdf::PdfEngine::render_page` renders a page to `PdfPageImage { width, height,
rgba }` through PDFium's `PdfRenderConfig`. `ReaderPage.state` is now
`ReaderPageState::Text` or `Scanned { image: Option<PdfPageImage> }`, and
`PdfReaderDocument::from_engine` renders only scanned pages, at 2x the PDF point
width capped at 4096 px. A failed render leaves the image empty so the
placeholder still shows.

`pdf_text::has_text` separates a scanned page from a text page whose blocks were
all skipped. `PdfReaderDocument::has_text` drives the whole-document state, and
`first_text_page` reports the first cursor-capable page. Cursor navigation stays
paragraph-based, so scanned pages have no paragraph index to land on.

The app caches scanned-page textures by page index, paints the page image, and
puts a centered `No text on this page` band over it. When no page has text it
also shows `No text found` above the cards.

Fixtures `tests/fixtures/pdf/scanned.pdf` and `mixed.pdf` cover zero-text and
mixed documents. Automated tests pass: `cargo test` (182 library tests plus 6
PDF reader and 9 PDF engine integration tests), `cargo clippy --all-targets --
-D warnings`, `cargo build`, and `cargo build --release`.

`PdfiumEngine` now keeps one leaked, process-wide `Pdfium` and reuses it for
every later document. Before `cae7171`, opening `scanned.pdf` and then
`mixed.pdf` in one session failed with
`PdfiumLibraryBindingsAlreadyInitialized`. A regression test opens two PDFs in
sequence.

The user ran the release manual script and reported "Works as intended this
time": scanned and mixed documents open in one session, scanned pages show the
image and placeholder, text pages speak, and cursor navigation skips non-text
pages. Debug first-Play model loading is still synchronous and can freeze long
enough for the Wayland compositor to close the window; use a release build for
the manual PDF checks.
