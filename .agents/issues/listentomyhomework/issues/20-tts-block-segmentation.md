# 20: TTS block segmentation and cache key

Type: task

**What to build:** Split visual paragraphs into synthesis blocks with a complete cache key.

**Blocked by:** 17 (visual paragraph segmentation)

**Status:** resolved

- [x] Blocks are capped near 450 characters and split at sentence or punctuation boundaries.
- [x] One visual paragraph may own one or more blocks.
- [x] The cache key includes content hash, text-block hash, voice, speed, and segmentation version.
- [x] A segmentation version bump invalidates audio cache entries.

## Comments

Completed in `dff9e74`.

`tts::segment` merges short sentences up to `MAX_BLOCK_CHARS` (450) and splits longer text at sentence terminals, clause punctuation, then whitespace. `Block` exposes trimmed block text. One visual paragraph can return any number of blocks.

`CacheKey::new` derives the block hash from the block text and includes content hash, block hash, voice, speed percent, and `SEGMENTATION_VERSION`. `digest()` returns a stable SHA-256 over length-prefixed components. A version bump changes the digest, so audio entries are invalidated.

Tests cover empty input, short and merged sentences, the 450-character cap, clause and whitespace fallback, determinism, every key component, a literal digest value, and a golden paragraph fixture under `tests/fixtures/tts/`.
