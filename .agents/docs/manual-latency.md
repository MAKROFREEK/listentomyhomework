# Manual: first-audio and cached-paragraph latency

This benchmark needs the verified Kokoro assets, a release build, and a working
audio output device. It is ignored by the default test suite.

## Setup

Use disk-backed assets rather than a tmpfs copy. On the baseline machine the
verified assets live at `/home/jonesjc/.cache/ltmh-kokoro-bench`.

```sh
LISTENTOMYHOMEWORK_DATA_DIR=/home/jonesjc/.cache/ltmh-kokoro-bench \
  cargo test --release --test audio_latency -- --ignored --nocapture
```

Run the command once per cold sample. The test creates a fresh audio cache, so
every process run includes asset verification, ONNX session load, first
synthesis, and the 400 ms prebuffer. The cached samples run in the same process
after the first block is cached.

## Baseline

- Machine: Intel Core i7-9700K, 8 cores / 8 threads, Linux 7.3.5-arch1-1
- Toolchain: `rustc 1.99.1`
- Build: `--release`
- ONNX Runtime: `ort` 2.0.0-rc.15
- Assets: ext4 at `/home/jonesjc/.cache/ltmh-kokoro-bench`
- OS page cache: warm; application cache and ONNX session: cold
- Audio: default output device

## Measurements

Three sequential release runs:

| Run | Audio open | Model load | Start to first audio | Cold total | Cached median | Cached max |
|---|---|---|---|---|---|---|
| 1 | 160.0 ms | 2352.0 ms | 1239.7 ms | 3751.7 ms | 10.6 ms | 11.2 ms |
| 2 | 23.3 ms | 2423.6 ms | 1389.6 ms | 3836.6 ms | 10.7 ms | 10.9 ms |
| 3 | 13.5 ms | 2312.0 ms | 1253.9 ms | 3579.4 ms | 10.6 ms | 11.3 ms |

Median cold total: **3751.7 ms**. Worst cached sample: **11.3 ms**.

## Result

- Cached paragraph: **PASS**. Five starts stayed around 10-11 ms, far under the
  150 ms budget.
- Cold first audio: **ACCEPTED**. The median is 3.75 s. The original 1.5 s
  budget was closed by the maintainer in December 2026, so this is no longer a
  v1 gate. The dominant stage is model load at about 2.35 s. Audio-device open
  and first synthesis add roughly 1.25-1.4 s.

Keep this measurement as a regression baseline. Any later model-load or startup
optimisation should rerun this script and replace the numbers above.
