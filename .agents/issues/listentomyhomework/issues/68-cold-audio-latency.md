# 68: cold first-audio latency

Type: task

**What to build:** Bring cold first audio from the browse cursor under the
1.5 s v1 budget.

**Blocked by:** 34 (first-audio and cached-paragraph benchmarks)

**Status:** ready-for-agent

Measured in ticket 34 and carried into the ticket 61 sign-off: cold first audio
is 3.75 s median against a 1.5 s budget. About 2.35 s is Kokoro model loading;
the remaining ~1.25–1.4 s is audio open, worker start, first synthesis, and the
400 ms prebuffer.

- [ ] Model load no longer sits on the cold Play path.
- [ ] Cold first audio is under 1.5 s median on the baseline machine.
- [ ] The cached-paragraph budget (< 150 ms) does not regress.
- [ ] The startup budget (< 300 ms) does not regress.
- [ ] `tests/audio_latency.rs` records the new numbers.

## Comments

Filed by ticket 61 performance sign-off because it is a measured budget miss.
Do not reclassify the current 3.75 s result as a pass.
