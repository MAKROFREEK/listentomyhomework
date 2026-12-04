# 26: word timing from Kokoro durations

Type: task

**What to build:** Map Kokoro duration frames through token spans to source text offsets.

**Blocked by:** 05 (OpenReader segmentation and duration-align approach), 20 (TTS block segmentation and cache key), 25 (English G2P seam)

**Status:** ready-for-agent

- [ ] Every spoken word maps to a monotonic source offset range.
- [ ] Fixture sentences with quotes, contractions, and punctuation are covered.
- [ ] Timing gaps and overlaps are within a tested tolerance.
- [ ] No forced-alignment dependency is used.
