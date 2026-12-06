# Manual: chrome, transport, and search strip (ticket 69)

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
- PDF: `tests/fixtures/pdf/paragraphs.pdf`

Do not request or take remote control of the machine. Screenshots are allowed
only of the app window; crop to that window and do not capture the desktop.

## Window sizes

Record the visible result at three sizes.

| Size | Width × height | Result |
|---|---|---|
| Default | 1100 × 800 | |
| Large | 1600 × 1000 | |
| Narrow | 800 × 700 | |
| Extra narrow | 560 × 700 | |

At each size check:

- [ ] The transport bar contains previous, play/pause, next, the seek track,
      elapsed/total time, and the speaker plus volume slider.
- [ ] No `Voice` button appears in the transport bar.
- [ ] The seek track is a thin full-width bar near the top of the transport
      area, above the transport icons.
- [ ] Elapsed and total time sit above the track, centred in the window.
- [ ] The track and thumb do not overlap the transport icons, speaker, or
      volume slider, including at 560 px wide.
- [ ] Hovering the track shows the time at that position in a tooltip near the
      pointer, like a video player.
- [ ] Dragging the thumb seeks; clicking the track seeks.
- [ ] The page card still scrolls under the fixed top and bottom bars.

## Menu

- [ ] The burger menu has Open, Recents, Reading, Settings, About, and Exit at
      the top level.
- [ ] Reading contains Previous chapter, Next chapter, Contents, Search, and
      Bookmarks.
- [ ] Reading no longer contains Keybindings or Help.
- [ ] Recents still opens inside the same dropdown surface.
- [ ] Keybindings and Help are still present as tabs inside Settings.
- [ ] Reading shortcuts work after closing the menu.

## Voice in Settings

- [ ] Settings > Playback lists `Default`, the eight single voices, and the
      custom blend field.
- [ ] Choosing a voice there updates the `Active:` line.
- [ ] No second voice menu or floating voice window exists.
- [ ] The custom blend field accepts typing on the first click.

## Search strip

Use the Markdown fixture, then the PDF fixture.

1. Press `/`.
   - A fixed strip opens at the bottom-left, just above the transport bar.
   - It is not a floating window with a title bar.
   - The page card does not move.
   - The query field is focused.
2. Type `two`.
   - Every match is highlighted; the strip reports the match count.
   - Typing does not move the reader cursor or trigger reading shortcuts.
3. Press `Enter` or click **Next**.
   - The active match moves forward and the view scrolls to it.
4. Click **Previous**.
   - The active match moves backward.
5. Press `Escape` or click the close button.
   - The strip closes; highlights stay visible.
6. Press `n` and `N`.
   - Match navigation works after the query field loses focus.
7. Open `paragraphs.pdf` and press `/`.
   - The PDF page counter stays visible at the bottom left while the strip is
     open.
8. Toggle the theme with `t`.
   - The strip, transport bar, and top bar stay dark in both page themes.

## Result — 2026-12-05

**PASS.** The user reported "Working well now" after the final transport layout
and Help-guide update.

- Menu: Reading submenu no longer has Keybindings/Help; both remain in Settings.
- Transport: seek track spans the width above the icons, time is centred above
  it, hover shows the pointer time, and controls do not overlap.
- Search: bottom-left strip opens and closes; PDF page counter stays visible.
- Help: Settings > Help is the usage guide.

Implementation commit: `717e89b`.
