# Manual: inference threads follow the machine

Ticket 73 removes the eight-thread cap and lets the default scale with physical
cores.

## Setup

```sh
cargo run
```

## Settings

1. Open Settings > Model > Performance.
2. Read the default line.
   - It shows physical cores minus one, with no "capped at eight" wording.
3. Read the presets.
   - 25%, 50%, 75%, and 100% each show a percentage and a real thread count.
   - 100% equals the computed default, and the configured row matches.
4. Open the collapsed **Advanced** row.
   - The slider runs from 1 to the computed default, so it never exceeds the
     usable pool.
   - Drag to a non-preset count; the configured summary reads
     `Configured: N threads (custom)` and the value persists.
5. Click 50%, quit, and relaunch.
   - The saved preset is still selected.
6. If an older build saved a non-preset count, launch with it.
   - The summary reads `Configured: N threads (custom)` and no preset is
     selected; the value keeps applying until a preset or the slider is used.
   - If that saved count is above the current usable pool, the Advanced slider
     starts at the pool maximum. Moving it saves the in-range value.
7. Play a paragraph.
   - The active thread count matches the configured count for the new model
     load.

## Overrides

```sh
LISTENTOMYHOMEWORK_THREADS=5 cargo run
```

1. Open Settings > Model > Performance.
   - The active count is 5 while the configured summary still shows the saved
     setting or preset.
2. Remove the variable and relaunch; the saved setting wins again.

## Throughput

Run on the baseline and record machine, core count, and RTF:

```sh
LISTENTOMYHOMEWORK_DATA_DIR=/home/jonesjc/.cache/ltmh-kokoro-bench \
  cargo test --release --test throughput -- --ignored --nocapture
```

## Pass criteria

- The default ignores the old eight-thread cap.
- Settings shows the computed default, presets, the Advanced slider, and the
  active count.
- The Advanced slider runs from 1 to the usable pool and never exceeds it.
- 100% means physical cores minus one, never logical CPUs.
- The environment override and saved setting still win.

## Result

- 2026-12-05, `727ddb7`: the user reported "manual-threads all good" for the
  computed default, presets, topology, and throughput. That build had presets
  only.
- 2026-12-06, final build: added the collapsed **Advanced** slider covering
  1..=the usable pool. `cargo test` and
  `cargo clippy --all-targets -- -D warnings` are clean.
- Throughput rerun: Intel Core i7-9700K, 8 physical cores / 8 threads, Linux.
  `threads=7`, RTF 5.02x (round 1) and 5.22x (round 2), PASS against 2x.
- The final Advanced-slider UI still needs the user's report. Do not mark that
  re-check passed without it.
