# 19: word-level browse cursor

Type: task

**What to build:** Let the browse cursor move by word within the current paragraph.

**Blocked by:** 17 (visual paragraph segmentation), 18 (reading view and paragraph browse cursor)

**Status:** resolved

- [x] `w`, `b`, and `e` move the cursor between word boundaries.
- [x] Boundary cases at paragraph start and end are tested.
- [x] Moving the cursor does not affect playback.

## Comments

Completed in `4fa1543`.

`reading::word_ranges` splits paragraphs on whitespace using character offsets. `ReadingState` now tracks a word cursor beside the paragraph cursor; `w`/`b`/`e` move it and clamp at the first and last word. Paragraph movement and document opening clear the word cursor. The reading view outlines the active word when the word cursor is set, and keeps the paragraph outline otherwise.

Unit tests cover whitespace splitting, forward/back clamping, `e` at the last word, empty paragraphs, and cursor reset on paragraph movement. Manual script updated in `.agents/docs/manual-reading-view.md`.

Word movement only updates view state; playback is not wired yet, so no audio path is touched.
