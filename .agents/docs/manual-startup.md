# Manual: cold start

Cold start is measured from main entry to the first painted frame on a real
display. The app does not need the Kokoro model, a document, or an audio device
for this benchmark.

## Setup

```sh
cargo build --release
scripts/startup-bench.sh
```

Each run sets `LISTENTOMYHOMEWORK_STARTUP_TRACE=1`. The app prints:

```text
startup first-frame: <ms>; model loaded: <true|false>
```

and then closes, so the script can time the whole process. `model loaded` must
be `false`; startup only opens `library.db`, reads settings and recents, and
checks whether the model assets exist.

The script also prints process wall time from spawn to exit. That is an upper
bound: it includes process loading, first frame, and shutdown. The first-frame
number is the one compared with the 300 ms budget.

## Baseline

- Machine: Intel Core i7-9700K, 8 physical cores / 8 threads, Linux 7.3.5
- Toolchain: `rustc 1.99.1`
- Build: `--release`, wgpu renderer
- Display: X11 `:0` / Wayland `wayland-1`
- App data: existing `library.db` with recents; no document open
- OS page cache: warm for the binary and its libraries

## Measurements

Three sequential release runs:

| Run | First frame | Process wall | Model loaded |
|---|---|---|---|
| 1 | 190.7 ms | 246 ms | no |
| 2 | 182.1 ms | 238 ms | no |
| 3 | 175.9 ms | 229 ms | no |

Median first frame: **182.1 ms**. Worst first frame: **190.7 ms**. Worst process
wall, including shutdown: **246 ms**.

## Result

- Cold start: **PASS**. Worst first frame is 190.7 ms against 300 ms, and even
  the full process wall stays under 300 ms.
- Kokoro model load: **not on the startup path**. The first frame reports
  `model loaded: false`; the model is constructed only by
  `ReaderApp::ensure_player` on the first Play.
- Documents: recents are read from SQLite by metadata only; file contents are
  parsed only after Open or a recents click.

A true cold-disk run would need the page cache dropped. This baseline is warm,
matching the latency benchmark convention, so keep the distinction when
comparing machines.
