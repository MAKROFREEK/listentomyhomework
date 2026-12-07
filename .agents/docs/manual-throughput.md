# Manual: Kokoro throughput and inference threads

This benchmark needs the verified Kokoro assets and a release build. It is
ignored by the default test suite and does not need an audio device.

## Setup

Use the disk-backed verified assets on the baseline machine.

```sh
LISTENTOMYHOMEWORK_DATA_DIR=/home/jonesjc/.cache/ltmh-kokoro-bench \
  cargo test --release --test throughput -- --ignored --nocapture
```

The test warms the model once, then runs two measured rounds over three
representative blocks at 1.0x speed with the default voice blend. Each round
synthesizes about 33 seconds of audio. The real-time factor is audio seconds
divided by wall seconds; the test fails below 2x.

Set `LISTENTOMYHOMEWORK_THREADS` to override the intra-op thread count for a
one-off measurement, for example `LISTENTOMYHOMEWORK_THREADS=4`.

## Baseline

- Machine: Intel Core i7-9700K, 8 physical cores / 8 threads, Linux 7.3.5
- Toolchain: `rustc 1.99.1`
- Build: `--release`
- ONNX Runtime: `ort` 2.0.0-rc.15, CPU provider
- Assets: ext4 at `/home/jonesjc/.cache/ltmh-kokoro-bench`
- Intra-op threads: 7 (physical cores minus one, no static cap)

## Measurement

```text
threads=7 round=1 audio=32.85s wall=6.55s rtf=5.02x
threads=7 round=2 audio=32.85s wall=6.29s rtf=5.22x
test kokoro_sustains_two_times_real_time ... ok
```

Sustained real-time factor: **5.02x-5.22x**, against a 2x budget. **PASS**.

## Thread setting

The physical-core default is `physical cores - 1`, never below 1 and with no
static cap. The resolved value is, in order: `LISTENTOMYHOMEWORK_THREADS`, the
saved `inference_threads` setting, then the default.

Manual check:

1. Open **Menu → Settings**.
2. The **Performance** section shows the computed default, 25/50/75/100%
   presets of the usable pool, and the active session value after the player
   has loaded the model.
3. Open **Advanced** and move the slider, which runs from 1 to the usable pool.
   Restart the app. Reopen Settings: the chosen value is still selected, proving
   it was written to `library.db` under the `settings` table.
4. Click a preset and restart: the preset is selected again.
5. Start playback. **Active in this session** matches the configured value
   (unless `LISTENTOMYHOMEWORK_THREADS` overrides it).

A thread change applies the next time the model loads; changing it during
playback does not restart the existing inference thread.
