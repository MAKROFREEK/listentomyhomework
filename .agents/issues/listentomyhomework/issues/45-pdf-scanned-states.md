# 45: scanned and mixed PDF states

Type: task

**What to build:** Handle pages without extractable text and documents with no text at all.

**Blocked by:** 44 (PDF read-aloud slice)

**Status:** ready-for-human

- [ ] A scanned page renders its image with 'No text on this page'.
- [ ] Text pages in a mixed document remain readable and speakable.
- [ ] A document with zero text pages shows 'No text found'.
- [ ] Cursor navigation skips non-text pages safely.

## Comments

Implemented in `c57020d`; the visible check still needs the user.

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
mixed documents. Automated tests pass: `cargo test` (182 library tests plus 5
PDF reader and 9 PDF engine integration tests), `cargo clippy --all-targets --
-D warnings`, and `cargo build`.

The GUI result is not reported as passed. Run
`.agents/docs/manual-pdf-scanned.md` and record the results before resolving
this ticket.
