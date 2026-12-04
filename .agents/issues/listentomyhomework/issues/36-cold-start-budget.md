# 36: cold start budget

Type: task

**What to build:** Keep cold start under the v1 budget without loading the model or a document eagerly.

**Blocked by:** 13 (egui application shell), 15 (recents, open dialog, and empty state)

**Status:** ready-for-agent

- [ ] Cold start is under 300 ms on the baseline machine.
- [ ] Startup does not load the Kokoro model.
- [ ] The measurement script and number are recorded.
