# 30: playback prefetch and seek cancellation

Type: task

**What to build:** Keep the decode and generation queues ahead of playback and prioritise a seek target.

**Blocked by:** 27 (TTS worker with audio cache integration)

**Status:** ready-for-agent

- [ ] Six blocks are generated ahead and two decoded blocks are kept ahead.
- [ ] The queue refills when fewer than two decoded blocks remain.
- [ ] A seek cancels generation past the target and prioritises the target block.
- [ ] Seeking does not play stale audio from the old position.
