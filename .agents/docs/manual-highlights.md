# Manual: highlight colour settings

Ticket 55 adds paragraph, word, and browse-cursor colours plus opacity in
**Settings > Highlights**. This check does not need the Kokoro model.

## Setup

```sh
cargo run
```

Fixture: `tests/fixtures/manual-reading.txt`.

## Live changes

1. Open the fixture.
2. Press `space` to start playback.
3. Open **Menu > Settings**, choose **Highlights**.
4. Click the **Playback paragraph** colour swatch and choose a strong red.
   - The spoken paragraph highlight turns red immediately.
5. Change **Playback word** to a strong green.
   - The spoken word highlight turns green while audio continues.
6. Change **Browse cursor** to a strong yellow.
   - The browse outline around the cursor paragraph turns yellow.
7. Drag **Opacity** from 5% to 100%.
   - All three layers fade and strengthen together.
8. Confirm the preview rectangle uses the same three layers.

## Persistence

1. Set all three colours and an opacity of about 70%.
2. Quit with `q` and relaunch `cargo run`.
3. Open the fixture.
   - The saved colours and opacity are applied.
4. Open **Settings > Highlights** and confirm the swatches show the saved
   values.

## Theme

1. Press `t` to switch to the light theme with a selection visible.
   - The configured colours remain readable; they do not reset.

## Pass criteria

- Paragraph, word, and browse-cursor colours are configurable.
- Opacity is configurable and applies to all three layers.
- Changes apply live during playback.
- Values persist across relaunch.
- No restart is needed to see a colour change.
