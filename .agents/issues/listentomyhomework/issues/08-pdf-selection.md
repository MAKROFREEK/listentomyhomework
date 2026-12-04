# 08: PDF drag selection and copy

Type: prototype

**What to build:** Prove that drag selection over PDFium character boxes can produce correct copied text in an egui reader.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] A prototype selects across lines using character boxes on a fixture page.
- [x] The copied text matches the source page text.
- [x] Limitations for multi-column and rotated text are recorded.
- [x] The result is recorded under `## Answer` in this ticket.

## Answer

Use the existing **PDFium character boxes plus our reconstructed reading order**
as the selection source of truth. Do not use PDFium's text-page selection APIs
for the copied text.

Selection model for ticket 51:

1. Flatten every selectable position in `PdfReaderDocument` order: page, page
   paragraph, line, then text index. Only positions backed by a source
   `PdfChar` are hit-test targets.
2. Map both pointer points to the nearest source box on their page. Compare
   their global order and swap if the drag went backwards.
3. Copy the inclusive range line by line from `PdfLine.text`, using
   `PdfLine.text_sources` to keep inserted spaces and to find the source box
   for each copied character. Join visual lines with `\n` and paragraph
   changes with `\n\n`.
4. Paint selection by drawing each selected source box or line span, the same
   way word highlights already use `PdfCharSource`.

This keeps copied text aligned with the reading order, skip rules, paragraph
normalisation, and column handling that the reader already uses.

### Prototype result

Captured on branch `prototype/08-pdf-selection` in `cdfe5b6`. The throwaway
example is `examples/pdf_selection_spike.rs`.

```text
LISTENTOMYHOMEWORK_PDFIUM="$PWD/target/pdfium/lib/libpdfium.so" \
  cargo run --example pdf_selection_spike -- tests/fixtures/pdf/paragraphs.pdf
```

Results:

- `paragraphs.pdf`: 3/3 page-local paragraphs copied exactly; partial mid-line
  selection produced `"Indented"`.
- `two-column.pdf`: 4/4 paragraphs copied exactly in column order; partial
  selection produced `"Left par"`.
- `simple.pdf`, `headings.pdf`, `tagged-structure.pdf`: all self-checks passed.

### Limitations

- Copy preserves visual line breaks and hyphens. It does not apply
  `pdf_text` de-hyphenation, so a copy across a hyphenated line break can differ
  from the normalised speech text.
- Hit testing snaps to the nearest character-box centre. Overlapping boxes,
  tight gaps, and pointer positions outside the text need a tie-break and a
  tolerance in the real implementation.
- Rotated text is already removed by `pdf_skip`, so it cannot be selected.
  Scanned pages have no text layer and cannot be selected.
- Multi-column order inherits the paragraph heuristics. It passes the
  two-column fixture, but unusual layouts can still cluster differently from
  the visual expectation.
- Cross-page drag needs viewport auto-scroll and a page hit-test in the app;
  the prototype proves the range model but not the full pointer flow.
- Ligatures and combining marks inherit `PdfChar.text` semantics. Characters
  with no Unicode mapping may be dropped from the copy.
- Clipboard integration, `Ctrl+C`, `Esc`, and keyboard selection belong to
  ticket 51. Selection must not change playback.

## Comments

The prototype only uses public reader seams: `PdfReaderDocument::pages()`,
`PageParagraph::lines`, `PdfLine.text`, `PdfLine.text_sources`,
`PdfLine.chars`, and `PdfParagraph.char_sources`. The example is not merged to
`master`.
