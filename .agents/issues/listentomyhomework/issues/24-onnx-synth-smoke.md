# 24: ONNX Runtime CPU synthesis smoke

Type: task

**What to build:** Load the Kokoro model on CPU and synthesize a fixed input into a waveform with duration output.

**Blocked by:** 23 (Kokoro model and voice download)

**Status:** resolved

- [x] The model loads through the ONNX Runtime adapter on CPU.
- [x] A fixed input returns a waveform and per-token or per-phoneme durations.
- [x] f32 is the baseline precision.
- [x] Asset verification runs before model load.

## Comments

Completed in `eddbdfb`.

`kokoro::KokoroModel` verifies every pinned asset through `ModelStore::verify()`
before touching ONNX Runtime. It then builds one process-wide `ort` environment,
loads `kokoro/model.onnx` with the CPU execution provider and graph
optimization level 3, and keeps the session for inference. `f32` style and speed
inputs produce an `f32` waveform; durations come back as `i64` frames.
`Synthesis` rejects empty waves, wrong duration counts, and a sample count that
does not equal `sum(durations) * 600` at 24 kHz.

`load_voice_row` reads one 256-float style row from a pinned voice pack. Fixed
smoke input: 16 phoneme ids plus two pad sentinels, `af_alloy` row 16, speed 1.0.

Measured on Intel i7-9700K, 8 CPU threads, debug build, ORT 2.0.0-rc.15:

- model load and optimization: 15.59 s;
- synthesis: 297 ms for 2.050 s of audio (RTF 0.145);
- waveform: 49,200 samples;
- durations: `[13, 2, 3, 3, 2, 2, 2, 2, 1, 3, 3, 2, 3, 2, 5, 5, 19, 10]`.

The load time is a debug-build measurement and is covered by the later latency
tickets, not this smoke ticket.

Default `cargo test` stays offline: the real-model test is
`#[ignore]`d in `tests/kokoro_smoke.rs`, and unit tests cover input validation,
voice-row decoding, and the verify-before-load order. The background download
from ticket 23 was interrupted and resumed correctly during this check.

Verification: `cargo test` (80 unit + 1 integration), `cargo clippy
--all-targets -- -D warnings`, and `cargo build` are clean. Manual steps are in
`.agents/docs/manual-kokoro-smoke.md`.
