# 28: playback paragraph and word highlights

Type: task

**What to build:** Render the playback paragraph and word highlights from audio timing, with `z` to snap the view.

**Blocked by:** 18 (reading view and paragraph browse cursor), 26 (word timing from Kokoro durations), 27 (TTS worker with audio cache integration)

**Status:** ready-for-agent

- [ ] The paragraph highlight follows the active block.
- [ ] The word highlight follows audio timing.
- [ ] The browse cursor stays visually independent.
- [ ] `z` scrolls the spoken word into view.
- [ ] A manual script verifies highlight colours and movement.
