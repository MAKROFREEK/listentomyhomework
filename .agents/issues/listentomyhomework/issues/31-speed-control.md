# 31: pitch-preserved speed control

Type: task

**What to build:** Change playback speed without shifting pitch and cache by speed.

**Blocked by:** 03 (pitch-preserving speed stretcher), 27 (TTS worker with audio cache integration)

**Status:** resolved

- [x] ` , ` and `.` adjust speed in defined steps.
- [x] Pitch remains stable at the fastest and slowest supported speeds.
- [x] Speed is part of the audio cache key.
- [x] A manual or measured check documents the pitch result.

## Comments

Completed in `cf19794`.

Speed uses Kokoro's `speed` input at synthesis time, following ticket 03. No
DSP stretcher is in the playback path; the `wsola` fallback stays available if
the model's speed quality is rejected by ear.

- `,` and `.` step by 25 percentage points, clamped to 0.50x–2.00x.
- The playbar stays minimal; no speed label was added (ticket 33 owns the bar).
- `speed_percent` already flows into `tts::CacheKey`, `TtsRequest`, and the
  Kokoro speed tensor, so each speed has its own cached audio. No extra cache
  code was needed.
- A speed change while playing re-derives the spoken word from the timeline and
  restarts at that source offset with a new synthesis request. This avoids
  applying old-speed seconds to new-speed audio. A burst of key presses keeps
  the same word target because the generating branch preserves `start_source`.
- A paused player only records the new speed; the next Play starts from the
  browse cursor at that speed.

Measured pitch (`tests/speed_pitch.rs`, `af_alloy`,
"The cat sat on the mat.", median autocorrelation):

| Speed | Duration | Median pitch |
|---|---|---|
| 0.50x | 4.775 s | 181.8 Hz |
| 1.00x | 2.375 s | 189.0 Hz |
| 2.00x | 1.250 s | 180.5 Hz |

Pitch stays within about 5% (estimator variance), while a resampler at 2.00x
would move toward 378 Hz. The ignored test asserts the 5% bound.

Manual script: `.agents/docs/manual-speed.md`. The scripted listening check was
not run here; the measured check above was.

Verification: `cargo test` (117 unit + 5 integration tests, 3 ignored
real-model tests), `cargo clippy --all-targets -- -D warnings`, and `cargo
build` are clean.
