# listentomyhomework — v1 spec

Source of truth for desired behaviour: `.agents/docs/desires.md`.

## Problem Statement

People have long documents (EPUB, PDF, Markdown, plain text) and want them read
aloud while they follow along. Existing readers that do this well run as web
apps: browser, server, message queue, object store, and database hops sit
between the user and the first spoken word. Startup is slow, the stack is heavy,
and the app needs infrastructure a single reader should not need.

The user wants a local, single-user desktop reader that opens a document quickly,
speaks it with natural voices, highlights the exact word being spoken, and is
driven by Vim-style keys.

## Solution

A local-first desktop app in Rust. The UI is `egui` on `wgpu`. Documents are
referenced in place, recorded in a local SQLite library, and parsed on demand.
Speech is generated locally by Kokoro through ONNX Runtime on the CPU, cached by
content hash, and played through a dedicated audio queue. A visual paragraph is
the navigation unit; a TTS block is the synthesis and cache unit. Playback
highlights follow the audio, and a separate browse cursor follows the keyboard.

Linux is the v1 release target. macOS and Windows produce best-effort CI
artifacts. There is no auth, no multi-user mode, and no cloud control plane.

## User Stories

### Library and opening

1. As a reader, I want to open a document from the burger menu, so that I can start reading without leaving the app.
2. As a reader, I want an open dialog that accepts EPUB, PDF, Markdown, and plain text, so that all v1 formats start from the same place.
3. As a reader, I want the empty library to show a recents/open prompt, so that the first launch is not a blank screen.
4. As a reader, I want my recent documents after a relaunch, so that I can resume without browsing the filesystem again.
5. As a reader, I want the app to reference files in place, so that it does not duplicate large books on disk.
6. As a reader, I want a clear re-link prompt when a file has moved, so that I can recover a broken recents entry.
7. As a reader, I want a missing file to produce an error state instead of a crash, so that the library stays usable.

### Reading and navigation

8. As a reader, I want continuous vertical scrolling, so that reading feels like a document, not a slideshow.
9. As a reader, I want `j`/`k` to move a visible browse cursor by paragraph, so that I can choose where playback starts.
10. As a reader, I want `w`/`b`/`e` to move the browse cursor by word, so that I can start playback at a precise word.
11. As a reader, I want `g`/`G` and half-page keys, so that I can move through a long document quickly.
12. As a reader, I want zoom with `+`, `-`, `0`, and `Ctrl+wheel`, so that text is comfortable at any size.
13. As a reader, I want a theme toggle, so that I can read in light or dark conditions.
14. As a reader, I want fullscreen, so that the document fills the screen.
15. As a reader, I want in-document search on `/` with `n`/`N`, so that I can find a passage without a library-wide index.
16. As a reader, I want search matches highlighted and scrolled into view, so that I can see where I am.
17. As a reader, I want chapter navigation on `[`/`]`, so that I can move between chapters without scrolling.
18. As a reader, I want a table-of-contents overlay, so that I can jump to a known chapter.
19. As a reader, I want to toggle a bookmark with `m`, so that I can mark a paragraph or word.
20. As a reader, I want a bookmark list, so that I can return to marked places.
21. As a reader, I want a keymap help overlay on `?`, so that I can learn the shortcuts.
22. As a reader, I want drag selection and `Ctrl+C`, so that I can copy text out of any supported format.
23. As a reader, I want the browse cursor and playback highlight to stay independent, so that moving the cursor never disturbs audio.

### Playback

24. As a listener, I want `space` to play or pause, so that one key controls the main action.
25. As a listener, I want `space` to start from the browse cursor when paused, so that I can choose the start point.
26. As a listener, I want `Enter` to always restart from the cursor, so that starting from the cursor is unambiguous.
27. As a listener, I want a click on a word to seek and play from that word, so that I can jump with the mouse.
28. As a listener, I want a click on a paragraph to seek and play from its start, so that the coarser target is easy.
29. As a listener, I want `h`/`l` to seek by ten seconds, so that I can skip within a long block.
30. As a listener, I want `Esc` to clear the selection without stopping audio, so that clearing the cursor is non-destructive.
31. As a listener, I want a paragraph highlight that follows playback, so that I can see where the audio is.
32. As a listener, I want a word highlight that follows playback, so that I can follow exact pronunciation.
33. As a listener, I want `z` to snap the view to the spoken word, so that I can rejoin the audio after scrolling away.
34. As a listener, I want playback to continue across paragraphs, so that I do not restart it for every paragraph.
35. As a listener, I want a seek to cancel stale generation, so that old audio does not play after I move.
36. As a listener, I want pitch-preserved speed control, so that faster playback still sounds natural.
37. As a listener, I want a voice menu with the default blend and overrides, so that I can choose the reading voice.
38. As a listener, I want a minimal playbar with play/pause, previous, next, and voice, so that controls stay out of the text.
39. As a listener, I want the first audio within 1.5 seconds cold and under 150 ms for a cached paragraph, so that playback feels immediate.

### PDF

40. As a reader, I want text-based PDFs to open and read, so that PDF is a first-class v1 format.
41. As a reader, I want PDF highlighting aligned to character boxes, so that the spoken word is marked accurately.
42. As a reader, I want multi-column PDFs read column by column, so that sentences are not interleaved.
43. As a reader, I want tagged-PDF structure order used when available, so that reading order follows the author's structure.
44. As a reader, I want repeated headers, footers, and page numbers skipped, so that narration is not interrupted.
45. As a reader, I want footnote blocks, table cells, and figure labels skipped by default, so that prose stays clean.
46. As a reader, I want verse and poetry to keep their line breaks, so that stanzas are read as written.
47. As a reader, I want a scanned page to show its image with 'No text on this page', so that mixed documents remain usable.
48. As a reader, I want 'No text found' when no page has extractable text, so that the failure is clear.
49. As a reader, I want an unreadable text layer reported instead of narrated as mojibake, so that garbage is not spoken.

### EPUB

50. As a reader, I want EPUB spine order and a chapter model, so that books read in the intended order.
51. As a reader, I want headings, paragraphs, lists, emphasis, and image placeholders rendered, so that EPUB looks like a document.
52. As a reader, I want EPUB chapter navigation and TOC, so that long books are navigable.

### Settings and system status

53. As a user, I want to remap keys with conflict detection and reset, so that the keymap fits my habits.
54. As a user, I want to change the three highlight colors and opacity, so that overlays are readable for me.
55. As a user, I want a transparent model download with size, license, progress, and resume, so that a large download is never silent.
56. As a user, I want to clear the audio cache without losing parsed text or models, so that space can be reclaimed safely.
57. As a user, I want to see the CPU model, model status, thread count, and real-time factor, so that I can judge performance.

### Performance and distribution

58. As a user, I want cold start under 300 ms, so that the app feels instant.
59. As a user, I want the first PDF page visible under 1.5 seconds for a 100 MB file, so that large books open quickly.
60. As a user, I want 60 fps scrolling and zooming and steady-state RSS under 2.0 GB with the model loaded, so that long reading sessions stay smooth.
61. As a user, I want a Linux AppImage or tarball, so that installation does not require a build toolchain.

## Implementation Decisions

- Language: Rust 2024. UI: `egui` + `wgpu`. Linux-first v1; macOS/Windows best-effort.
- Library: SQLite via `rusqlite` (bundled), WAL, one connection, prepared statements. SQLite is the source of truth for documents, recents, bookmarks, positions, settings, and keybinds. No hand-edited config file in v1.
- Documents are referenced in place: absolute path plus content hash plus metadata. Source files are never copied. Parsed text is cached by content hash; audio is cached by the full cache key.
- Cache key for audio: content hash, text-block hash, voice string, speed, and segmentation version. Changing segmentation rules bumps the version and safely invalidates audio only.
- PDF: PDFium via `pdfium-render` with prebuilt binaries, behind a `PdfEngine` trait. The app owns paragraph and reading-order heuristics. Geometric extraction only in v1; no layout ML model.
- Other formats: Rust parsers behind the same document seam. EPUB exposes spine order and a chapter model.
- Speech: hybrid Kokoro integration. Thin ONNX Runtime (`ort`) adapter plus a duration-exported Kokoro graph plus Rust G2P. Model and voice assets are pinned and verified by SHA-256.
- Word timing comes from Kokoro duration frames mapped through token spans to source offsets. No Whisper and no forced alignment.
- CPU-only, f32 baseline. One dedicated inference thread; ONNX Runtime intra-op threads default to physical cores minus one, capped at 8, configurable.
- Audio: 24 kHz mono lossless blocks on disk, decoded to PCM for output. Dedicated output thread. Start playback after 400 ms of decoded audio. Generate six blocks ahead, keep two decoded ahead, refill below two.
- Segmentation units: a visual paragraph is the navigation and highlight unit; a TTS block is the synthesis and cache unit, capped near 450 characters and split at sentence or punctuation boundaries. One visual paragraph owns one or more TTS blocks.
- Default voice blend (normalized): `af_alloy(0.13)+af_heart(0.13)+af_sarah(0.13)+am_eric(0.13)+am_fenrir(0.13)+am_liam(0.13)+am_michael(0.13)+am_onyx(0.13)`. Any single voice or blend string is an override.
- App data on Linux: `~/.local/share/listentomyhomework/`, with `library.db`, `cache/parsed/`, `cache/audio/`, and `models/`. Platform equivalents elsewhere.
- Testing seams: `Document` (with `PdfEngine` behind it), paragraph segmenter, TTS block segmenter, audio cache key/store, playback queue. Tests target these seams, not egui internals.
- Delivery order is a walking skeleton first: TXT/MD open, render, and speak with word timing. PDF and EPUB layer onto the working seams afterward.
- Every ticket must be testable: automated where logic or data is involved; a written numeric manual script for GUI and performance tickets.
- Doc layout: all project documentation artifacts live under `.agents/`. `AGENTS.md` stays at the repo root. The source desires document lives at `.agents/docs/desires.md`.
- Crate and binary name: `listentomyhomework`. The repo directory name is unchanged.
- Unresolved desires questions become research or prototype tickets (01-09) and are not silently assumed.

## Testing Decisions

- `cargo test` is the default gate. New logic lands with tests at one of the five seams.
- Extraction, segmentation, normalization, cache keys, and timing use golden fixtures. Fixtures are small and checked in.
- Tests use temporary app-data directories and fixed model/audio fixtures; no network access in the default test run.
- Cache integrity is tested explicitly: corrupt audio and parsed entries regenerate, segmentation version bumps invalidate audio, and clearing audio leaves parsed text and models intact.
- GUI behaviour is verified by a written manual script covering keys, mouse actions, and visible layers.
- Performance tickets record measured numbers on the baseline class (8-core x86-64 Linux, no AVX-512 assumption) against the budgets in the desires document.
- Web-only test dependencies are avoided; the app has no browser or server seam to test.

## Out of Scope

- Auth, accounts, multi-user, and cloud control planes.
- Audiobook export, document preview pipelines, NATS/S3/Postgres/Electron.
- PDF layout ML/ONNX models in v1; scanned-PDF OCR or conversion.
- Whisper or forced alignment.
- Whole-book pre-generation and library-wide full-text search.
- GPU execution providers and GPU build paths.
- Windows code signing or notarization as a release gate.
- Typography settings (font, size, line spacing); zoom only in v1.
- A user-editable config file in v1.

## Further Notes

- The preceding `desires.md` remains the detailed behavioural source; this spec is the implementation contract.
- Open questions from that document are tracked as tickets 01-09 (voice identity, G2P licensing, stretcher choice, chapter detection, segmentation port, cache format, EPUB renderer, PDF selection, bookmark anchors).
- `.agents/glossary.md` and `.agents/adr/` are created lazily when terms or hard-to-reverse decisions actually crystallise.
