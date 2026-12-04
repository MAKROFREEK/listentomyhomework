# 13a: volume slider

Type: task

**What to build:** A volume slider in the minimal playbar controls playback volume from 0% to 100%, defaulting to 100%, with the current level visible.

**Blocked by:** 13 (egui application shell)

**Status:** resolved

- [x] The playbar shows a volume slider.
- [x] The slider ranges 0–100% and starts at 100%.
- [x] The current volume is visible as a percentage.

## Comments

Slider added to the playbar and wired to app state. Playback gain will consume this value when audio output lands in ticket 22.
