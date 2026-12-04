# 20: TTS block segmentation and cache key

Type: task

**What to build:** Split visual paragraphs into synthesis blocks with a complete cache key.

**Blocked by:** 17 (visual paragraph segmentation)

**Status:** ready-for-agent

- [ ] Blocks are capped near 450 characters and split at sentence or punctuation boundaries.
- [ ] One visual paragraph may own one or more blocks.
- [ ] The cache key includes content hash, text-block hash, voice, speed, and segmentation version.
- [ ] A segmentation version bump invalidates audio cache entries.
