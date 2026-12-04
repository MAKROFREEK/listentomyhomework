# Manual: PDF geometric reconstruction

Ticket 39 reconstructs PDF lines and paragraphs from `PdfChar` boxes and puts
multi-column pages in column order.

## Check the fixtures

```
cargo test --lib pdf_layout
```

Expected: 9 passing tests. No PDFium library is needed; the fixtures store the
extracted characters as JSON so the geometry rules are tested offline.

## Golden fixtures

`tests/fixtures/pdf_layout/` holds one `.chars.json` and one `.expected.json`
per fixture. The character dumps come from the checked-in PDFs in
`tests/fixtures/pdf/`:

| Fixture | What it pins |
|---|---|
| `simple` | Two lines at one baseline each stay one paragraph |
| `paragraphs` | First-line indent and a large vertical gap split paragraphs |
| `headings` | A larger font starts a new paragraph |
| `two-column` | Left column is read fully before the right column |
| `two-column-heading` | A full-width heading is read before both columns |

Regenerate a dump after changing the PDF or the pinned PDFium version:

```
cargo run --example dump_pdf_layout -- tests/fixtures/pdf/<name>.pdf \
  > tests/fixtures/pdf_layout/<name>.chars.json
```

Expected files are hand-reviewed, not generated from the implementation.

## Rules

- Characters cluster by baseline within `0.3 * font size` and by horizontal
  continuity within `2.5 * font size + 2` points. The horizontal limit keeps
  the two columns on a shared baseline in separate lines.
- A line inserts a space when the gap between characters exceeds
  `0.18 * font size` and neither character is already whitespace.
- Columns come from horizontal gaps in the merged line extents. Wide
  full-width lines are excluded from gutter detection; a line spanning more
  than one detected column is tagged `spans_columns`.
- Reading order is spanning lines above the columns, then each column
  top-to-bottom and left-to-right, then any remaining spanning lines.
- A paragraph starts on a column change, a spanning-line change, a font-size
  change over 15%, a baseline gap over `1.9 * font size`, or a first-line
  indent over `0.75 * font size` when the previous line is not indented.
- `PdfParagraph.lines` keeps the source lines. `pdf_text::normalize` rebuilds
  speech text from them, and `pdf_text::document` stitches across page breaks.
  `PdfParagraph.verse` marks short, left-aligned stanzas separated by a stanza
  gap; see `.agents/docs/manual-pdf-verse.md`.
