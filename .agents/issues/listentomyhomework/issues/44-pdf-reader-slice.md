# 44: PDF read-aloud slice

Type: task

**What to build:** Open a text PDF, render it, speak it, and highlight the spoken word.

**Blocked by:** 28 (playback paragraph and word highlights), 39 (geometric reconstruction and column order), 41 (PDF text normalization), 42 (skip headers, footers, footnotes, and figures), 43 (PDF verse and poetry detection)

**Status:** resolved

- [x] A text PDF opens, scrolls, and renders its text.
- [x] Playback speaks paragraphs with paragraph and word highlights.
- [x] Click-to-seek works against PDF text positions.
- [x] A manual script covers a 100 MB fixture.

## Comments

Completed in `e9ee854`.

`pdf_reader::PdfReaderDocument` wraps `PdfEngine` and `pdf_text::document`.
It keeps normalized speech paragraphs plus `ReaderPage` values. Each
`PageParagraph` holds the paragraph's source lines on that page, so a
paragraph stitched across a page break appears on both pages.

`PdfLine` now carries `page_index` and `text_sources`; `PdfParagraph` carries
`char_sources`, one PDF character box for every normalised speech character.
`pdf_text` assigns page indices after skip filtering and rebuilds the source
map through ligature expansion, quote/dash normalisation, verse newlines,
de-hyphenation, and page-break stitching.

`Document::pdf_view` exposes the reader model without leaking PDFium. The
app's `pdf_reading_view` draws white page cards at PDF page scale, virtualises
by page, paints paragraph highlights over source lines, word highlights over
the spoken characters' boxes, and draws a distinct browse outline.
`PdfReaderDocument::target_at` maps a click in PDF page coordinates through
the source boxes to a paragraph and word; clicks on whitespace fall back to
the paragraph start.

Tests cover page grouping, stitched paragraphs on both pages, source maps
through ligatures, click-to-word mapping, golden PDFium fixtures, and column
order. `cargo test` (178 library tests plus the PDFium fixture and reader
integration tests), `cargo clippy --all-targets -- -D warnings`, and
`cargo build` are clean. See `.agents/docs/manual-pdf-reader.md`.

`scripts/make-pdf-perf-doc.sh` builds a deterministic synthetic 100 MB PDF
with 120 ordinary text pages and an unreferenced padding stream. Opening it
parses every page synchronously: the debug-build measurement was 276 s. That
is expected debt for ticket 46, which owns lazy extraction and the 1.5 s
first-page budget; do not record it as a pass for ticket 46.

