# listen to your homework — desires

Rust, local-first, PDF/EPUB/MD/TXT GUI reader with Kokoro TTS, faithful paragraph read-aloud, Vim-style keys.

## Goals
- Faster/snappier than OpenReader: no browser/Next/NATS/S3/Postgres/worker hops in normal use.
- Local single-user desktop app. No auth, no multi-user, no cloud control plane.
- Read and speak documents with natural Kokoro voices, word-level highlight, low-latency playback.
- Absolute performance while maintaining natural TTS.

## Non-goals (v1)
- No auth/multi-user/accounts.
- No audiobook export, no document preview pipeline, no NATS/S3/Postgres/Electron.
- No PDF layout ONNX/PP-DocLayoutV3 in v1 (geometric extraction first).
- No Whisper/forced alignment; word timing comes from Kokoro duration output.
- No scanned-PDF OCR/conversion. If page has no extractable text: show image + "No text on this page"; if zero text pages: "No text found".
- No whole-book pre-generation.
- No library-wide full-text search in v1 (in-document search yes).
- No GPU acceleration in v1: no CUDA/CoreML/DirectML/ROCm execution providers, no GPU build path or GPU runtime docs.
- No Windows code signing blocking v1.

## License / Project
- License: **GPL v3 or equivalent** (compatible with vendored GPL components as needed; keep provenance/SHA-256 for bundled assets).
- App/binary/crate name: **`listentomyhomework`**. `poopdf` was the old first attempt; do **not** preserve it.
- Target repo directory remains `~/Documents/Vault/1_projects/listentoyourhomework` (existing scaffold); the product name is `listentomyhomework`.
- Empty library: recents/open prompt.

## Platform / Stack
- **Language**: Rust (edition 2024, existing scaffold).
- **GUI**: `egui` + `wgpu`.
- **Platforms**: cross-platform goal; **Linux-first v1 release**. macOS/Windows CI best-effort.
- **PDF engine**: PDFium via `pdfium-render` + prebuilt binaries, behind `PdfEngine` trait. BSD-3 friendly; character boxes for highlight; app owns paragraph/reading-order heuristics.
- **EPUB/HTML/TXT/MD**: Rust parsers/render pipeline appropriate for egui (specific crate choice TBD; keep format handling behind traits).
- **DB**: SQLite via `rusqlite` (bundled), WAL, one connection, prepared statements. Source of truth for library, recents, bookmarks, positions, settings, keybinds.
- **Config**: no hand-edited config file in v1; SQLite source of truth. Export/import settings later optional.
- **Audio output**: `cpal`/`rodio` stack (implementation detail) with dedicated output thread; decode thread; one Kokoro ONNX inference thread.

## Formats (day one)
- EPUB, TXT, Markdown, PDF (text PDFs only).

## Library / Persistence
- **Reference-in-place**: store absolute path + content hash + metadata; do not copy source files. Moving file breaks entry; offer re-link prompt.
- Cache parsed/text/audio under app data dir, keyed by content hash.
- **App data layout** (platform equivalents):
  - Linux: `~/.local/share/listentomyhomework/`
  - `library.db` — docs, recents, bookmarks, positions, settings, keybinds.
  - `cache/parsed/` — content-addressed parsed/extracted text by `sha256(file bytes)`.
  - `cache/audio/` — FLAC blocks keyed by `(content_hash, text_block_hash, voice_string, speed, segmentation_version)`.
  - `models/` — Kokoro ONNX + voice/style assets + SHA-256 manifest.
- **Clear audio cache**: wipes audio only; parsed/model/library intact.
- Corrupt cache: regenerate, never crash.

## PDF Text Extraction / Reconstruction
- Geometric only v1. No ML layout model.
- Use PDFium character boxes + page text; cluster chars -> lines by baseline, lines -> paragraphs by indent/gap/font-size.
- **Reading order**: tagged-PDF structure tree first when present; fallback to geometric column/gutter detection (read each column fully before next).
- **Scanned/mixed**: per-page. Image page renders image + "No text on this page". Text pages readable. Whole-doc error only when zero pages have extractable text.
- **Defaults**: de-hyphenate across line breaks; join wrapped lines; expand ligatures (`ﬁ`->`fi`); normalize quotes/dashes; stitch paragraphs across page breaks when sentence continues; drop rotated text and watermark-sized text; mojibake/unmapped-heavy page -> "text layer unreadable", do not narrate garbage.
- **Skip by default**: repeated headers/footers/page numbers, footnote blocks/superscripts, table cell text, figure/axis labels. Expose "read tables/figures" toggle later.
- **Verse/poetry**: detect many short lines with consistent left margin + stanza gaps; preserve line breaks/read line-by-line. Otherwise prose join.

## Text Segmentation / TTS Rules
- Port OpenReader core paragraph-reading behavior; drop provider/PDF-specific variants not needed locally.
- **Visual paragraph**: UI/navigation unit (`j/k`, click-to-play paragraph, paragraph highlight). 
- **TTS block**: synthesis/cache unit, capped ~450 chars, split at sentence/punctuation boundaries. One visual paragraph may own 1..N TTS blocks.
- Sentence splitting, quoted-dialogue merge, punctuation-aware chunking.
- Citation + bracket skipping; added pauses (configurable later if exposed; internal defaults ok).
- Normalization for speech; alignment remap to source offsets.
- **Segmentation version** in cache key; changing rules invalidates audio cache safely.

## Kokoro / Voice / Timing
- **Hybrid implementation**: thin `ort` ONNX Runtime integration + duration-exported Kokoro graph + vendored/adapted Rust G2P crates (prefer `optimized-kokoro` G2P where license-compatible; GPLv3 project allows GPL components, track licenses).
- **No exposed duration in public graph**: use OpenReader-style duration-exported graph (or equivalent export) so model returns waveform + per-token/per-phoneme durations. Pin asset SHA-256.
- **Word timing**: derive from Kokoro duration frames/token spans; no Whisper, no forced alignment.
- **English first**: wire G2P trait so adding languages is data/redesign-light, but ship English-first.
- **Default voice blend** (normalized): `af_alloy(0.13)+af_heart(0.13)+af_sarah(0.13)+am_eric(0.13)+am_fenrir(0.13)+am_liam(0.13)+am_michael(0.13)+am_onyx(0.13)`. All Kokoro American English voices.
- **Voice menu**: default blend ships active; any single voice or blend string is selectable as an override. Cache key includes voice string + speed.
- **Model delivery**: download on first use with size/license/progress modal; no silent multi-hundred-MB download. Pinned SHA-256, resumable.
- **Precision**: f32 baseline v1; benchmark int8 quantization (QDQ/static) later for speed/size without regressing naturalness. fp16 is not a CPU target.
- **Execution**: CPU-only. One dedicated inference thread; ONNX Runtime intra-op parallelism inside it, default `physical cores - 1` with no static cap, configurable. CPU inference meets the latency budget; no GPU execution provider.

## Audio Pipeline / Performance
- Per-block audio: 24 kHz mono FLAC on disk (or equivalent lossless/internal; final choice may optimize). Decode to PCM for output.
- **Startup latency targets**: first audio <150ms when paragraph cached. Cold first audio is not a v1 budget; measure it for regressions.
- **Playback readiness**: wait for 400 ms decoded audio before starting.
- **Generation window**: generate 6 blocks ahead; keep 2 decoded ahead; refill when under 2. Tune by measurement.
- **Seek**: cancels generation past target, prioritizes target block.
- **Speed**: pitch-preserved speed control (e.g. signalsmith-stretch or equivalent quality-preserving stretcher).
- **No CBR-MP3 streaming machine**; local queue of decoded clips is enough.

## Performance Budget (v1)
Measured on baseline CPU class: 8-core x86-64 (no AVX-512 assumption, Linux).
- Cold start < 300 ms.
- First PDF page visible < 1.5 s for 100 MB file.
- First audio < 150 ms cached paragraph. Cold first audio was relaxed from the original 1.5 s budget in December 2026; keep measuring it.
- Kokoro throughput >= 2x real-time factor on baseline hardware.
- 60 fps scroll/zoom.
- Steady-state RSS < 2.0 GB with model loaded.

## Reader UX / Visual Layers
- **Continuous vertical scroll**; no pagination v1. Word highlight by measured text positions; custom selection code.
- **Three visual layers**:
  1. **Browse cursor** — thin accent outline (remappable in settings). Moved by keyboard; does not move playback.
  2. **Playback paragraph highlight** — light blue (remappable).
  3. **Playback word highlight** — blue (remappable), follows audio timing.
- **Follow behavior**: `z` snaps view to spoken word. View does not auto-follow browse cursor moves; playback/cursor view behavior follows key semantics below.
- **Mouse/trackpad**: hover = faint outline only, never changes playback. Click word = seek and play from that word. Click paragraph = seek and play from paragraph start. Drag = text selection/copy (`Ctrl+C`). Wheel = plain scroll only, never touches playback.

## Transport / Cursor Semantics
- `j/k`: move browse cursor by paragraph.
- `w/b/e`: move browse cursor by word within paragraph/current text context.
- `h/l`: seek ±10s.
- Browse cursor movement never starts or moves playback. Playback starts only from an explicit play key or pointer action.
- `space`: play/pause toggle. When paused/idle and a browse cursor exists, starts playback from the cursor target (paragraph or word). When playing, pauses.
- `Enter`: play from the browse cursor/selection. Both `Space` and `Enter` are acceptable ways to start from the cursor; `Enter` always (re)starts from the cursor, `Space` toggles.
- `Esc`: clear selection/cursor, playback continues.
- `z`: snap view to spoken word.
- Playback highlight follows audio; browse cursor is independent.

## Keybinds (all remappable in Preferences)
Defaults from this document plus additions:

| Key | Action |
|---|---|
| `j` / `k` | Browse cursor down/up by paragraph |
| `w` / `b` / `e` | Browse cursor word forward/back/end within paragraph |
| `g` / `G` | Top / bottom |
| `Ctrl+d` / `Ctrl+u` | Half-page down/up |
| `+` / `-` / `0` | Zoom in/out/reset |
| `Ctrl+wheel` | Zoom |
| `h` / `l` | Seek -10s / +10s |
| `space` | Play/pause; starts from cursor when paused |
| `,` / `.` | Speed down/up |
| `t` | Toggle theme |
| `z` | Re-follow/snap to spoken highlight |
| `f` | Fullscreen |
| `q` | Quit |
| `Esc` | Clear selection/cursor |
| `o` | Open file |
| `/` | In-document search overlay |
| `n` / `N` | Next/previous search match |
| `[` / `]` | Previous/next chapter/TOC nav |
| `m` | Toggle bookmark |
| `?` | Keymap help |
| `Enter` | Play from browse cursor/selection |

Keybind editor: capture key, conflict detection, reset one/all.

## UI Layout
- **Visual reference**: `references/reference-layout.png`; see ticket 64 for the layout contract.
- **Top**: simple burger bar. Menu: Open, Recents, Settings, About, Exit.
- **Main**: document reader, continuous scroll.
- **Bottom playbar**: minimal — play/pause, previous, next, voice changer menu. No verbose controls. Prev/next = previous/next paragraph.
- **Overlays/panels** (keyboard-driven, no new windows): search (`/`, `n/N`), chapters/TOC (`[`, `]`, menu), bookmarks (`m`, menu), keymap help (`?`).

## Settings (v1)
- Keybinds: capture, conflict detection, reset one/all.
- Highlight colors/opacity: paragraph highlight, word highlight, browse cursor outline.
- Voice + speed: default blend active, single-voice/blend override, speed control.
- Cache/model: model path/status, download/manage model, clear audio cache.
- Typography later (font/size/line spacing not in v1; zoom only now).

## Error / Empty States
- Empty library: recents/open prompt.
- Missing model: download prompt with size/license.
- No extractable PDF text: per-page "No text on this page"; whole-doc "No text found" when zero text pages.
- CPU model, load, inference thread count, real-time factor, and model status in settings.
- Corrupt cache: regenerate, never crash.

## Packaging / Distribution
- Linux-first: AppImage and/or tarball.
- macOS/Windows: CI best-effort artifacts later; do not block v1 on signing/notarization complexities.
- Bundle/package ONNX Runtime **CPU** dynamic libs only; no system CUDA/CoreML requirements to document.
- Pin and verify SHA-256 for model/voice/runtime binaries.

## Open Questions / To Confirm
- **Q22b**: confirm `af_alloy` is the intended Kokoro voice (blend string is locked; only the identity check remains).
- **FLAC vs WAV/Opus** for audio cache: FLAC proposed; confirm size/CPU tradeoff acceptable.
- **EPUB renderer in egui**: custom HTML/CSS subset vs simplified block renderer; needs spike.
- **PDF selection/copy**: drag selection in egui text layout needs custom implementation.
- **Word cursor in PDF image pages/scanned placeholders**: cursor skips non-text pages.
- **Chapter detection**: EPUB TOC/spine; PDF outline/bookmarks; Markdown headings; TXT/MD heuristics.
- **Bookmark model**: paragraph/word anchor + document hash/version. 
- **Signalsmith-stretch / pitch-preserving speed**: Rust binding or alternative.
- **G2P crate licensing/provenance**: vendor `optimized-kokoro` Apache-2.0 crates where possible; Rust espeak-ng port is GPL-3.0-or-later (compatible) — isolate clearly.
