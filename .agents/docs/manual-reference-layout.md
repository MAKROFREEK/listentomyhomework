# Manual check: reference reader layout (ticket 64)

Run the release build. Do not use the debug build for PDF playback: model
loading is synchronous in debug and can freeze long enough for the compositor to
close the window.

```bash
cargo build --release
scripts/install-pdfium.sh                 # or point at an existing PDFium
LISTENTOMYHOMEWORK_PDFIUM="$PWD/target/pdfium/lib/libpdfium.so" \
  ./target/release/listentomyhomework
```

Open documents with **☰ > Open**:

- TXT/Markdown: `tests/fixtures/chapters/rich.md`
- EPUB: `tests/fixtures/epub/rich.epub`
- PDF: `tests/fixtures/pdf/paragraphs.pdf`

Do not request or take remote control of the machine. Screenshots are allowed
only of the app window; crop to that window and do not capture the desktop.

## Window sizes

Record the visible result at three sizes. Resize by dragging the window edge or
use the compositor's resize shortcut.

| Size | Width × height | Page card width / window width | Result |
|---|---|---|---|
| Default | 1100 × 800 | | |
| Large | 1600 × 1000 | | |
| Narrow | 800 × 700 | | |

At each size check:

- [ ] Dark surround fills the window behind one centred page card.
- [ ] The card is about 72–80% of the window width and the text measure stays
      comfortable; lines do not run edge to edge.
- [ ] The top bar is one row with the three-line burger on the left. It does not
      repeat the app name or the document title.
- [ ] The native window title shows the open document name.
- [ ] The bottom transport bar is fixed and does not cover text.
- [ ] Previous, Play/Pause, and Next are icons centred on the window.
- [ ] Elapsed and total time are monospace and sit beside the seek track.
- [ ] The seek track has a draggable thumb; dragging jumps playback.
- [ ] The speaker icon sits left of the volume slider. At zero volume it shows a
      muted speaker (cross); above zero it shows sound waves.
- [ ] The page card scrolls under the fixed top and bottom bars.

## Menu and Recents

- [ ] The burger opens a dropdown, not a floating `Menu` window.
- [ ] Open, Recents, Settings, About, and Exit appear in that dropdown.
- [ ] Recents opens inside the same dropdown surface as a nested menu. No
      separate Recents window appears.
- [ ] Reading shortcuts still work after closing the menu.

## Reader typography and chrome

For the Markdown and EPUB fixtures:

- [ ] Body text uses a serif face with generous line height, left aligned.
- [ ] A running chapter/title header sits above the body with a hairline rule.
- [ ] A hairline rule closes the page area at the bottom.
- [ ] Heading lines are visibly heavier than body text (ticket 65's visual
      heading half; the bundled serif bold face supplies the weight).

For the PDF fixture:

- [ ] The page shows `Page 1` above a hairline rule.
- [ ] The page counter reads `1 / 1` at the bottom left.
- [ ] The counter is absent for TXT, Markdown, and EPUB.
- [ ] A multi-page PDF shows `page_N` between hairline rules at a page break.
      Use a multi-page PDF such as `tests/fixtures/pdf/two-column.pdf` to check.

## Highlights

1. Start playback with **space** or the play icon.
2. Let the spoken paragraph and word reach the body.
3. Pause with **space**.

- [ ] The paragraph highlight is a light grey band (`#cccccc`) covering the text
      column, not the full page width.
- [ ] The spoken word is a filled box (`#a8bdde`) inside that band.
- [ ] The browse cursor remains visually distinct from both highlight layers.
- [ ] In a dark theme the page is dark with readable light text; the surround
      and chrome stay dark.

Toggle the theme with the configured Theme key (`t` by default) and repeat the
highlight check in both themes.

## Transport and voice

- [ ] The transport bar has no voice control.
- [ ] Settings > Playback lists `Default`, the single voices, and the custom
      blend field; the selected voice appears on its `Active:` line.
- [ ] The default blend choice reads exactly `Default`.
- [ ] A single voice choice shows that voice name.
- [ ] The custom blend field still accepts typing on the first click.
- [ ] The seek track spans the transport width above the icons; elapsed and
      total time sit centred above it.
- [ ] The track and thumb do not overlap the transport icons, speaker, or
      volume slider.
- [ ] Hovering the track shows the time at the pointer in a tooltip.
- [ ] Play/Pause changes icon while playing and paused.
- [ ] Previous/Next move one paragraph and stop at the document edges.

## Result

Record:

- binary build (`release`), date, compositor, and display scale;
- each window size and the recorded checklist result;
- screenshots cropped to the app window for the default size, dark theme, PDF
  page counter, menu with Recents, and muted volume;
- any mismatch between the reference image and the rendered result.

Do not mark this ticket resolved until the results above are recorded here and
the user confirms the visual match.

## Result — 2026-12-05

**PASS.** The user ran the manual checks and reported all results passing.

Recorded sizes and themes:

| Size | Width × height | Result |
|---|---|---|
| Default | 1100 × 800 | PASS |
| Large | 1600 × 1000 | PASS |
| Narrow | 800 × 700 | PASS |

- Light page theme: PASS.
- Dark page theme via `t`: PASS.
- PDF counter: `1 / 1` bottom left: PASS.
- Volume at zero: muted speaker: PASS.
- Menu Recents inside the dropdown: PASS.
- Reference fixtures checked: `tests/fixtures/chapters/rich.md`,
  `tests/fixtures/epub/rich.epub`, `tests/fixtures/pdf/paragraphs.pdf`.

No mismatch reported. Screenshots were not attached to this report; the visual
match was confirmed directly by the user.

