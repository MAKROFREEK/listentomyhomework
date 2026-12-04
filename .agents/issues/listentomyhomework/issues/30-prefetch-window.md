# 30: playback prefetch and seek cancellation

Type: task

**What to build:** Keep the decode and generation queues ahead of playback and prioritise a seek target.

**Blocked by:** 27 (TTS worker with audio cache integration)

**Status:** resolved

- [x] Six blocks are generated ahead and two decoded blocks are kept ahead.
- [x] The queue refills when fewer than two decoded blocks remain.
- [x] A seek cancels generation past the target and prioritises the target block.
- [x] Seeking does not play stale audio from the old position.

## Comments

Completed in `0c9a40f`.

`PlaybackPlayer` now owns a whole-document schedule of `PlaybackBlock`s instead
of one paragraph. Playback continues across visual paragraphs, so the paragraph
highlight advances naturally.

Windows:

- `ensure_generation` keeps the six blocks after the current block queued on the
  worker (`current + 1 ..= current + 6`).
- `decode_ready` decodes and appends while `next_block <= current + 2`, so two
  decoded blocks stay ahead. When the current block advances, the window
  refills. Before the first start it decodes until the 400 ms prebuffer is met.
- Decoded PCM is appended to the audio queue; there is no unbounded decoded
  store.
- `maybe_start` uses the 400 ms prebuffer and starts a shorter final clip only
  once no more blocks are coming.

Seek:

- A target seek (click, `Enter`, or a cursor start) calls `rewind`: cancel every
  queued job, clear the output queue, reset the timeline, and recreate the
  generation window at the target block. The target block is the first job, so
  it is prioritised and stale audio cannot play.
- `h`/`l` map the current queue position to a queued block, then rewind there.
  They stay clamped to audio that is already decoded; a relative seek while
  synthesis is still generating has no timeline to map, so it is a no-op.
- `position_valid` suppresses the previous session's queue position until the
  clear has been processed.

Tests cover the generation window, the decode window, seek clamping, sample
offsets, block location, timeline mapping, and FLAC decode. The full audio path
is covered by the manual scripts because it needs a device and the model.

Scope note: whole-document scheduling also delivers cross-paragraph playback
(story 34). Ticket 33 still owns the playbar previous/next controls and ticket
31 owns speed.

Manual scripts updated:
`.agents/docs/manual-playback-highlights.md` and
`.agents/docs/manual-transport.md`.

Verification: `cargo test` (116 unit + 4 integration tests, 2 ignored
real-model tests), `cargo clippy --all-targets -- -D warnings`, and `cargo
build` are clean.
