# 21: audio cache store

Type: task

**What to build:** Persist and load per-block audio in a content-addressed cache that tolerates corruption.

**Blocked by:** 06 (audio cache format choice), 11 (app data directories and content hashing)

**Status:** ready-for-agent

- [ ] Audio blocks are written atomically and read back correctly.
- [ ] A corrupt block is detected and regenerated instead of crashing.
- [ ] Clearing the audio cache leaves parsed text and models intact.
- [ ] The parsed cache is keyed separately from the audio cache.
