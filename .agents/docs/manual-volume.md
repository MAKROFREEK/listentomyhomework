# Manual: volume slider, mute, and persistence

Fixture: `tests/fixtures/manual-reading.txt`. This check needs the Kokoro
assets and a working audio output device, so it is not part of `cargo test`.
The gain level is judged by ear; no machine test asserts loudness.

Run the app from the repository root:

```
cargo run
```

## Steps

1. Open `tests/fixtures/manual-reading.txt`, set the slider to the middle, and
   click Play.
   - Playback starts at about half amplitude.
2. Drag the slider slowly from left to right and back while the paragraph plays.
   - Loudness follows the drag live.
   - No restart, no silence gap, no click or pop at the ends of the drag.
3. Leave the slider at 50%.
   - The voice is audible but clearly quieter than at 100%; by ear it is well
     under half as loud, matching the squared curve.
4. Drag the slider to 0%.
   - Output is silent.
   - The word highlight, progress tracking, and paragraph scheduling keep
     advancing at the normal rate.
5. Leave 0%, then click the speaker icon.
   - Loudness returns to the level from step 3, not to 100%.
6. Click the speaker icon again.
   - Output is silent again.
7. Set the slider to 20%, quit the app, and start it again.
   - The slider shows 20% on launch.
   - The first Play is quiet; no loud burst before the setting is applied.
8. Quit at 0% and start again.
   - The app starts silent and the slider shows 0%.
   - One speaker click produces sound.
9. Hover the speaker icon.
   - A tooltip names the action ("Mute" or "Unmute") and the current percent.
   - No status-strip message appears for volume changes.
10. Change volume during playback, then replay the same paragraph.
    - No TTS regeneration happens; the replay starts from cache.

## Pass criteria

- The slider changes loudness during playback with no restart, gap, or click.
- 50% is audibly about a quarter amplitude, not half.
- 0% is silence while position and highlights keep advancing.
- Volume survives a restart and is restored before the first playback.
- The speaker icon toggles mute and restores the previous non-zero level.
- No change to `CacheKey` and no TTS regeneration on volume change.

## Result

Not yet run. Record the date, platform, audio device, and any audible defects
here after a human pass on real hardware.
