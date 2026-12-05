# 60: cache corruption and invalidation

Type: task

**What to build:** Keep caches correct when entries are corrupt or segmentation changes.

**Blocked by:** 21 (audio cache store), 27 (TTS worker with audio cache integration)

**Status:** resolved

- [x] Corrupt audio and parsed entries regenerate instead of crashing.
- [x] A segmentation version bump invalidates audio entries.
- [x] Clearing audio leaves parsed text and models intact.
- [x] Cache key collisions are covered by tests.

## Answer

- `document::read_or_create_parsed_cache` now treats invalid UTF-8 in a parsed
  entry as a miss and rewrites it from the source; the new
  `a_corrupt_parsed_cache_regenerates_from_the_source` test covers it.
- `audio_cache` already validates the `fLaC` magic and SHA-256 sidecar, removes a
  corrupt pair, and reads it as a miss. `corrupt_audio_is_removed_and_read_misses`
  and `a_missing_or_corrupt_timing_sidecar_is_a_miss` cover audio and timing.
- `tts::SEGMENTATION_VERSION` participates in the cache-key digest;
  `segmentation_version_bump_changes_the_digest` pins it.
- `audio_cache::clearing_audio_leaves_parsed_text_and_models_intact` covers the
  clear operation.
- `tts::every_cache_key_component_changes_the_digest` covers key distinctness
  across content hash, block text, voice, speed, and segmentation version.

No manual check is needed.
