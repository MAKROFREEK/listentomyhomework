# Manual: Kokoro ONNX synthesis smoke

The smoke test needs the real model and voice assets, so it is marked
`#[ignore]` and never runs in the default offline test suite.

```sh
export LISTENTOMYHOMEWORK_DATA_DIR=/tmp/ltmh-kokoro-smoke
cargo run --example download_kokoro
cargo test --test kokoro_smoke -- --ignored --nocapture
cargo test --test tts_worker_smoke -- --ignored --nocapture
```

Pass criteria:

1. The example downloads nine assets and prints `assets verified and ready`.
2. `ModelStore::verify()` passes before the session is built.
3. The smoke test loads the ONNX graph on CPU and returns:
   - 18 duration frames for 16 input phonemes plus two pad tokens;
   - a non-empty, finite `f32` waveform;
   - exactly `sum(durations) * 600` samples at 24 kHz.
4. The waveform is at least 0.1 seconds long.
5. `tts_worker_smoke` synthesizes one real block, writes it as 24 kHz mono
   FLAC, returns at least eight timed words, and replays the same bytes and
   timing from the cache with `cache_hit = true`.

Record the machine, ONNX Runtime version from `Cargo.lock`, waveform seconds,
and elapsed wall time in ticket 24 for the model smoke and ticket 27 for the
worker smoke.
