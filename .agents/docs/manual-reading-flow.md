# Manual: wheel override and Contents sidebar

Ticket 71 lets the mouse wheel move the reading view freely and adds a
keyboard-toggled Contents sidebar.

## Setup

```sh
cargo run
```

Fixture: `tests/fixtures/manual-reading.txt` (or any chaptered EPUB/Markdown).

## Wheel override

1. Move the browse cursor with `j` until the view follows it.
2. Scroll several notches with the mouse wheel.
   - The viewport moves freely and does not snap back to the outline.
3. Press `j` or `k`.
   - Outline follow resumes and the cursor stays visible.
4. Press `[` or `]`.
   - The chapter jump moves the view.
5. While playback is running, press `z`.
   - The viewport snaps to the spoken paragraph even if the wheel suspended
     follow.

## Contents sidebar

1. Press `c`.
   - A 220 px Contents sidebar is flush with the left edge, between the top bar
     and the transport bar.
   - The page card does not reflow or move.
   - The sidebar has a compact Contents header and Close button; no chapter
     icons or three-dot menus.
   - The chapter containing the cursor has a full-width blue selected row.
   - Long chapter titles end with an ellipsis at the sidebar edge and show the
     full title on hover; no title paints over the page card.
2. Press Escape or the Close button.
   - The sidebar closes; reader shortcuts work again.
3. Press `c`, then click a different chapter.
   - The view jumps to that chapter and the sidebar closes.
4. Press `c`, then open Menu > Settings.
   - Settings opens and Contents closes.
5. Press `c`, then press `/` and open Search.
   - Search opens and Contents closes.
6. Press `c`, then open Menu > Bookmarks.
   - Bookmarks opens and Contents closes.
7. Open Settings > Keybinds, rebind **Toggle Contents sidebar** to `Ctrl+K`.
   - `c` no longer opens the sidebar; `Ctrl+K` does.
   - Settings > Help still describes `c` as the default.

## Pass criteria

- Wheel scrolling suspends outline follow until the next keyboard cursor,
  chapter, or snap action.
- `c` opens and closes the sidebar, and the binding is remappable.
- Escape closes the sidebar.
- Chapter selection jumps and closes the sidebar.
- The sidebar overlays the page card without reflowing it.
- Opening Settings, Search, Bookmarks, or About closes Contents.
- The sidebar is flush left at 220 px with no icons or row menus.

## Result

The wheel override, sidebar behaviour, Escape close, remap, and chapter jump
passed on `727ddb7` (2026-12-05, user report). The sidebar was then restyled to
the flush-left 220 px layout in the same manual: re-check the geometry and the
full-width selected row on the final build. Do not mark it passed without the
user's report.
