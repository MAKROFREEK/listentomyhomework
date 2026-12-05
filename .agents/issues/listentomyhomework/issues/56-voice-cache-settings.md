# 56: voice, speed, cache, and model settings

Type: task

**What to build:** Expose voice and speed choices plus model and cache management in settings.

**Blocked by:** 23 (Kokoro model and voice download), 31 (pitch-preserved speed control), 32 (default voice blend and overrides), 54 (keybind editor and help overlay)

**Status:** claimed

- [x] Voice, blend, and speed are editable in settings.
- [x] Model path and status are visible, with download and manage actions.
- [x] Clearing the audio cache removes audio only.
- [x] Thread count and real-time factor are visible.

## Comments

Implementation is in place. **Settings > Playback** edits voice, blend, and
speed (persisted), shows the audio-cache and model paths, model status, the
inference thread count, and the last synthesis real-time factor, and clears the
audio cache only. The manual script is
`.agents/docs/manual-playback-settings.md`; it is waiting for the user's run.
Implementation commit: `5ccdb53`.
