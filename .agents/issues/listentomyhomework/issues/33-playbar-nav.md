# 33: playbar paragraph navigation

Type: task

**What to build:** Add previous and next paragraph controls to the minimal playbar.

**Blocked by:** 28 (playback paragraph and word highlights)

**Status:** resolved

- [x] Previous and next move playback to the adjacent paragraph.
- [x] Play/pause and the voice menu remain available in the playbar.
- [x] The playbar stays minimal and does not cover the text.

## Comments

Completed in `408e597`.

- `Prev` and `Next` move one visual paragraph. While a session is active they
  are relative to the spoken paragraph; with no session they follow the browse
  cursor. Both start the target paragraph at its first spoken block through the
  existing `play_from` target path.
- The buttons are no-ops at the first and last paragraph; they do not wrap or
  restart the same paragraph.
- The play/pause button now toggles playback and reads `Pause` while audio is
  playing, following the existing `space` semantics when paused.
- The voice menu and volume slider stay in the same bottom bar. No extra labels
  or panels were added, so the playbar remains minimal and outside the reading
  area.
- Manual script: `.agents/docs/manual-playbar.md`.
- Verification: `cargo test` (125 unit + 4 integration tests, 3 ignored
  real-model tests), `cargo clippy --all-targets -- -D warnings`, and
  `cargo build` are clean.

The scripted GUI check was not run here because it needs a live audio device.
