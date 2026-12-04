# 40: tagged-PDF structure order

Type: task

**What to build:** Prefer the PDF structure tree for reading order when it is present.

**Blocked by:** 38 (PDF engine seam and PDFium integration)

**Status:** resolved

- [x] A tagged fixture reads in structure-tree order.
- [x] Documents without tags fall back to geometric order.
- [x] Malformed structure trees fall back without crashing.

## Comments

Completed in `6403ce8`.

`PdfPage` now carries `structure_order: Option<Vec<usize>>`, the indices into
`chars` in structure-tree order. `pdf_layout::lines` turns that order into a
rank per character, clusters lines by baseline as before, then sorts the lines
by their lowest structure rank. When the page has no usable order the existing
geometric sort runs unchanged.

`PdfiumEngine` opens a second low-level document handle from the same path
because `pdfium-render` does not expose the page handle owned by its
`PdfDocument`. The walk collects marked-content IDs from the structure tree,
reads each text object's marked-content ID, and groups characters in tree
order. Untagged characters keep their extraction order after the tagged ones.

Tagged `PdfStructureTree` access is still absent from `pdfium-render` 0.9.6,
so the walk uses the pinned PDFium bindings directly. Depth is capped at 64 to
stop malformed or cyclic trees.

Fixtures:

- `tests/fixtures/pdf/tagged-structure.pdf` has two tagged paragraphs whose
  structure order is opposite to the geometric order.
- `tests/fixtures/pdf/malformed-structure.pdf` has a structure tree whose
  marked-content ID is out of range.
- `tests/fixtures/pdf_layout/tagged.chars.json` pins the tagged page's
  characters and structure order for the offline geometry test.

Tests cover the tagged order, the untagged fallback, the malformed fallback,
and an invalid structure order in `pdf_layout`. `cargo test`,
`cargo clippy --all-targets -- -D warnings`, and `cargo build` are clean.
