# 55: highlight colour settings

Type: task

**What to build:** Let the user change colours and opacity for the three visual layers.

**Blocked by:** 28 (playback paragraph and word highlights), 54 (keybind editor and help overlay)

**Status:** resolved

- [x] Paragraph, word, and browse-cursor colours are configurable.
- [x] Opacity is configurable.
- [x] Changes apply live and persist across relaunch.

## Comments

Implementation is in place. `highlights::HighlightSettings` persists the three
colours and one opacity through the settings table. **Settings > Highlights**
edits them with live preview; TXT, EPUB, and PDF painting read the same values.
The manual script is `.agents/docs/manual-highlights.md`; it is waiting for the
user's run. Implementation commit: `5ccdb53`.

Manual check passed on 2026-12-05: live paragraph, word, and cursor colour
changes, shared opacity, persistence, and theme switching all worked. Ticket
resolved in `5ccdb53`.
