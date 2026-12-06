# Manual: zoom, PDF fidelity, and dark highlights

Ticket 72 makes zoom change only the reading content, renders every PDF page
through PDFium, paints clean highlight bands, and derives readable highlight
colours on dark pages.

## Setup

```sh
cargo build --release
LISTENTOMYHOMEWORK_PDFIUM="$PWD/target/pdfium/lib/libpdfium.so" \
  cargo run --release
```

Fixtures:

- `tests/fixtures/manual-reading.txt`
- a text PDF with visible source fonts
- `tests/fixtures/pdf/scanned.pdf`
- `tests/fixtures/pdf/mixed.pdf`

## Content-only zoom

1. At 100%, note the top bar, transport bar, and Settings window size.
2. Press `+` twice, then `-` twice, then Ctrl+wheel up and down over the page.
   - Text size and reflow change; PDF page width changes.
   - The chrome, transport bar, menus, Settings, Search strip, and Contents
     sidebar stay the same size.
   - Zoom stops at 50% and 250%.
3. Open Settings and keep it open while zooming.
   - Settings does not scale; the transport controls stay on screen.

## PDF fidelity and text layer

1. Open the text PDF.
   - Pages show the source font shapes, spacing, and line positions, not
     Liberation Serif reflowed over the geometry.
2. Click a word; press `space`.
   - Playback starts at that paragraph.
3. Drag-select across a line and press Ctrl+C.
   - The copied text matches the PDF line order.
4. Scroll away and back; the page image does not flicker or reparse.
5. Open `scanned.pdf`.
   - The scanned page renders with `No text on this page`.
6. Open `mixed.pdf`.
   - The scanned page renders; the following text page still speaks, selects,
     and highlights.

## Highlight bands and themes

1. Start playback in the text document.
   - The paragraph highlight is one clean rounded band per line.
   - The word highlight is one filled box over the word, split only when it
     wraps. No per-glyph fragment outlines appear.
   - In a PDF, the paragraph band is very light and the word band is stronger,
     so the PDFium raster text stays readable under both. The browse cursor
     keeps one outline per source line.
2. Press `t` to switch to the dark page.
   - Paragraph, word, and cursor highlights stay distinct and the text stays
     readable.
3. Change custom highlight colours in Settings > Highlights, return to the dark
   page, and relaunch.
   - The custom colours persist and are composited theme-aware.

## Pass criteria

- Zoom affects content only and never the chrome or transport.
- Ctrl+wheel does not scale the whole application UI.
- PDF pages match the source rendering and keep click, selection, and word
  highlight mapping.
- Highlights are clean line/word bands in both themes.
- Only visible PDF pages rasterize; the first page still appears promptly.

## Result

First pass on `727ddb7`: TXT, EPUB, and Markdown passed; PDF failed because
opaque highlight fills covered the raster text. PDF compositing now uses 20% of
the stored opacity for paragraph bands and 40% for word bands. Re-check the PDF
sections on the final build. Do not mark it passed without the user's report.
