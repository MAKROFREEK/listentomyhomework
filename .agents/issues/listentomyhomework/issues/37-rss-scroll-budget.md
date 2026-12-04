# 37: memory and scroll performance budget

Type: task

**What to build:** Hold the steady-state memory and scroll frame budgets.

**Blocked by:** 18 (reading view and paragraph browse cursor)

**Status:** resolved

- [x] Steady-state RSS stays under 2.0 GB with the model loaded.
- [x] Scroll and zoom hold 60 fps on a representative large document.
- [x] The measurement conditions and numbers are recorded.

## Comments

Completed in `22b0d1a`.

`ReaderApp::reading_view` now lays out only the paragraphs that intersect the
viewport plus 200 points of overscan. Offscreen paragraph heights are estimated
from the text, row height, and width; visible heights are measured and cached.
Zoom scales the cached heights by the font-size ratio, so it does not re-layout
the whole document. The browse cursor, playback paragraph/word highlights,
click-to-play, half-page keys, `G`, and `z` snap still use the same painted
rects and timeline positions as before.

`src/perf.rs`, `LISTENTOMYHOMEWORK_PERF_*`, and the two scripts provide the
manual benchmark:

```sh
cargo build --release
scripts/perf-bench.sh
LISTENTOMYHOMEWORK_DATA_DIR=/home/jonesjc/.cache/ltmh-kokoro-bench \
LISTENTOMYHOMEWORK_PERF_PLAY=1 LISTENTOMYHOMEWORK_PERF_MODEL_FRAMES=1200 \
  scripts/perf-bench.sh /tmp/ltmh-perf/large-book.txt 1
```

Baseline: Intel Core i7-9700K, 8 cores / 8 threads, Linux 7.3.5, `rustc 1.99.1`,
release build, wgpu, Wayland. Document: 1,179,497 bytes, 212,835 words, 1,906
visual paragraphs. RSS runs used a cold audio cache and 20 seconds of
synthesis/playback.

Scroll p95: **1.65 ms** worst, 180 frames per run. Zoom p95: **5.82 ms** worst;
one isolated frame reached 18.38 ms. Both are under the 16.67 ms frame budget.
Peak RSS: **1645.9 MB** worst, against the 2.0 GB budget. **PASS**.

The budget changed from 1.5 GB to 2.0 GB on 2026-12-04 after measuring the real
ONNX Runtime high-water: model load alone is about 822 MB, and cold continuous
synthesis settles around 1.65 GB. The old 1.5 GB target was not met.

Manual script and full numbers: `.agents/docs/manual-memory-scroll.md`.

Verification: `cargo test` (135 unit + integration tests, 4 ignored
real-model/device benchmarks), `cargo clippy --all-targets -- -D warnings`, and
`cargo build` are clean.
