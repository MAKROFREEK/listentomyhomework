# Manual: PDF engine seam

Ticket 38 checks the `PdfEngine` seam over a prebuilt PDFium binary.

## Install the pinned runtime

```
scripts/install-pdfium.sh
```

The script downloads `bblanchon/pdfium-binaries` tag `chromium/8125`
(PDFium 158.0.8125.0, BSD-3-Clause) for Linux x64 and writes
`target/pdfium/lib/libpdfium.so`. It verifies the tarball and library SHA-256
before installing.

The library is not committed. The app resolves it in this order:

1. `LISTENTOMYHOMEWORK_PDFIUM` (full path to the shared library)
2. `<app-data>/pdfium/libpdfium.so`
3. Beside the executable
4. `target/pdfium/lib/libpdfium.so` (development)
5. The system PDFium

## Check the fixture

```
cargo test --test pdf_engine -- --nocapture
```

Expected: 4 passing tests. The fixture is `tests/fixtures/pdf/simple.pdf`, a
two-page Helvetica PDF. The test must report:

- page count 2;
- page 1 text containing `Hello, PDF.` and a non-empty character list starting
  with `H`;
- page 2 text containing `Second page.`;
- a typed `PageOutOfBounds` error for page index 2.

When the library is absent the fixture tests print a skip line and return; the
default test run stays offline. Set `LISTENTOMYHOMEWORK_PDFIUM` to force a
specific library.

## Extraction contract

`PdfPage.text` is PDFium's page text. `PdfPage.chars` is one entry per mapped
character with tight bounds, baseline origin, scaled font size, and glyph
rotation, all in PDF points with the origin at the bottom-left of the page.
Unmapped characters may appear as replacement or private-use code points;
ticket 41's `pdf_text::is_unreadable` rejects pages that are mostly damaged,
and ticket 45 owns pages with no text. Reading order and paragraph
reconstruction stay in ticket 39, not in this seam.
