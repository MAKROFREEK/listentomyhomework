# 35: Kokoro throughput and thread configuration

Type: task

**What to build:** Meet the real-time-factor budget and expose inference thread configuration.

**Blocked by:** 27 (TTS worker with audio cache integration)

**Status:** ready-for-agent

- [ ] Kokoro sustains at least 2x real-time factor on the baseline machine.
- [ ] Intra-op threads default to physical cores minus one, capped at 8.
- [ ] The thread count is configurable and recorded in settings.
- [ ] The throughput measurement is recorded.
