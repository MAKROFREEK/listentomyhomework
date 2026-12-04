# 36: cold start budget

Type: task

**What to build:** Keep cold start under the v1 budget without loading the model or a document eagerly.

**Blocked by:** 13 (egui application shell), 15 (recents, open dialog, and empty state)

**Status:** resolved

- [x] Cold start is under 300 ms on the baseline machine.
- [x] Startup does not load the Kokoro model.
- [x] The measurement script and number are recorded.

## Comments

Completed in `f0fa64f`.

- `ReaderApp::new_with_startup` accepts an optional main-entry clock.
  `LISTENTOMYHOMEWORK_STARTUP_TRACE=1` makes the first frame print
  `startup first-frame: <ms>; model loaded: <bool>` and close the window.
- `scripts/startup-bench.sh` runs the release binary three times, records the
  first-frame line, and also prints process wall time from spawn to exit.
- Startup work is unchanged: `start_app` resolves app data, checks model asset
  presence without loading ONNX, opens `library.db`, reads the thread setting,
  and reads recents metadata. The Kokoro model is still constructed only by
  `ReaderApp::ensure_player` on the first Play.

Baseline: Intel Core i7-9700K, 8 cores / 8 threads, Linux 7.3.5, `rustc 1.99.1`,
release build, wgpu, X11 `:0` / Wayland `wayland-1`, existing `library.db`, no
document open, warm OS page cache.

Three sequential release runs:

| Run | First frame | Process wall | Model loaded |
|---|---|---|---|
| 1 | 190.7 ms | 246 ms | no |
| 2 | 182.1 ms | 238 ms | no |
| 3 | 175.9 ms | 229 ms | no |

Median first frame: **182.1 ms**. Worst first frame: **190.7 ms**. Worst process
wall including shutdown: **246 ms**. **PASS** against 300 ms.

Command:

```sh
cargo build --release
scripts/startup-bench.sh
```

Manual script and full details: `.agents/docs/manual-startup.md`.

Verification: `cargo test` (130 unit + integration tests, 4 ignored
real-model/device benchmarks), `cargo clippy --all-targets -- -D warnings`, and
`cargo build` are clean.
