# 38: PDF engine seam and PDFium integration

Type: task

**What to build:** Load PDFs through a `PdfEngine` seam that exposes page count, page text, and character boxes.

**Blocked by:** 16 (Document seam with TXT and Markdown loading)

**Status:** resolved

- [x] A text PDF reports its page count.
- [x] Page text and character boxes are available for each page.
- [x] The prebuilt PDFium binary loads on Linux.
- [x] Fixture tests cover a simple text PDF.

## Comments

Completed in `bca6f21`.

`pdf::PdfEngine` exposes `page_count` and `page(index) -> PdfPage`. A
`PdfPage` carries PDFium's text, page size, and one `PdfChar` per mapped
character with tight bounds, baseline origin, and scaled font size in PDF
points. `pdf::PdfiumEngine` binds a prebuilt PDFium 158.0.8125.0 library.

The library is not committed. `scripts/install-pdfium.sh` downloads
`bblanchon/pdfium-binaries` tag `chromium/8125`, verifies the pinned tarball
and library SHA-256, and installs under `target/pdfium/lib` for tests. Runtime
resolution tries `LISTENTOMYHOMEWORK_PDFIUM`, `<app-data>/pdfium`, the
executable directory, the development install, then the system library.
Fixture tests skip with a printed reason when no library is available, so the
default test run stays offline. See `.agents/docs/manual-pdf-engine.md`.

`tests/pdf_engine.rs` opens a checked-in two-page Helvetica fixture and checks
page count, page text, character boxes, page size, and the typed
out-of-bounds error. `document::load` still rejects PDF; ticket 39 owns
geometric reconstruction and the `Document` handoff. Runtime digest
verification and packaging belong to the asset manifest work in ticket 62.
