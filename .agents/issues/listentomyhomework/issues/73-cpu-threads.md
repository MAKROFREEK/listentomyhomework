# 73: scale inference threads to the machine

Type: task

**What to build:** Remove the static eight-thread default cap and make inference threads scale from the machine's physical cores.

**Related:** 35 (throughput), 56 (playback settings), 61 (performance sign-off).

**Status:** claimed

## Terms

- "Threads" means ONNX Runtime intra-op CPU worker threads.
- Physical cores are the real CPU cores. Logical CPUs include SMT/hyper-threading siblings.
- The default uses physical cores, with one reserved for UI and audio.
- If physical topology is unavailable, fall back to logical CPUs.

## Default

- Remove `MAX_DEFAULT_INTRA_THREADS = 8`.
- Default to `physical_cores - 1`, clamped to at least 1.
- Examples:
  - 1 physical core → 1 thread
  - 4 physical cores → 3 threads
  - 8 physical cores → 7 threads
  - 16 physical cores → 15 threads
  - 32 physical cores → 31 threads
- The existing `LISTENTOMYHOMEWORK_THREADS` override still wins for one-off runs.
- The saved `inference_threads` setting still wins over the computed default.

## Settings UI

- Replace the "capped at eight" copy.
- Show the actual computed default and the active count.
- Offer 25/50/75/100% presets of the usable pool, where 100% = physical cores minus one.
- Show both the percentage and the real thread count; for example "100% — 15 threads".
- The manual thread slider remains available for an explicit override.
- A change still applies the next time the model loads.

## Performance

- More cores should raise throughput, not just the default. Verify with `tests/throughput.rs` on the baseline and on a machine with more than eight physical cores when available.
- Do not claim a speed-up without measured RTF; record the machine and thread count.

## Acceptance criteria

- [ ] The default ignores the old eight-thread cap.
- [ ] Unit tests cover 1, 4, 8, 16, and 32 physical-core machines.
- [ ] The topology fallback still uses logical CPUs without a static cap.
- [ ] Settings shows the computed default, the percentage, and the actual thread count.
- [ ] 100% means physical cores minus one, never logical CPUs.
- [ ] `LISTENTOMYHOMEWORK_THREADS` and saved settings still override.
- [ ] Throughput benchmark is rerun and the RTF plus thread count are recorded.

## Comments

Implementation is `727ddb7`. The default is now `physical_cores - 1` with no
eight-thread cap, falling back to logical CPUs through the existing
`/proc/cpuinfo` path. Unit tests cover 1, 4, 8, 16, and 32 physical cores.
Settings > Model > Performance shows the computed default, 25/50/75/100%
presets with both percentage and thread count, the configured override, and the
active count. The environment variable and saved setting still take precedence.

Throughput rerun on the baseline (8 physical cores, 7 threads):
5.70x and 5.74x real-time factor, PASS against 2x. No machine with more than
eight physical cores was available, so the larger-machine comparison is still
open.

Automated checks pass: `cargo test`, `cargo clippy --all-targets -- -D warnings`,
`cargo build`, and `cargo build --release`. Manual script:
`.agents/docs/manual-threads.md`. Awaiting the user's manual pass.

Second pass `c971f13`: the manual thread slider and "Use default thread count"
button are gone. Settings offers only the 25/50/75/100% presets; 100% is the
computed default. A saved non-preset value keeps applying and reads
`Configured: N threads (custom)` until a preset is chosen. The user's first
manual pass reported "manual-threads all good"; awaiting a quick confirmation of
the preset-only controls.
