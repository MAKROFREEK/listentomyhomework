# 28: playback paragraph and word highlights

Type: task

**What to build:** Render the playback paragraph and word highlights from audio timing, with `z` to snap the view.

**Blocked by:** 18 (reading view and paragraph browse cursor), 26 (word timing from Kokoro durations), 27 (TTS worker with audio cache integration)

**Status:** resolved

- [x] The paragraph highlight follows the active block.
- [x] The word highlight follows audio timing.
- [x] The browse cursor stays visually independent.
- [x] `z` scrolls the spoken word into view.
- [x] A manual script verifies highlight colours and movement.

## Comments

Completed in `b51d844`.

`playback::Timeline` concatenates TTS block timing into global seconds and maps
a queue position to the visual paragraph plus the spoken word's character range.
`tts::Block` now carries its source range in the trimmed paragraph, so multi-block
paragraphs shift each block's word ranges back to paragraph coordinates.

`AudioOutput::position_seconds` exposes consumed output frames from the shared
playback queue; pauses and starvation do not advance it. Short clips call
`AudioOutput::start`, which begins playback without waiting for the 400 ms
prebuffer because the whole clip is already loaded.

`playback_session::PlaybackPlayer` plays the current browse paragraph: it queues
one job per TTS block, decodes each FLAC result, builds the timeline, and starts
the queue. The playbar Play button is the temporary trigger; seek, space/Enter,
cross-paragraph playback, and prefetch belong to tickets 29, 30, and 33.

`ReaderApp` paints a light blue paragraph fill and a darker blue per-row word
fill, keeping the browse cursor stroke independent. `z` scrolls the spoken word
rect into view. While generating, the paragraph is highlighted without a word.

Known limits recorded for later tickets:

- The model loads synchronously on the first Play (debug ~15 s); cold start and
  audio latency are tickets 34 and 36.
- A multi-block paragraph starts only after every block decodes; incremental
  generation and the 400 ms start budget are ticket 30.
- Fixed highlight colours; configurable colours and opacity are ticket 55.
- The temporary voice is `af_heart`; the default blend is ticket 32.

Manual script: `.agents/docs/manual-playback-highlights.md`. It needs Kokoro
assets and an output device, so it was not run in this environment.

Verification: `cargo test` (109 unit + 4 integration tests, 2 ignored
real-model tests), `cargo clippy --all-targets -- -D warnings`, and `cargo
build` are clean.
