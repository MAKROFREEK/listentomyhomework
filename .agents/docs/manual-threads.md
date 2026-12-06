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
4. Click 50%, quit, and relaunch.
   - The saved override is still shown.
5. Click **Use default thread count**.
   - The configured count returns to the computed default.
6. Play a paragraph.
   - The active thread count matches the configured count for the new model
     load.

## Overrides

```sh
LISTENTOMYHOMEWORK_THREADS=5 cargo run
```

1. Open Settings > Model > Performance.
   - The active count is 5 while the configured default row still shows the
     saved setting.
2. Remove the variable and relaunch; the saved setting wins again.

## Throughput

Run on the baseline and record machine, core count, and RTF:

```sh
LISTENTOMYHOMEWORK_DATA_DIR=/home/jonesjc/.cache/ltmh-kokoro-bench \
  cargo test --release --test throughput -- --ignored --nocapture
```

## Pass criteria

- The default ignores the old eight-thread cap.
- Settings shows the computed default, presets, and the active count.
- 100% means physical cores minus one, never logical CPUs.
- The environment override and saved setting still win.

## Result

Record the outcome here after running the check. Do not mark it passed without
the user's report.
