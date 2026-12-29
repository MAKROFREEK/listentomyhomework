# listentomyhomework

**A read-aloud reader for PDF, EPUB, Markdown, and plain text.**
Built in Rust, it speaks with Kokoro-82M on your CPU and highlights the words as
they play.

![License](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)
![Rust](https://img.shields.io/badge/rust-1.99.1-orange)
![Version](https://img.shields.io/badge/version-0.2.0-green)
![Platform](https://img.shields.io/badge/platform-linux%20%7C%20macOS%20arm64%20%7C%20Windows%20x86__64-lightgrey)

[Why](#why) · [Features](#features) · [Screenshots and demo](#screenshots-and-demo) · [How it works](#how-it-works) · [Performance](#performance) · [Storage](#storage) · [Installation](#installation) · [Package a Linux release](#package-a-linux-release) · [Keybindings](#keybindings) · [Development](#development) · [Status](#status) · [License](#license)

## Why

The idea came from having ADHD, a constant hunger to learn, and always wishing
someone would just read to me so I could follow along because staring at a flat,
lifeless page feels like rubbing sandpaper directly onto my brain.

So this reads the page for you, follows along word by word, and gets out of the
way when you want to drive.

## Features

- **Four formats.** PDF, EPUB 2/3, Markdown, and plain text; scanned PDF pages
  render as images (no reading support, nor is it planned).
- **Local read-aloud.** Kokoro-82M runs on the CPU through ONNX Runtime. The
  spoken paragraph and word are highlighted as audio is consumed, and clicking a
  passage jumps there. No cloud, no account, no network after the model download.
- **Snappy replay.** Synthesized audio is cached as FLAC blocks; a cached
  paragraph starts in roughly 10 ms.
- **Vim-style navigation.** `j`/`k`, `w`/`b`, `g`/`G`, `[`/`]`, all
  remappable. | **Standard keybinds are on the way if vim navigation isn't your cup of tea.**
- **Faithful structure.** PDF columns, headings, verse stanzas, page-break
  stitching, and repeated header/footer/footnote removal are reconstructed
  before speech. EPUBs render semantically without a browser engine.
- **Reading and library basics.** Chapters and nested contents, bookmarks with
  resilient anchors, search, drag selection and copy, recents, and content-hash
  re-linking.
- **Comfort.** Centred page cards, light and dark page themes, content zoom,
  fullscreen, and virtualized scrolling for very large documents.
- **Voice control.** An eight-voice default blend, any single voice, or a custom
  weighted blend; playback speed from 0.50× to 2.00×.

## Screenshots and demo

<!-- TODO(maintainer): add hero screenshot and demo video/GIF here. -->

_Coming soon._

## How it works

`listentomyhomework` is an `egui`/`eframe` app rendered with wgpu. Text and
Markdown share a document model; PDFs use PDFium for text, character geometry,
rendering, and outlines; EPUBs are unpacked into semantic display blocks.
Paragraphs are normalized, de-hyphenated, and split into speakable blocks with
stable word ranges.

`misaki-rs` converts English text to Kokoro phonemes, and the ONNX graph returns
a waveform plus duration frames. Those frames become word timings without a
second alignment model. Audio is cached as checksummed 24 kHz mono FLAC, decoded
ahead of the playhead, and played through `cpal`; highlights follow consumed
frames. A SQLite library stores recents, bookmarks, settings, and keybindings.
PDFium is bundled in release packages; ONNX Runtime is statically linked.

## Performance

Measured on the development machine with a release build. Budgets come from the
performance sign-off in `.agents/docs/perf-signoff.md`.

| Measurement | Result | Budget |
|---|---|---|
| Cold start to first frame | 206.9 ms median / 253.1 ms worst | 300 ms |
| Sustained synthesis | 5.9–6.0× real time (7 threads) | 2× |
| Cached paragraph start | ~10–11 ms | 150 ms |
| Cold first audio | ~3.75 s | accepted; not a v1 budget |
| Scroll frame p95 | 1.36 ms | 16.67 ms |
| Zoom frame p95 | 5.59 ms | 16.67 ms |
| Peak RSS (model loaded, cold playback) | ~1.65 GB | 2.0 GB |

Cold first audio is mostly model load (~2.35 s). Once the model is warm,
playback is fast. The original 1.5 s budget was relaxed in favor of shipping;
the measurement is kept for regression tracking.

## Storage

There is no pre-generated audiobook. Audio is synthesized on demand and cached
only for the material you actually play.

| Item | Size | Notes |
|---|---|---|
| Source document | KB–MB | 100 MB PDFs are handled; pages are extracted lazily |
| Kokoro model + voices | ~315 MiB (~330 MB) | one-time download from **Settings > Model** |
| Loaded model in RAM | ~822 MB | held while the app is running |
| Parsed-text cache | small | keyed by content hash; corrupt entries regenerate |
| Synthesized audio cache | 24 kHz mono FLAC | grows with listened content; clear it in **Settings > Playback** |

App data lives under `~/.local/share/listentomyhomework/` on Linux. Override it
with `LISTENTOMYHOMEWORK_DATA_DIR`.

## Installation

| Platform | Status |
|---|---|
| Linux x86_64 | Supported and packaged; a workflow builds, smoke-tests, and attaches a tarball on `v*` tags. Requires glibc 2.39 (Ubuntu 24.04) or newer |
| macOS arm64 | Best-effort and ad-hoc signed; a workflow builds and attaches a zip on `v*` tags. Intel Macs are not supported. See [macOS](#macos) |
| Windows x86_64 | Best-effort and unsigned; a workflow builds and attaches a zip on `v*` tags. Requires no separate installer, but SmartScreen warns on first launch. See [Windows](#windows) |

### Linux

#### From a release tarball (recommended)

Download `listentomyhomework-<version>-linux-x86_64.tar.gz` and its `.sha256`
from [Releases](https://github.com/MAKROFREEK/listentomyhomework/releases), then:

```sh
sha256sum -c listentomyhomework-*.tar.gz.sha256
tar -xzf listentomyhomework-*.tar.gz
./listentomyhomework-*/listentomyhomework
```

The extraction directory holds the binary, `libpdfium.so` beside it, `LICENSE`,
`THIRD_PARTY_NOTICES.md`, licence files, and a `VERSION` file. Nothing is
installed system-wide: run it from where you unpacked it, or move the whole
directory elsewhere. You need glibc 2.39 or newer, an audio output device, and
the Vulkan or GL drivers your desktop already ships.

#### From source

```sh
git clone https://github.com/MAKROFREEK/listentomyhomework.git
cd listentomyhomework

sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  build-essential pkg-config xvfb \
  libasound2-dev libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev \
  libx11-dev libxcursor-dev libxi-dev libxrandr-dev libxinerama-dev \
  libvulkan1 mesa-vulkan-drivers libgl1-mesa-dri

scripts/install-pdfium.sh
export LISTENTOMYHOMEWORK_PDFIUM="$PWD/target/pdfium/lib/libpdfium.so"
cargo run --release
```

The apt list is for Debian/Ubuntu; substitute your distribution's package names
elsewhere. This needs Rust 1.99.1, pinned by `rust-toolchain.toml`.
`scripts/install-pdfium.sh` downloads and verifies the pinned Linux x64 PDFium
build. Release builds do not search the development PDFium install, hence the
export.

A debug build (`cargo run`) finds PDFium automatically, but it loads the Kokoro
model synchronously on first Play, which can freeze the window. Prefer release
builds for real reading.

#### First run

Open **Settings > Model**, download the Kokoro model and voices (~315 MiB, the
only download), then open a document with `o`.

### macOS

Best-effort, Apple Silicon only. Download
`listentomyhomework-<version>-macos-arm64.zip` from
[Releases](https://github.com/MAKROFREEK/listentomyhomework/releases), then
clear the quarantine flag before opening it:

```sh
unzip listentomyhomework-*-macos-arm64.zip
xattr -dr com.apple.quarantine ListenToMyHomework.app
open ListenToMyHomework.app
```

The bundle carries an ad-hoc signature, not a Developer ID, so Gatekeeper
blocks the first launch without that step. `libpdfium.dylib` lives inside the
app; nothing else needs installing.

Scope for v1:

- arm64 only. The prebuilt ONNX Runtime ships no `x86_64-apple-darwin` build,
  so Intel Macs cannot run this.
- Ad-hoc signed. Notarization and Developer ID signing are not release gates.
- ONNX Runtime is statically linked with the CoreML provider.
- Requires macOS 11 or newer.

See `.agents/docs/manual-macos-package.md` for the packaging and smoke-test
procedure.

### Windows

Best-effort and unsigned. There is no installer: download
`listentomyhomework-<version>-windows-x86_64.zip` from
[Releases](https://github.com/MAKROFREEK/listentomyhomework/releases), extract
it, and run `listentomyhomework.exe`. Keep `pdfium.dll` and any bundled `.dll`
files beside the executable.

Windows SmartScreen warns because the build carries no code signature. Choose
**More info**, then **Run anyway**. Verify the `.sha256` file first if you want
to check the download.

Scope for v1:

- x86_64 only.
- Unsigned. Code signing is not a release gate.
- Building from source needs the Visual Studio C++ build tools and
  `scripts/install-pdfium.ps1`.
- ONNX Runtime is linked statically with the DirectML provider; no
  `onnxruntime.dll` ships.
- Requires an x86_64 CPU with AVX (any CPU from roughly 2011 onward). The
  prebuilt ONNX Runtime is compiled with AVX, so the app dies with an illegal
  instruction on CPUs without it — including some virtual machines whose CPU
  model does not expose AVX.
- Verified manually on a Windows x86_64 virtual machine and a physical machine.
  Hardware beyond those two is untested.

See `.agents/docs/manual-windows-package.md` for the packaging and smoke-test
procedure.

## Keybindings

| Keys | Action |
|---|---|
| `j` / `k` | Next / previous paragraph |
| `w` / `b` / `e` | Next word / previous word / end of word |
| `g` / `G` | First / last paragraph |
| `0` / `$`, `Ctrl+d` / `Ctrl+u` | Line start / end, half-page down / up |
| `[` / `]`, `c` | Previous / next chapter, Contents sidebar |
| `/`, `n` / `N` | Search, next / previous match |
| `m`, `z` | Toggle bookmark, snap view to spoken word |
| `Space` / `Enter` | Play-pause / restart paragraph |
| `h` / `l` | Seek back / forward |
| `,` / `.` | Slower / faster (0.50×–2.00×) |
| `+` / `-` / `Ctrl+0` | Zoom in / out / reset |
| `t`, `f`, `o` | Theme, fullscreen, open document |
| `Ctrl+C`, `Esc` | Copy selection, clear cursor / close overlay |
| `Shift+?`, `q` | Show bindings, quit |

All bindings are remappable in **Settings > Keybinds**.

## Development

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Tests are offline by default. PDF fixture tests print a skip line and return
when PDFium is absent; real-model synthesis and latency tests are ignored unless
you opt in.

Useful fixtures and scripts:

- `tests/fixtures/manual-reading.txt` — small chaptered text fixture.
- `tests/fixtures/epub/` and `tests/fixtures/pdf/` — deterministic documents.
- `scripts/startup-bench.sh`, `scripts/perf-bench.sh`, and
  `scripts/make-perf-doc.sh` — startup, scroll, zoom, and RSS benchmarks.
- `scripts/make-epub-fixtures.py` and `scripts/make-pdf-perf-doc.sh` —
  regenerate fixtures.

Project notes, specs, and manual test scripts live in `.agents/`.

## Status

Version 0.2.0, early but usable. Linux x86_64 is the supported target; the
macOS/Windows CI work is still open. Cold-audio latency is still measured and
tuned, but it is no longer a release gate.

## License

GPL-3.0-or-later. See `LICENSE`.

Bundled and runtime components: Kokoro-82M model and voices (Apache-2.0), ONNX
Runtime (MIT), PDFium (BSD-3-Clause), and Liberation Serif (SIL Open Font
License 1.1). Full notices are in `THIRD_PARTY_NOTICES.md` and **Menu > About**.
