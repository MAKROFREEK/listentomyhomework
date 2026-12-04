# 39: geometric reconstruction and column order

Type: task

**What to build:** Reconstruct lines and paragraphs from character boxes and read multi-column pages in column order.

**Blocked by:** 38 (PDF engine seam and PDFium integration)

**Status:** resolved

- [x] Characters cluster into lines by baseline.
- [x] Lines cluster into paragraphs by indent, gap, and font size.
- [x] Two-column pages read each column fully before the next.
- [x] Golden fixtures pin line and paragraph output.

## Comments

Completed in `d1962bb`.

`pdf_layout::lines` clusters `PdfChar` boxes by baseline and horizontal
continuity, then returns them in geometric reading order. `pdf_layout::paragraphs`
groups those lines by column, spanning-line status, vertical gap, first-line
indent, and font size. `PdfParagraph` keeps its `PdfLine` values so ticket 41
can normalise and stitch text and ticket 43 can preserve verse lines.

Column detection uses horizontal gutters in the merged narrow-line extents.
Full-width lines are excluded from gutter detection; a line crossing more than
one detected column is tagged `spans_columns`. Reading order is spanning lines
above the columns, then each column top-to-bottom and left-to-right, then any
remaining spanning lines.

Golden fixtures in `tests/fixtures/pdf_layout/` cover a simple page, indented
and gapped paragraphs, a font-size heading, a two-column page, and a two-column
page with a full-width heading. Each `.chars.json` is a checked-in PDFium
character dump from the matching PDF in `tests/fixtures/pdf/`; expected lines,
columns, and paragraphs are reviewed by hand. `examples/dump_pdf_layout.rs`
regenerates a character dump after a fixture or PDFium version change.

The reconstruction is page-local and heuristic. Normalisation, dehyphenation,
page-break stitching, skip blocks, and verse detection remain in tickets
41–43. See `.agents/docs/manual-pdf-geometry.md`.
