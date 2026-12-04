# 18: reading view and paragraph browse cursor

Type: task

**What to build:** Show a continuously scrollable document with a visible browse cursor and the basic reading controls.

**Blocked by:** 13 (egui application shell), 17 (visual paragraph segmentation)

**Status:** resolved

- [x] Continuous vertical scrolling renders the document.
- [x] `j`/`k` move the browse cursor by paragraph; `g`/`G` and half-page keys move through the document.
- [x] Zoom keys and `Ctrl+wheel` change text size; `t` toggles theme.
- [x] Cursor movement never starts or moves playback.
- [x] A manual script records the keys and visible results.

## Comments

Completed in `143cfe9`.

`ReadingState` owns browse cursor, zoom, and theme. `ReaderApp::reading_view` renders TXT/Markdown paragraphs in a vertical `ScrollArea`; `j`/`k` move the cursor, `g`/`G` jump to the edges, `Ctrl+d`/`Ctrl+u` scroll half a page, `+`/`-`/`0` and `Ctrl+wheel` change text size, and `t` toggles theme. Cursor movement only updates the outline and never touches playback.

Manual script: `.agents/docs/manual-reading-view.md`, fixture `tests/fixtures/manual-reading.txt`. Verified the app launches under Xvfb.

Persistence of position, zoom, and theme, plus remappable keybinds, belong to the settings and keybind tickets, not this one.
