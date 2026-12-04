# 21: audio cache store

Type: task

**What to build:** Persist and load per-block audio in a content-addressed cache that tolerates corruption.

**Blocked by:** 06 (audio cache format choice), 11 (app data directories and content hashing)

**Status:** resolved

- [x] Audio blocks are written atomically and read back correctly.
- [x] A corrupt block is detected and regenerated instead of crashing.
- [x] Clearing the audio cache leaves parsed text and models intact.
- [x] The parsed cache is keyed separately from the audio cache.

## Comments

Completed in `e2cd516`.

`app_data::write_atomic` now owns the temp-file plus rename pattern used by both caches. `AudioCache` stores FLAC blocks under `<cache-key-digest>.flac` with a `<digest>.sha256` integrity sidecar. Reads require the `fLaC` magic and a matching checksum; a corrupt or incomplete entry is removed and reported as a cache miss, so the caller can regenerate it. Writes reject non-FLAC bytes.

`AudioCache::clear` recreates only the audio directory. Tests cover round-trip reads, no leftover temp files, corrupt audio removal and rewrite, missing checksums, non-FLAC rejection, clearing while parsed text and models survive, and separate audio/parsed locations.
