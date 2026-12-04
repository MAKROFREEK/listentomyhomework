# 18: reading view and paragraph browse cursor

Type: task

**What to build:** Show a continuously scrollable document with a visible browse cursor and the basic reading controls.

**Blocked by:** 13 (egui application shell), 17 (visual paragraph segmentation)

**Status:** ready-for-agent

- [ ] Continuous vertical scrolling renders the document.
- [ ] `j`/`k` move the browse cursor by paragraph; `g`/`G` and half-page keys move through the document.
- [ ] Zoom keys and `Ctrl+wheel` change text size; `t` toggles theme.
- [ ] Cursor movement never starts or moves playback.
- [ ] A manual script records the keys and visible results.
