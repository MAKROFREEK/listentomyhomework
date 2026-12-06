# Manual: voice, speed, cache, and model settings

Ticket 56 exposes voice, speed, cache, and model status in **Settings**.
Playback checks need the Kokoro model and an audio device.

## Setup

```sh
cargo run
```

Fixture: `tests/fixtures/manual-reading.txt`.

## Playback tab

1. Open the fixture.
2. Open **Menu > Settings** and choose **Playback**.
3. Select a single voice.
   - The `Active:` line shows that voice.
   - Start playback; the new voice is used.
4. Enter a custom blend such as `af_heart(0.5)+am_onyx(0.5)` in the custom
   field and click **Apply blend**.
   - The invalid-blend error does not appear and the voice changes.
5. Enter `af_heart(` and apply.
   - A clear invalid-blend error appears and the active voice does not change.
6. Move the **Playback speed** slider from 50% to 200%.
   - The speed label matches the slider; playback restarts at the spoken word
     while audio is active.
7. Quit and relaunch.
   - The selected voice and speed are still active.

## Cache and model

1. In **Playback**, note the **Audio cache** path, **Model path**, and
   **Model status**.
2. Play a paragraph so at least one audio block is cached.
3. Click **Clear audio cache**.
   - The audio cache directory is emptied.
   - Replaying the paragraph regenerates audio.
   - Parsed text and the model still work; no download is needed.
4. Start playback and wait for one synthesis.
   - **Real-time factor (last synthesis)** shows a number greater than 1.0x on
     the baseline machine.
5. Open **Model** and confirm the thread slider, active thread count, download
   state, and license link are still present.

## Pass criteria

- Voice, blend, and speed are editable in Settings and persist.
- Invalid blends are rejected with a message.
- Model path and status are visible, with download and manage actions.
- Clearing the audio cache removes audio only.
- Thread count and real-time factor are visible.
