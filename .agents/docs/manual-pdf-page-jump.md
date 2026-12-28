# Manual: Vim count prefix for PDF page jumps

Ticket #35 adds digits-first page jumps (`12G`, `12g`) for PDFs while keeping
bare `g`/`Shift+G` unchanged. Fixtures: any multi-page PDF, plus
`tests/fixtures/pdf/mixed.pdf` for scanned/blank pages.

## Setup

```sh
cargo run --release
```

Open a multi-page PDF (at least 12 pages). For scanned/blank checks use
`tests/fixtures/pdf/mixed.pdf` or a PDF with a blank/scanned page.

## Checks

1. Type `12`, then `g`.
   - Pending `12` appears in the bottom-left strip while typing.
   - The view jumps to page 12; the transport page counter shows `12 / N`.
   - Audio-follow is suspended if playback is running; playback itself keeps
     playing.
2. Type `12`, then `Shift+G`.
   - Same page jump as `12g`.
3. Press `Esc` while digits are pending.
   - Pending count clears and the cursor/view does not move.
4. Press bare `g` and bare `Shift+G` with no count.
   - Start and end of document, unchanged from before.
5. Bare `0` still moves to line start. With a count active, `10g` goes to page
   10 (`0` appends to the count).
6. Press `2`, then an unrelated key such as `j`.
   - Count cancels; `j` performs its normal paragraph move.
7. Type `999` then `g` (or `g` with a number past the last page).
   - Bottom strip shows `Page 999 is out of range (1-N).`; view stays put.
   - Status clears on the next key/pointer/wheel action.
8. Open a TXT/Markdown/EPUB and type `2g`.
   - Bottom strip shows `Page numbers are PDF-only.`; view/cursor stays put.
   - Bare `g`/`Shift+G` still work in that format.
9. Jump to a scanned or blank page in `mixed.pdf`.
   - Requested page is shown exactly and counter updates to its 1-based number.
10. Settings > Keybinds: rebind **Last paragraph** (`Shift+G`) to `y`.
    - `2y` jumps to page 2; bare `y` goes to document end.

## Pass criteria

- Digits-first count works with both `g` and `Shift+G`, including remapped go
  actions.
- Bare `g`/`Shift+G` and bare `0` behavior are unchanged.
- Invalid or non-PDF counts show a status and stay put; status auto-clears.
- Scanned/blank target pages display and update the counter exactly.
- Audio-follow is suspended; playback is not paused by the jump.

## Result

- 2026-12-28: User reported all manual checks passed on release build after the
  horizontal count-strip fix `d5cc277`.
