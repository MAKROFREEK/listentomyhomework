# Manual: highlight colour settings

Settings > Highlights has a ten-swatch hue palette, one opacity slider, and a
preview. Each swatch sets playback paragraph, playback word, and browse cursor
together; only the hue changes. This check does not need the Kokoro model.

## Setup

```sh
cargo run
```

Fixture: `tests/fixtures/manual-reading.txt`.

## Live changes

1. Open the fixture.
2. Press `space` to start playback.
3. Open **Menu > Settings**, choose **Highlights**.
   - The palette shows `Pink`, `Red`, `Orange`, `Yellow`, `Lime`, `Green`,
     `Blue`, `Indigo`, `Purple`, and `Gray` in that order; hover shows each
     name.
   - `Blue` is selected by default.
4. Click **Red**.
   - The spoken paragraph band, spoken word band, and browse cursor outline
     all move to red immediately; the three layers stay in their usual tonal
     relationship.
5. Click **Gray**.
   - All three layers become neutral versions of the same tonal relationship.
6. Click **Lime**.
   - All three layers return to the lime hue.
7. Drag **Opacity** from 5% to 100%.
   - All three layers fade and strengthen together.
8. Confirm the preview rectangle uses the same three layers.
9. Click **Reset to defaults**.
   - Palette returns to `Blue` and opacity returns to 100%.

## Persistence

1. Choose **Green** and an opacity of about 70%.
2. Quit with `q` and relaunch `cargo run`.
3. Open the fixture.
   - The saved palette and opacity are applied.
4. Open **Settings > Highlights** and confirm `Green` is selected at 70%.

Legacy saved per-layer colours migrate once to the nearest palette swatch using
the cursor colour hue; near-neutral cursors map to `Gray`.

## Theme

1. Press `t` to switch to the light theme with a selection visible.
   - The configured colours remain readable; they do not reset.

## Pass criteria

- One palette swatch updates paragraph, word, and cursor colours together.
- All ten swatches and the selected ring are visible; hover names work.
- Opacity applies to all three layers.
- Changes apply live during playback.
- Values persist across relaunch.
- Reset restores `Blue` and full opacity.
- No restart is needed to see a colour change.

## Result

- 2026-12-29: User reported all manual checks passed.
