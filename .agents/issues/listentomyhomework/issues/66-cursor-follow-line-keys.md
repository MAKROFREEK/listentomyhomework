# 66: reading cursor auto-follow and line start/end keys

Type: task

**What to build:** Keep the browse cursor visible while moving with `j`/`k`,
and add `0`/`$` for line start and line end.

**Blocked by:** 18 (reading view and paragraph browse cursor)

**Status:** resolved

- [x] `j`/`k` scroll the view when the browse outline would leave the viewport.
- [x] `0` moves to the beginning of the current line.
- [x] `$` moves to the end of the current line.
- [x] The new keys are remappable and appear in the help overlay.
- [x] The reset-zoom binding moves off `0`.

## Comments

Implementation is in place. Browse movement records a follow direction; each
reading view leaves the viewport alone while the outline is fully visible, then
advances about one viewport page and places the outline near the top for
downward moves or near the bottom for upward moves. The rule covers `j`/`k`,
word moves, chapter jumps, and playbar paragraph moves. Playback highlighting is
unchanged.

`0` and `$` move the word cursor to the first or last word of the current visual
row. TXT and EPUB use the laid-out galley rows. Text PDFs use source-box vertical
overlap with the current `PdfLine`; scanned pages are no-ops. Reset zoom moved to
`Ctrl+0`, and an old saved bare-`0` reset binding migrates automatically.

The manual script is `.agents/docs/manual-cursor-follow.md`; it is waiting for
the user's run.

## Problem

`j`/`k` move the browse cursor by paragraph, but the view does not follow. Once
the outline moves below or above the viewport the reader has to scroll manually
to find the selection again.

The keymap also has no line-boundary keys. Vim-style `0` and `$` are expected,
but `0` is currently the default **Reset zoom** binding.

## Cursor auto-follow

- After `j`/`k`, `g`/`G`, chapter jumps, and playbar paragraph moves, keep the
  browse outline visible.
- Scroll only when the outline rectangle is outside the viewport, or when less
  than one row of context remains. Do not recentre a cursor that is already
  comfortably visible; that makes repeated `j`/`k` presses jump around.
- Prefer a minimal scroll that brings the whole outline into view. Use
  `egui::scroll_to_rect` with a small margin.
- Follow the **browse cursor**, never the spoken word. While audio plays,
  `j`/`k` scroll to the browse outline; `z` still snaps to the spoken word.
- Apply to TXT, Markdown (text view), EPUB blocks, and PDF page cards.
- PDF moves target the page that renders the cursor paragraph. A stitched
  paragraph may span pages; use the first rendering page.
- Virtualized heights are estimates until rows are measured. After an
  auto-scroll, keep the outline visible when measured heights correct.
- No wrap at the document edges; an edge no-op must not scroll.

## Line start and end

The word "line" needs one explicit definition before implementation. Options:

1. **Visual text row** (recommended): the row inside the current paragraph as
   laid out at the current width and zoom. `0` moves the word cursor to the
   first word of that row; `$` moves it to the last word. This matches Vim and
   works with wrapped prose.
2. **Whole paragraph**: `0`/`$` select the first or last word of the paragraph.
   Cheaper, but duplicates `g`/`G`-style paragraph edges and is less useful when
   a paragraph wraps.
3. **Character caret**: add a real character caret rather than moving the word
   cursor. Larger change; v1 only has a word cursor.

Requirements for the recommended visual-row option:

- The text view can map each galley row to a character range, then to the first
  and last word whose range intersects that row.
- EPUB rows use its layout job/galley the same way. Inline style runs must not
  break the row-to-character mapping.
- PDF rows use `PdfLine` bounds and `PdfLine.text_sources`; do not invent a
  character cursor for scanned pages.
- When the current word is already on a row, `0` and `$` stay on that row. If
  the word cursor is unset, start from the first word of the current paragraph.
- Repeated `$` must not move to the next wrapped row.
- Empty rows or paragraphs with no words are no-ops.
- `0` previously reset zoom. Move **Reset zoom** to a non-conflicting default,
  for example `Ctrl+0`, and migrate that binding for existing saved keymaps.
- `$` is `Shift+4` on a US keyboard. The help and keybind editor should display
  `$` when the binding is the default shifted-4 combination, or at least make
  the physical key clear (`Shift+4`).
- Add `line_start` and `line_end` actions to `keymap`, with capture, conflict
  detection, reset, persistence, and help rows.

## Edge cases

- Cursor on the first or last visual row.
- Cursor in a one-word paragraph.
- Wrapped word ranges that cover more than one row.
- Zoom change between the key press and the next frame.
- Cursor movement while a playback highlight is on another paragraph.
- PDF chapter jump followed by `j`/`k` before the page finishes extracting.
- Auto-scroll with the pointer over the window; hover must not change playback.
- Keymap migration: an old saved keymap may still bind `0` to `reset_zoom`.
- Capturing `0` or `$` in the keybind editor must not move the cursor.

## Acceptance criteria

- Holding `j` walks the outline down the document and the view follows without
  manual scrolling. `k` does the same upward.
- A cursor already visible does not force a recentre on every key press.
- `0`/`$` move to the first/last word of the current visual row in TXT,
  Markdown, EPUB, and text PDF.
- Reset zoom no longer uses bare `0`; the old binding does not linger after
  reset.
- `0`/`$` are remappable and shown in the help overlay.
- Audio and spoken-word highlighting are unaffected by browse auto-follow.

## Comments

Created from the user's manual check of the keybind editor:

> J & K keybinds work well but when the selection box gets out of sight i would
> like the program to scroll to follow the outline.

> 0 and $ should be there to jump to beginning and end of line.

Manual check passed on 2026-12-05: cursor follow, directional page advance,
line-edge keys, remapping, and the `Ctrl+0` reset migration all worked. Ticket
resolved in `01bf6ea`.
