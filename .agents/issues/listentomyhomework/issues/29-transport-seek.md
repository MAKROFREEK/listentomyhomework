# 29: mouse and transport seek

Type: task

**What to build:** Start and seek playback from the cursor, mouse, and transport keys.

**Blocked by:** 28 (playback paragraph and word highlights)

**Status:** resolved

- [x] Clicking a word seeks and plays from that word.
- [x] Clicking a paragraph seeks and plays from its start.
- [x] `space` toggles and starts from the cursor when paused; `Enter` restarts from the cursor.
- [x] `h`/`l` seek by ten seconds; `Esc` clears the cursor without stopping audio.
- [x] Hover only draws a faint outline and never changes playback.

## Comments

Completed in `f6a8fe4`.

Click hit-testing uses the same per-row glyph rects as the highlights, so a
click on the right half of a word's last glyph still selects that word. A word
click moves the browse cursor to that paragraph and word, then starts playback;
clicking whitespace starts the paragraph. Hover paints the same rect with a
faint stroke and never touches playback.

Word starts use `Timeline::time_at_source` to find the word's global sample
time, then `PlaybackPlayer::begin` reloads the queue from the decoded sample
offset and records `origin_seconds`. Every highlight and finish check offsets
the queue position by that origin.

Transport semantics follow `desires.md`:

- `space` pauses a playing paragraph. From paused, idle, or finished it starts
  a fresh session from the browse cursor target, per story 25. It is a no-op
  while synthesis is still generating.
- `Enter` always restarts from the browse cursor.
- `h`/`l` seek ten seconds, clamped to the loaded paragraph. Seeking while
  paused keeps the player paused; seeking from finished resumes at the new
  position.
- `Esc` clears the browse cursor and word cursor only; playback continues.
- `PlaybackPlayer::toggle` owns the pause/start decision; `ReaderApp` only
  starts a fresh session when the player declines.

A newly started session requests repaint at the end of the frame, so
clicked or keyboard-started playback is not stranded until the next input.

Known limits:

- Seek is clamped to the paragraph that is loaded; cross-paragraph playback and
  prioritised seek cancellation are ticket 30/33.
- Starting from a word reloads the paragraph from the cache and skips samples;
  it does not splice into an already-playing queue.
- The model still loads synchronously on the first Play (ticket 36).

Manual script: `.agents/docs/manual-transport.md`. It needs Kokoro assets and
an output device, so it was not run in this environment.

Verification: `cargo test` (114 unit + 4 integration tests, 2 ignored
real-model tests), `cargo clippy --all-targets -- -D warnings`, and `cargo
build` are clean.
