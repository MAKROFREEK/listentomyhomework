# 60: cache corruption and invalidation

Type: task

**What to build:** Keep caches correct when entries are corrupt or segmentation changes.

**Blocked by:** 21 (audio cache store), 27 (TTS worker with audio cache integration)

**Status:** ready-for-agent

- [ ] Corrupt audio and parsed entries regenerate instead of crashing.
- [ ] A segmentation version bump invalidates audio entries.
- [ ] Clearing audio leaves parsed text and models intact.
- [ ] Cache key collisions are covered by tests.
