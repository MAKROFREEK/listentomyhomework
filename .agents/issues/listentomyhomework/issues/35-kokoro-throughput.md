# 35: Kokoro throughput and thread configuration

Type: task

**What to build:** Meet the real-time-factor budget and expose inference thread configuration.

**Blocked by:** 27 (TTS worker with audio cache integration)

**Status:** resolved

- [x] Kokoro sustains at least 2x real-time factor on the baseline machine.
- [x] Intra-op threads default to physical cores minus one, capped at 8.
- [x] The thread count is configurable and recorded in settings.
- [x] The throughput measurement is recorded.

## Comments

Completed in `8187e3a`.

- `kokoro::default_intra_threads` counts physical cores from unique
  `(physical id, core id)` pairs in `/proc/cpuinfo`, subtracts one, and clamps to
  `1..=8`. It falls back to the reported `cpu cores` value, then the logical core
  count, when topology ids are unavailable.
- `kokoro::resolve_intra_threads` applies precedence:
  `LISTENTOMYHOMEWORK_THREADS`, then the saved setting, then the physical-core
  default.
- `KokoroModel::load_with_threads` and
  `KokoroSynthesizer::from_data_with_threads` accept the resolved count.
  `KokoroModel::load` keeps the old default-resolving behaviour for tests and
  smoke benchmarks.
- `Library::setting`/`set_setting` add the settings read/write seam.
  `Library::inference_threads`/`set_inference_threads` persist the count under
  `inference_threads`; malformed or missing values read as unset.
- The Settings window gained a **Performance** section with a 1–64 thread
  slider, the computed default, the active session value, and **Use default
  thread count**. Changes persist to `library.db` and apply the next time the
  model loads.
- The new ignored `tests/throughput.rs` synthesizes three representative blocks
  for two measured rounds after a warm-up and fails below 2x.

Baseline: Intel Core i7-9700K, 8 physical cores / 8 threads, Linux 7.3.5,
`rustc 1.99.1`, `ort` 2.0.0-rc.15, release build, disk-backed assets on ext4.
The resolved count was 7.

```text
threads=7 round=1 audio=32.85s wall=5.58s rtf=5.89x
threads=7 round=2 audio=32.85s wall=5.47s rtf=6.01x
```

Sustained real-time factor: **5.89x-6.01x** against the 2x budget. **PASS**.

Command:

```sh
LISTENTOMYHOMEWORK_DATA_DIR=/home/jonesjc/.cache/ltmh-kokoro-bench \
  cargo test --release --test throughput -- --ignored --nocapture
```

Manual script and full details: `.agents/docs/manual-throughput.md`.

Verification: `cargo test` (130 unit + integration tests, 4 ignored
real-model/device benchmarks), `cargo clippy --all-targets -- -D warnings`, and
`cargo build` are clean.
