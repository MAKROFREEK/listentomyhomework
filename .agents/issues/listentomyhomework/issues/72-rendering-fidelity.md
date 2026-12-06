# 72: zoom, PDF fidelity, and dark-theme highlights

Type: task

**What to build:** Fix content zoom, make PDF pages render like the source PDF, replace per-glyph outline boxes with clean highlight bands, and make highlights readable on dark pages.

**Related:** 39 (PDF geometry), 45 (scanned PDFs), 64 (page card and highlights).

**Status:** claimed

![Zoom scales the whole UI instead of the content](72-zoom-ui.png)

![PDF text outlines and highlight boxes look like glyph fragments](72-pdf-outline-glyphs.png)

![Dark page with washed-out highlight colours](72-dark-highlights.png)

## Content-only zoom

- Zoom changes the reading content only: text size, text reflow, and PDF page width.
- The top bar, transport bar, menus, Settings, Search strip, and Contents sidebar never scale.
- Prevent egui's global UI zoom from firing. Ctrl+wheel and zoom keys map to the reading view's own `ReadingState::zoom`.
- Clamp zoom to 50–250%.
- Keep the page card centred and the text measure comfortable at every zoom.
- A zoom change must not push the transport controls off-screen or shrink the window content area.

## PDF rendering fidelity

- Render every PDF page through PDFium for display, not only scanned pages.
- Draw PDF text with its original font metrics and line positions from the PDFium raster.
- Overlay an invisible text layer built from `PdfCharSource` boxes for click-to-play, drag selection, word highlights, and browse cursor.
- Do not re-render PDF prose with Liberation Serif over PDF geometry. The serif reader font remains for TXT, Markdown, and EPUB.
- Render only visible pages at display resolution, cache textures by page index, and clear the cache when a new document opens.
- Preserve the ticket 46 first-page budget: do not rasterize every page at open.

## Highlight geometry

- Paragraph highlight is one clean rounded band per line run, covering the paragraph's text extent, not separate outlines around every glyph.
- Word highlight is one filled rounded box over the source-character union for the word, split only when the word wraps.
- The browse cursor stays a distinct outline and must not look like the highlight boxes.
- Selection and search highlights use the same clean line-band geometry.
- No tiny orphan boxes, no per-character outlines, no "heiroglyphic" clusters.

## Dark-theme highlights

- One stored colour set; render it theme-aware.
- Light page: paragraph `#cccccc`, word `#a8bdde`, cursor `#71a5f8`, opacity `1.0`.
- Dark page: derive darker translucent equivalents from the same base colours so text stays readable and highlights do not become pale blocks.
- Custom user colours remain custom but are composited against the active page background; do not silently rewrite the saved values.
- Browse cursor, word, and paragraph layers keep distinct contrast in both themes.

## Acceptance criteria

- [ ] Zoom affects content only; chrome and transport stay fixed at 50%, 100%, and 250%.
- [ ] Ctrl+wheel does not blow up the whole application UI.
- [ ] PDF pages display with the source font shapes, spacing, and line positions.
- [ ] PDF click, drag selection, and word highlights still map through source boxes.
- [ ] PDF highlights paint as clean line/word bands with no per-glyph outline artefacts.
- [ ] Light and dark themes keep text readable under every highlight layer.
- [ ] Custom highlight colours still persist and render with theme-aware compositing.
- [ ] Only visible PDF pages rasterize; first-page latency stays inside the ticket 46 budget.
- [ ] Manual script records zoom at three levels, both themes, a text PDF, a scanned page, and a mixed PDF.

## Comments

Implementation is `727ddb7`.

- egui global keyboard zoom is disabled; Ctrl+wheel and the zoom actions use
  `ReadingState::zoom` (clamped 50–250%) so chrome, transport, Settings, Search,
  and Contents keep their size.
- Every PDF page is rasterized through PDFium on demand for visible pages only,
  cached as a texture keyed by page index and cleared when the document or
  display width changes. The reconstructed text stays as an invisible source-box
  layer for click, selection, and word highlighting.
- PDF paragraph highlights are one band per line; word, selection, and search
  highlights union source boxes into per-line rounded bands instead of
  per-glyph boxes.
- Highlight colours are composited through `color32_for_page`: light pages keep
  the stored palette, dark pages darken the same hue without rewriting the saved
  values.

Automated checks pass: `cargo test`, `cargo clippy --all-targets -- -D warnings`,
`cargo build`, and `cargo build --release`. The 100 MB first-page benchmark is
0.430 s with 2 of 120 pages extracted at open, inside the ticket 46 budget.
Manual script: `.agents/docs/manual-rendering-fidelity.md`. Awaiting the user's
manual pass.

First manual pass on `727ddb7`: TXT, EPUB, and Markdown passed, but PDF failed
because opaque highlight fills covered the PDFium raster text. `c971f13`
composites PDF paragraph bands at 20% of the stored opacity and word bands at
40%, leaving the stored colours and opacity unchanged. The browse cursor keeps
one outline per source line. Awaiting the user's PDF re-check.
