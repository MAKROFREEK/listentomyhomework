# Manual: speed control and pitch

Fixture: `tests/fixtures/manual-reading.txt`. This check needs the Kokoro
assets and a working audio output device, so it is not part of `cargo test`.

Run the app from the repository root:

```
cargo run
```

## Steps

1. Open `tests/fixtures/manual-reading.txt` and click Play.
   - Playback starts at the normal 1.00x speed.
2. Press `.` once.
   - Audio speeds up by one quarter step.
   - The word highlight stays aligned with the spoken word.
3. Press `.` until further presses stop changing the speed.
   - Speed stops increasing at 2.00x.
4. Press `,` until further presses stop changing the speed.
   - Speed stops decreasing at 0.50x.
5. Press `.` twice to return to 1.00x.
6. Listen to a sustained vowel or a word with a clear pitch at `1.00x`, then at
   `0.50x`, then at `2.00x`.
   - The voice sounds higher or lower in speaking rate only; its fundamental
     pitch does not rise or fall like a resampled tape.
7. Change speed in the middle of a long paragraph.
   - Playback briefly regenerates and resumes from the same spoken word.
   - No old-speed audio plays after the change.
8. Pause, change speed, then press Play.
   - Playback restarts from the browse cursor at the new speed.
9. Replay the same paragraph at a speed used earlier.
   - It starts quickly from the audio cache.

## Pass criteria

- `,` and `.` move in 0.25 steps between 0.50x and 2.00x.
- Pitch stays stable at both extremes; only duration changes.
- The word highlight remains aligned after a speed change.
- Speed is part of the cache key, so changing speed never reuses audio from
  another speed.

## Measured pitch check

A real-model measurement runs with the Kokoro assets present:

```
LISTENTOMYHOMEWORK_DATA_DIR=/tmp/ltmh-kokoro-smoke \
  cargo test --test speed_pitch -- --ignored --nocapture
```

Measured on the 8-core baseline, `af_alloy`, text
"The cat sat on the mat.", median autocorrelation pitch:

| Speed | Duration | Median pitch |
|---|---|---|
| 0.50x | 4.775 s | 181.8 Hz |
| 1.00x | 2.375 s | 189.0 Hz |
| 2.00x | 1.250 s | 180.5 Hz |

Duration scales with speed while the median pitch stays within about 5%, which
is estimator variance. A naive resampler at 2.00x would raise the pitch toward
378 Hz. The ignored test asserts the 5% bound.

## Risk / fallback

If 0.50x or 2.00x quality is unacceptable by ear, ticket 03's fallback is
`wsola` 0.3.0 over decoded PCM; its measured pitch preservation is recorded
there.
