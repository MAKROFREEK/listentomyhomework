# 34: first-audio and cached-paragraph benchmarks

Type: task

**What to build:** Measure and record the audio latency budgets.

**Blocked by:** 28 (playback paragraph and word highlights)

**Status:** ready-for-agent

- [ ] First audio is at most 1.5 seconds from a cold start on the baseline machine.
- [ ] A cached paragraph starts in under 150 ms.
- [ ] The measurement script and numbers are recorded.
- [ ] A regression outside budget is reported.
