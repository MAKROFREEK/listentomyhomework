# 34: first-audio and cached-paragraph benchmarks

Type: task

**What to build:** Measure and record the audio latency budgets.

**Blocked by:** 28 (playback paragraph and word highlights)

**Status:** resolved

- [ ] First audio is at most 1.5 seconds from a cold start on the baseline machine.
- [x] A cached paragraph starts in under 150 ms.
- [x] The measurement script and numbers are recorded.
- [x] A regression outside budget is reported.

## Comments

Completed in `b56fce9`.

`PlaybackPlayer::position_seconds` now exposes consumed output frames so the
benchmark waits for audible progress instead of the `Playing` state. The new
ignored test `tests/audio_latency.rs` measures:

- cold first audio: timer starts before `AudioOutput::open`, then includes asset
  verification/model load, worker spawn, first synthesis, and the 400 ms
  prebuffer;
- cached paragraph: model already loaded, audio cache populated, timer from
  `PlaybackPlayer::start` to the first consumed output frame, five samples.

Baseline: Intel Core i7-9700K, 8 cores / 8 threads, Linux 7.3.5, `rustc 1.99.1`,
`ort` 2.0.0-rc.15, release build, disk-backed assets on ext4. The OS page cache
was warm; application cache and ONNX session were cold.

Three sequential release runs:

| Run | Audio open | Model load | Start to audio | Cold total | Cached median | Cached max |
|---|---|---|---|---|---|---|
| 1 | 160.0 ms | 2352.0 ms | 1239.7 ms | 3751.7 ms | 10.6 ms | 11.2 ms |
| 2 | 23.3 ms | 2423.6 ms | 1389.6 ms | 3836.6 ms | 10.7 ms | 10.9 ms |
| 3 | 13.5 ms | 2312.0 ms | 1253.9 ms | 3579.4 ms | 10.6 ms | 11.3 ms |

- Cached paragraph: **PASS**. Worst sample is 11.3 ms against 150 ms.
- Cold first audio: **FAIL**. Median is 3751.7 ms against 1.5 s. Model load is
  the dominant stage at about 2.35 s; audio open plus first synthesis add about
  1.25–1.4 s.
- The cold miss is reported as a regression, not tuned inside this benchmark
  ticket. Model-load or startup optimisation should rerun this script.

Command:

```sh
LISTENTOMYHOMEWORK_DATA_DIR=/home/jonesjc/.cache/ltmh-kokoro-bench \
  cargo test --release --test audio_latency -- --ignored --nocapture
```

Manual script and full details: `.agents/docs/manual-latency.md`.

Verification: `cargo test` (125 unit + 4 integration tests, 4 ignored
real-model/device tests), `cargo clippy --all-targets -- -D warnings`, and
`cargo build` are clean.
