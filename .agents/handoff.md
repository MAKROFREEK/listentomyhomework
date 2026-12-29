# Handoff: reading, chapters, keymaps, cache, playback, and speech seams

**Date:** 2026-12-29
**Repo:** `/home/jonesjc/Documents/Vault/1_projects/listentoyourhomework`
**Next focus:** None currently. GitHub issue #33 (abbreviation pauses + curly
possessive joins) is resolved after the user's release-build manual pass; its
manual script is
`.agents/docs/manual-context-pronunciation.md` and fixture is
`tests/fixtures/pronunciation/context-edge-cases.txt`. #35 (Vim count prefix
for PDF page jumps) is resolved in `5421123` plus horizontal count-strip fix
`d5cc277` on `feat/35-pdf-page-jump` after the user's release-build manual
pass; manual script: `.agents/docs/manual-pdf-page-jump.md`. Earlier #30, #31,
and #32 are resolved after release-build manual passes; #30 is in `4f3bc84` on
`feat/30-pronunciation-reload`, #31 in `69b6158` and `51827db` on
`feat/31-g2p-fallback`, and #32 in `4d4b0bb` on
`fix/32-pronunciation-words`. Manual scripts:
`.agents/docs/manual-pronunciation.md`, the fallback fixture
`tests/fixtures/manual-pronunciation-fallback.txt`, and the PDF fixture
`tests/fixtures/pdf/pronunciation.pdf`.
GitHub issues #21 (phase timings for model load and first audio) and #34
(context-aware heteronyms) are closed as not planned on 2026-12-29, with no
implementation. GitHub issue #37 (highlight hue swatch palette) is resolved in
`0d02be3` after the user's manual pass. Remaining open GitHub issues: #27
(macOS best-effort artifact) and #28 (Windows best-effort artifact). Older
ticket notes below are
historical; ticket 68's cold-audio
measurement was accepted and closed earlier.

## Human testing and remote access

The user does not permit remote control of their computer, desktop, screen,
keyboard, mouse, audio device, or session. Never request or take that access.
Do not drive the GUI or interactive hardware to finish a check.

Screenshots are permitted, but only of the application or tool window under
test. Never capture the wider desktop, other windows, or unrelated content; crop
to the target window.

When a ticket needs a human at the machine, stop and ask the user. Give the
exact commands, fixture path, steps, and values to record. Do not report a
manual or interactive check as passed unless the user reports the result.

## State

GitHub #33 is resolved in `c7f4b3d` after the user's release-build manual pass:
abbreviation-aware TTS sentence splitting keeps titles/initials/`St.`/`Mt.`
from ending blocks, `SEGMENTATION_VERSION` is 5, and G2P normalizes curly
apostrophes plus trailing plural-possessive apostrophes so `Smee’s` stays one
timed word. Fixture: `tests/fixtures/pronunciation/context-edge-cases.txt`;
manual script: `.agents/docs/manual-context-pronunciation.md`.

GitHub #37 is resolved in `0d02be3` after the user's manual pass. Settings >
Highlights uses a ten-swatch hue palette (`pink`, `red`, `orange`, `yellow`,
`lime`, `green`, `blue`, `indigo`, `purple`, `gray`) that derives paragraph,
word, and cursor colours from one hue with fixed per-layer
saturation/lightness; `gray` is neutral, `blue` is the default, opacity and
theme-aware darkening stay, and legacy per-layer colours migrate by cursor hue.
Manual script: `.agents/docs/manual-highlights.md`.

GitHub #35 is resolved in `5421123` plus horizontal count-strip fix `d5cc277`
on `feat/35-pdf-page-jump` after the user's release-build manual pass.
Digits-first counts (`12g`, `12G`) jump to 1-based PDF pages through the
remappable go actions; bare `g`/`Shift+G` and bare `0` are unchanged,
invalid/non-PDF counts show bottom-strip status, and scanned/blank pages use
an exact page reveal plus page-counter override. Manual script:
`.agents/docs/manual-pdf-page-jump.md`.

Ticket 45 is resolved in `c57020d` with the PDFium reuse fix `cae7171`, ticket 46 in `3dc2261`, ticket 47 in `1896970`, ticket 07 in `077b20f`, ticket 08 in `0c60bda`, ticket 09 in `da6f031`, ticket 48 in `eaf3fa7`, ticket 04 in `a33f7fe`, ticket 54 in `51bcdc9`, and ticket 57 in `effdacc`. Tickets 01, 02, 03, 05, 07–09, 16–48, 54, 57, 60, 61, and 69 are resolved. Tickets 49, 50, 53, 55, 56, 58, 59, 64, 66, and 67 are resolved after the user's 2026-12-05 manual run: EPUB read-aloud, chapter navigation, bookmarks, highlight settings, playback settings, re-link, error states, cursor follow, the reference layout, and all five ticket 67 checks passed. Ticket 67's implementation is `505d247`, so tickets 62 and 63 are unblocked.
Tickets 51 and 52 are resolved. Ticket 52's `n`/`N` navigation was fixed in `01fae7d` and confirmed. Ticket 51's drag selection passed; `Ctrl+C` needed both the `Event::Copy` path in `01fae7d` and eframe's `clipboard` feature in `80bfb47`, which was missing and kept copies in an in-process buffer. The user confirmed external paste works on 2026-12-05.
Ticket 62 is resolved. `scripts/package-linux.sh` produces a 34 MB
`listentomyhomework-<version>-linux-x86_64.tar.gz` with the release binary,
bundled pinned PDFium, `LICENSE`, `THIRD_PARTY_NOTICES.md`, and `VERSION`. ONNX
Runtime 1.31.0 is statically linked through `ort`. `scripts/smoke-linux-package.sh`
extracts and launches it under `xvfb`. Release `v0.1.0` passed on a clean
`ubuntu-24.04` runner (run 48216187741): first frame 5077.9 ms, model unloaded,
no missing libraries. The package needs glibc 2.39 (Ubuntu 24.04) or newer.
`.github/workflows/linux-package.yml` builds, packages, smoke-tests, uploads,
and attaches the release artifact on `v*` tags.

Ticket 65's parser half landed in `505d247`; only visual heading weight and list chrome remain. Ticket 65 is still claimed. Ticket 60 is resolved by automated cache-integrity tests. Ticket 61 is resolved by `.agents/docs/perf-signoff.md`, and its one budget miss is filed as ticket 68. `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo build`, and `cargo build --release` are clean.

Ticket 69 is resolved in `717e89b`. The transport bar has no voice control, the Reading submenu no longer carries Keybindings or Help, search is a fixed bottom-left strip, and the seek track is a full-width bar above the icons with centred time and a hover timestamp. Settings > Help is a short usage guide. Its manual result is in `.agents/docs/manual-chrome-transport-search.md`.

- GitHub #30 is resolved in `4f3bc84`. Settings > Pronunciation has **Save** and **Reload voice**; both save and apply the map live without reloading Kokoro. Playing/generating restarts at the spoken word; paused/idle updates the map for next Play. Manual check passed under `cargo run --release` (use release for listening checks; debug is much slower).
- GitHub #31 is resolved in `69b6158` and `51827db` on `feat/31-g2p-fallback`. Pure-Rust `espeak-ng` 0.2.0 with bundled English data replaces the C-binding route (which failed to link here). OOV alphabetic words of 3+ characters get best-effort phonemes; all-caps acronyms, 1–2 letter tokens, and symbols keep SpellOut unless misaki resolves them; manual overrides win; possessives/plurals work. Data/engine are lazy on the first OOV word, cached per word; `SEGMENTATION_VERSION` is 4. Manual listening check passed under `cargo run --release`.
- GitHub #32 is resolved in `4d4b0bb` on `fix/32-pronunciation-words`. PDFium-generated spaces and line breaks (`FPDFText_IsGenerated`) are dropped from `PdfPage.chars`; reconstructed word spaces come from real glyph gaps. This fixes split `was` and j-words such as `j anitor` in *The Glass Bead Game*. `SEGMENTATION_VERSION` is 4; manual listening check passed on `tests/fixtures/pdf/pronunciation.pdf`.

- TXT/Markdown load through `document::Document`; parsed text is cached by content hash.
- `paragraph::segment` produces visual paragraphs; `reading::word_ranges` produces word boundaries.
- `reading::ReadingState` owns the browse cursor, word cursor, zoom, and theme.
- `app::ReaderApp` renders the reading view and handles navigation, zoom, and theme keys.
- `tts::segment` produces 450-character TTS blocks; `tts::CacheKey` covers content hash, block hash, voice, speed, and segmentation version.
- `audio_cache::AudioCache` stores FLAC blocks with checksum sidecars and atomic writes.
- `playback::PlaybackQueue` handles the 400 ms prebuffer, pause/resume, and underruns.
- `audio_output::AudioOutput` runs cpal output on a dedicated thread.
- `model_assets::ModelStore` downloads 9 pinned Kokoro assets into `AppData.models`, resumes `.part` files with HTTP Range, verifies SHA-256, and writes `assets.sha256`.
- `kokoro::KokoroModel` verifies assets, loads the ONNX graph on CPU, and returns an f32 waveform plus i64 duration frames. `load_voice_row` reads one voice style row.
- `g2p::G2p` converts text to Kokoro phonemes and ids; `g2p::EnglishG2p` wraps `misaki-rs` with a pure-Rust espeak-ng best-effort fallback for unknown names/words and letter spelling for acronyms and short tokens.
- `g2p::tokenize` returns `Tokenized`: the phoneme string plus `SpeechToken { text, whitespace, phonemes }` for timing.
- `timing::word_timings` maps Kokoro duration frames to `TimedWord` values with sample offsets and source character ranges.
- `tts_worker::TtsWorker` runs one inference thread, serves cache hits on the caller thread, and returns `TtsResult { audio, timing, cache_hit }`.
- `tts_worker::KokoroSynthesizer` connects G2P, Kokoro, and word timing behind the `SpeechSynthesizer` trait.
- `audio_cache::AudioCache::read_block`/`write_block` store FLAC plus a `.timing.json` and `.timing.sha256` sidecar.
- `playback::Timeline` maps global playback seconds to the visual paragraph and spoken word; `tts::Block` carries its paragraph source range.
- `playback_session::PlaybackPlayer` schedules every visual paragraph's TTS blocks, keeps six generating and two decoded ahead, and continues playback across paragraphs.
- `AudioOutput::position_seconds` reports consumed output frames; `ReaderApp` paints paragraph and per-row word highlights and snaps with `z`.
- Transport keys are wired: `space`, `Enter`, `h`/`l`, `Esc`, click-to-play, hover outline, and `,`/`.` speed steps in 0.50x–2.00x.
- Speed uses Kokoro's synthesis `speed` input; `tests/speed_pitch.rs` is an ignored measured pitch check.
- `voice::VoiceMix` parses a single voice or a `name(weight)+...` blend and normalizes the weights; `voice::DEFAULT_VOICE_BLEND` is the exact spec string.
- `KokoroSynthesizer` blends the token-count style row from every voice in the override; the Settings > Playback voice selector chooses the default, a single voice, or a custom blend.
- The playbar has working `Prev`/`Next` paragraph moves and a `Play`/`Pause` toggle; `Prev`/`Next` follow the spoken paragraph while a session is active, otherwise the browse cursor.
- `PlaybackPlayer::position_seconds` exposes consumed output frames; `tests/audio_latency.rs` measures cold first audio and cached paragraph starts against an audio device.
- Release latency baseline: cold first audio median 3.75 s (FAIL vs 1.5 s), cached paragraph worst 11.3 ms (PASS vs 150 ms). Model load is about 2.35 s of the cold total.
- `kokoro::resolve_intra_threads` picks `LISTENTOMYHOMEWORK_THREADS`, then the saved `inference_threads` setting, then physical cores minus one. No static cap.
- `tests/throughput.rs` measures sustained synthesis at 5.02x–5.22x real-time factor with 7 threads on the baseline (PASS vs 2x).
- Release cold start to first frame is 206.9 ms median, 253.1 ms worst (PASS vs 300 ms), with the Kokoro model not loaded.
- `ReaderApp::reading_view` virtualizes paragraphs: only the viewport plus 200 points of overscan are laid out; offscreen heights are estimated and visible heights are measured. Zoom scales cached heights instead of re-laying out the document.
- `pdf::PdfEngine` exposes page count and `PdfPage { text, chars, width, height }`; `pdf::PdfiumEngine` binds a prebuilt PDFium 158.0.8125.0 binary.
- `pdf::PdfChar` carries one mapped character with tight bounds, baseline origin, and scaled font size, all in PDF points from the bottom-left page origin.
- `PdfiumEngine::page` skips PDFium-generated whitespace (`FPDFText_IsGenerated`); its synthetic boxes can sort inside words. Layout inserts word spaces from real glyph gaps instead.
- `pdf_layout::lines` clusters `PdfChar` boxes into visual lines and returns them in geometric reading order: spanning lines, then columns left-to-right and top-to-bottom.
- `pdf_layout::paragraphs` groups lines into `PdfParagraph` values by column, vertical gap, first-line indent, and font size. Each paragraph keeps its `PdfLine` values and characters.
- `PdfPage.structure_order` holds character indices in tagged structure-tree order when the page has usable tags.
- `pdf_layout::lines` sorts clustered lines by their lowest structure rank when that order is present, and falls back to geometric order otherwise.
- Golden PDF geometry fixtures live in `tests/fixtures/pdf_layout/` as PDFium character dumps plus hand-reviewed expected lines, columns, and paragraphs, including the tagged fixture's structure order.
- `pdf_text::document` reconstructs every page, normalises speech text, skips empty pages, stitches continuations across page breaks, and returns `PdfTextError::UnreadableTextLayer` for damaged text layers.
- `pdf_skip::document` drops repeated headers and footers, page numbers, footnote blocks, superscripts, table rows, figure labels, rotated text, and watermark-sized text before paragraphs are built.
- `PdfChar.rotation_degrees` carries PDFium's glyph angle so the skip pass can reject rotated text.
- `PdfParagraph.verse` marks short, left-aligned stanzas separated by a stanza gap. `pdf_text::normalize` keeps their line breaks as `\n` and skips de-hyphenation; `tts::segment` treats every newline as a hard TTS block boundary.
- `pdf_reader::PdfReaderDocument` wraps a `PdfEngine` and `pdf_text::document`, keeps normalized speech paragraphs, and groups source lines into `ReaderPage`/`PageParagraph` values.
- `PdfLine.page_index` and `PdfLine.text_sources` tie a line to its page and map every line character to its source `PdfChar`. `PdfParagraph.char_sources` maps every normalized speech character to a `PdfCharSource { page_index, bounds }`.
- `Document::pdf_view` exposes the PDF reader model. `ReaderApp::pdf_reading_view` draws virtualized white page cards, source-line paragraph highlights, character-box word highlights, and a distinct browse outline.
- `PdfEngine::render_page` returns `PdfPageImage { width, height, rgba }`; `PdfiumEngine` renders through `PdfRenderConfig` at the requested pixel width.
- `ReaderPage.state` is `ReaderPageState::Text` or `Scanned { image: Option<PdfPageImage> }`; `image()` exposes the raster. `PdfReaderDocument::from_engine` renders only scanned pages, at 2x the PDF point width capped at 4096 px.
- `PdfReaderDocument::has_text` is true when any page has extractable text; `first_text_page` reports the first cursor-capable page. The app shows `No text found` above the cards when no page has text.
- `ReaderApp` caches scanned-page textures by page index and paints `No text on this page` over each scanned page. The texture cache is cleared when a new document opens.
- PDF fixtures `tests/fixtures/pdf/scanned.pdf` and `mixed.pdf` cover a no-text page and a text page after a scanned page.
- `PdfReaderDocument::target_at` maps a PDF page-coordinate click through the source boxes to a paragraph and word.
- `scripts/make-pdf-perf-doc.sh` builds a deterministic synthetic 100 MB PDF with 120 text pages plus an unreferenced padding stream.
- `src/perf.rs` and `LISTENTOMYHOMEWORK_PERF_*` drive a manual scroll/zoom/RSS benchmark; `scripts/perf-bench.sh` and `scripts/make-perf-doc.sh` run it on a deterministic 1.18 MB, 1,906-paragraph document.
- Scroll p95 is 1.36 ms worst and zoom p95 is 5.59 ms worst against 16.67 ms. Peak RSS with the model loaded and cold synthesis is 1645.9 MB against the relaxed 2.0 GB budget.
- The memory budget is now 2.0 GB. Model load alone is about 822 MB; cold continuous synthesis settles around 1.65 GB, so the original 1.5 GB target was not met.

- `epub::EpubDocument` parses the container and package through the `epub` 2.1.6 crate, keeps spine order, loads every spine chapter's raw XHTML, and exposes book metadata.
- `EpubChapter` carries its spine index, manifest id, archive href, media type, linear flag, TOC title, and raw content. `TocEntry` is a nested tree with a resolved spine chapter.
- EPUB 2 `toc.ncx` comes from the `epub` crate; EPUB 3 navigation documents are parsed here with `roxmltree`. Archive hrefs are normalised and fragments are dropped before chapter matching.
- Deterministic fixtures are `tests/fixtures/epub/single.epub` and `multi.epub`, generated by `scripts/make-epub-fixtures.py`.
- `epub_blocks::parse_chapter` extracts headings, paragraphs with inline bold/italic/code/link runs, nested list items, quotes, preformatted code, image placeholders, rules, and table-row fallback paragraphs. Publisher CSS is ignored.
- `epub_reader::EpubReaderDocument` owns display blocks, flattened speech paragraphs, and chapter paragraph starts. Images and rules render but do not speak. The `Document` seam opens EPUB through it.
- `ReaderApp::epub_reading_view` renders the blocks in a virtualized scroll view with browse/word outlines, playback highlights, click-to-play, zoom, and theme. Block layout is cached by font size and width.
- `tests/fixtures/epub/rich.epub` covers the block model and `rich.snap` pins the block output plus speech paragraphs.
- `ReaderApp::epub_reading_view` now paints the playback paragraph highlight as well as word highlights; ticket 49 fixed the missing paragraph fill.
- `chapters::Chapter` / `ChapterTarget` is the shared chapter model. `Document::chapters()` exposes paragraph targets for TXT/Markdown/EPUB and lazy PDF page targets.
- EPUB chapters flatten the nested TOC and fall back to linear spine chapters. PDF chapters come from `PdfEngine::outline` and stay as page targets until a jump calls `ensure_through`.
- Markdown chapter detection handles ATX and setext headings before paragraph grouping; TXT uses conservative `Chapter`/`Part`/`Book`/`Volume`/`Section` labels.
- `[` / `]` move chapters without wrapping. Menu has Previous chapter, Next chapter, and Contents. The Contents overlay lists nested chapters and jumps on selection.
- `keymap::Action` / `Keymap` / `Binding` own remappable shortcuts, defaults, conflict checks, capture, reset, and persistence encoding. `Library` stores rows in the existing `keybinds` table.
- Settings > Keybinds captures a key, rejects conflicts, and resets one or all actions. Settings > Help and `Shift+?` show active bindings. Capture blocks normal shortcuts and Escape cancels.
- Browse movement now follows the outline: the viewport stays still while the outline is visible, then advances about one viewport page and places it near the top (down) or bottom (up).
- `0` and `$` move the word cursor to the first/last word of the current visual row. Reset zoom moved to `Ctrl+0`; old saved bare-`0` reset bindings migrate.
- `w`/`b` step through the whole paragraph stream: crossing a paragraph boundary lands on the first/last word of the adjacent paragraph with speech text, skips empty paragraphs, and stays put only at the true document edges.
- Recents is a nested menu anchored to the burger menu, not an `egui::Window`.
- Keybindings and Help are left-side tabs in one Settings window. Help is a short usage guide, not a second shortcut list. Menu > Settings opens the Model tab; Contents and Settings close each other; closing Settings clears capture.
- Search renders in a fixed bottom-left strip above the transport bar; the query field keeps focus, and `n`/`N` work after focus leaves the field.
- `chapters::markdown` uses `pulldown-cmark` 0.13.6 and emits clean visible paragraphs plus heading chapters. The reading view and TTS share those strings, so word ranges and highlights stay aligned.
- `KokoroSynthesizer` splits a span that exceeds the 510-row voice pack at a word boundary and stitches waveform plus timing. This fixed the long-block failure in `manual-epub-reader.md`.
- `selection::TextSelection` stores character-offset anchors over visual paragraphs; TXT/EPUB drag uses galley cursor positions and PDF drag maps through `PdfReaderDocument::char_at` to source character boxes. `Ctrl+C` copies the normalized range joined with blank lines.
- `search::find_matches` scans the open document's paragraphs case-insensitively. `/` opens the bottom-left search strip; `n`/`N` work when the field loses focus, and Enter or the buttons jump while it is open.
- `bookmark::BookmarkAnchor` stores document hash, paragraph key, ordinal, word, and character offset. Resolution is exact, rekeyed, approximate, stale, or unavailable; only an explicit jump rewrites a non-exact row.
- `highlights::HighlightSettings` persists the paragraph, word, and cursor colours plus one opacity in the settings table. Settings has a Highlights tab with a live preview.
- Settings now has Playback, Highlights, Keybinds, Help, and Model tabs. Playback persists voice and speed, shows model/cache paths, status, thread count, the last synthesis real-time factor, and clears only the audio cache.
- Missing recents show `(missing)` and open the re-link window. Re-link verifies the replacement SHA-256 against the stored content hash and keeps the document id, so bookmarks survive.
- Library schema version 2 adds bookmark anchor columns. `Library::relink_document`, `add_bookmark`, `bookmarks`, `delete_bookmark`, and `rewrite_bookmark` own the storage path.

Kokoro throughput and thread settings are wired. Keybindings are persisted and
editable; voice, speed, highlight, and general settings now persist through the
settings table.

## Read first

1. `.agents/issues/listentomyhomework/spec.md` — contract, seams, testing decisions.
2. `.agents/issues/listentomyhomework/issues/05-segmentation-port.md` — segmentation and timing rules to port.
3. `.agents/docs/desires.md` — G2P, segmentation, model delivery, and audio pipeline sections.
4. `.agents/glossary.md` — use `TTS block`, `Cache key`, `Segmentation version`, and `Document` exactly.
5. `.agents/docs/manual-kokoro-smoke.md` — real-model smoke check.
6. `.agents/docs/manual-playback-highlights.md` — highlight and snap script from ticket 28.
7. `.agents/docs/manual-transport.md` — transport and mouse-seek script from ticket 29.
8. `.agents/docs/manual-speed.md` — speed steps and measured pitch result from ticket 31.
9. `.agents/docs/manual-voice.md` — Settings > Playback voice selection, blend overrides, and cache checks.
10. `.agents/docs/manual-playbar.md` — paragraph navigation and play/pause checks from ticket 33.
11. `.agents/docs/manual-latency.md` — cold and cached audio latency measurement from ticket 34.
12. `.agents/docs/manual-throughput.md` — sustained synthesis RTF and thread-setting checks from ticket 35.
13. `.agents/docs/manual-startup.md` — first-frame cold start measurement from ticket 36.
14. `.agents/docs/manual-memory-scroll.md` — scroll/zoom frame times and RSS measurement from ticket 37.
15. `.agents/docs/manual-pdf-engine.md` — PDFium install and PDF fixture checks from ticket 38.
16. `.agents/docs/manual-pdf-geometry.md` — line, paragraph, and column fixture checks from ticket 39.
17. `.agents/docs/manual-pdf-text.md` — normalization, dehyphenation, page stitching, and unreadable-layer rules from ticket 41.
18. `.agents/docs/manual-pdf-skip.md` — header/footer, footnote, table, rotation, watermark, and superscript skip rules from ticket 42.
19. `.agents/docs/manual-pdf-verse.md` — stanza detection and line-break preservation from ticket 43.
20. `.agents/docs/manual-pdf-reader.md` — PDF page cards, highlights, click-to-seek, and the 100 MB fixture from ticket 44.
21. `.agents/docs/manual-pdf-scanned.md` — scanned-page image, mixed-document playback, and zero-text state from ticket 45.
22. `.agents/docs/manual-pdf-first-page.md` — lazy page extraction and the 100 MB first-page measurement from ticket 46.
23. `.agents/docs/manual-epub-renderer.md` — block rendering, scrolling, cursor, zoom, and theme checks from ticket 48.
24. `.agents/docs/manual-epub-reader.md` — EPUB read-aloud, highlight alignment, click-to-seek, and chapter-boundary checks from ticket 49.
25. `.agents/docs/manual-chapters.md` — chapter navigation, nested Contents, and no-chapter checks from ticket 50.
26. `.agents/docs/manual-keybinds.md` — capture, conflict, reset, persistence, and help-overlay checks from ticket 54.
27. `.agents/docs/manual-cursor-follow.md` — viewport follow and `0`/`$` line-edge checks from ticket 66.
28. `.agents/docs/manual-about.md` — version, runtime rows, and license-tab checks from ticket 57.
29. `.agents/docs/manual-bug-squashing.md` — word flow, Recents menu, Settings tabs, voice-blend focus, and Markdown speech from ticket 67.
30. `.agents/docs/manual-selection-copy.md` — drag selection and copy in every format from ticket 51.
31. `.agents/docs/manual-search.md` — `/`, match highlighting, and `n`/`N` from ticket 52.
32. `.agents/docs/manual-bookmarks.md` — toggle, list, persistence, and anchor states from ticket 53.
33. `.agents/docs/manual-highlights.md` — highlight colours and opacity from ticket 55.
34. `.agents/docs/manual-playback-settings.md` — voice, speed, cache, model, and RTF settings from ticket 56.
35. `.agents/docs/manual-relink.md` — missing-file detection and content-hash re-link from ticket 58.
36. `.agents/docs/manual-error-states.md` — empty and error state audit from ticket 59.
37. `.agents/docs/perf-signoff.md` — the ticket 61 performance report.
38. `.agents/docs/manual-linux-package.md` — tarball and clean-runner checks from ticket 62.
39. `.agents/docs/manual-reference-layout.md` — page card, chrome, transport, menu, highlights, and both-theme checks from ticket 64.
40. `.agents/docs/manual-chrome-transport-search.md` — menu, transport, search strip, and PDF page counter checks from ticket 69.
41. `.agents/docs/manual-settings-focus.md` — highlight reset and text-field shortcut isolation from ticket 70.
42. `.agents/docs/manual-reading-flow.md` — wheel override, `c` sidebar, remap, and chapter jump from ticket 71.
43. `.agents/docs/manual-rendering-fidelity.md` — content zoom, PDF raster fidelity, highlight bands, and dark themes from ticket 72.
44. `.agents/docs/manual-threads.md` — machine-scaled inference threads from ticket 73.
45. `.agents/docs/manual-context-pronunciation.md` — abbreviation pauses and curly possessive joins from GitHub #33.
46. `.agents/docs/manual-pdf-page-jump.md` — Vim count prefix for PDF page jumps from GitHub #35.

## Completed ticket: scanned and mixed PDF states

Ticket 45 `.agents/issues/listentomyhomework/issues/45-pdf-scanned-states.md`
is resolved in `c57020d` with the PDFium reuse fix `cae7171`. It renders scanned
pages as images with 'No text on this page', keeps mixed documents speakable,
shows 'No text found' when no page has text, and skips scanned pages for cursor
navigation.

The user confirmed the release manual script in
`.agents/docs/manual-pdf-scanned.md`. Use a release build for PDF playback
checks: debug first-Play model loading is synchronous and can freeze long enough
for the Wayland compositor to close the window.

## Completed ticket: PDF first-page budget

Ticket 46 `.agents/issues/listentomyhomework/issues/46-pdf-first-page-budget.md`
is resolved in `3dc2261`. `open` extracts two warm-up pages, the reading view
extracts pages as they scroll into view, and Playback extracts the rest before
building its schedule.

Automated first-page measurement is 0.424 s median of five release runs on the
105,993,375-byte fixture, including the 100 MB read and SHA-256, with 2 of 120
pages extracted. The user ran the release GUI check and reported "Works exactly
as intended".

Scanned-page images are still rendered when their page is extracted, not eagerly
at open. A fully scanned document larger than the two warm-up pages keeps the
`No text found` state pending until its pages are extracted.

## Completed ticket: EPUB parsing

Ticket 47 `.agents/issues/listentomyhomework/issues/47-epub-parse.md` is resolved
in `1896970`. `epub::EpubDocument::open` parses the container, package metadata,
spine-ordered chapters, and both EPUB 2 NCX and EPUB 3 navigation TOCs. Chapters
keep raw XHTML; the ticket 48 block renderer owns extraction. App wiring waits
for tickets 48 and 49.

## Completed ticket: EPUB block renderer

Ticket 48 `.agents/issues/listentomyhomework/issues/48-epub-renderer.md` is
resolved in `eaf3fa7`. `epub_blocks` turns each spine chapter into semantic
blocks; `epub_reader::EpubReaderDocument` flattens speech paragraphs and maps
each one back to its display block. `ReaderApp::epub_reading_view` renders the
virtualized styled view with scroll, cursor, word outline, zoom, theme,
paragraph/word highlights, and click-to-play. The rich fixture snapshot pins
the block output, and the user reported the manual script as "Super smooth.
Perfect."

## Completed ticket: EPUB rendering approach

Ticket 07 `.agents/issues/listentomyhomework/issues/07-epub-renderer.md` is
resolved in `077b20f`. It chose a semantic block renderer, not a custom HTML/CSS
engine. The throwaway spike is on branch `prototype/07-epub-block-renderer` at
`6b855c6` as `examples/epub_block_spike.rs`.

## Completed ticket: PDF drag selection

Ticket 08 `.agents/issues/listentomyhomework/issues/08-pdf-selection.md` is
resolved in `0c60bda`. Selection uses `PdfChar` boxes plus the reader's
reconstructed order, not PDFium's text-page selection. The spike is on branch
`prototype/08-pdf-selection` at `cdfe5b6` as `examples/pdf_selection_spike.rs`.

## Completed ticket: bookmark anchor model

Ticket 09 `.agents/issues/listentomyhomework/issues/09-bookmark-anchor.md` is
resolved in `da6f031`. Anchors store document hash, paragraph key, ordinal,
word, and character offset. Resolution is exact, rekeyed, approximate, stale,
or unavailable. The spike is on branch `prototype/09-bookmark-anchor` at
`7028b0b` as `examples/bookmark_anchor_spike.rs`.

## Issue #14: centre search matches and spoken words

Resolved after the user's 2026-12-07 manual pass. Implemented in `e5a6c8f`
(centring), `32a35d5` (audio-follow split and g/G edges), and `ee482f5` (outline
tracks the spoken word). Manual scripts: `.agents/docs/manual-search.md` and
`.agents/docs/manual-cursor-follow.md`.

GitHub issue #14 absorbs duplicate #10. `Reveal { paragraph, range }` is the one
target model: search navigation sets the match range, `Z` sets the spoken word
or the browse-cursor word, and auto-follow uses the same target when playback
advances.

- `active_reveal` prefers a non-empty playback word only while `audio_follow`
  is on; otherwise it uses the browse word, then the paragraph. Empty
  generating highlights fall back to the cursor.
- While `audio_follow` is on, the browse cursor and word cursor are synced to
  the spoken paragraph/word, so the orange outline sits on the speech. During
  generating the outline is paragraph-only.
- `audio_follow` starts on. Starting playback and `Z` turn it on. Every manual
  reading action (`j`/`k`, `w`/`b`, `0`/`$`, `[`/`]`, `g`/`G`, search,
  Contents, bookmarks, drag selection, `Esc`), and wheel scrolling turn it off.
  Cursor-follow still works while audio-follow is off.
- Space while paused starts from the browse cursor; with audio-follow on that
  cursor is parked on the spoken word, so resume and outline agree.
- `centre_scroll` is the shared `Align::Center` helper. Search navigation,
  `Z`, and the off-screen fallback all call it.
- Text and EPUB match bands come from `word_rects`; PDF bands come from
  `char_range_bands`, the same union-per-line geometry the highlights use.
- `follow_scroll` receives the word band, not the paragraph or page box, so a
  tall paragraph or a 100% PDF page cannot pull the view back after `Z`.
- Search navigation suspends auto-follow so playback cannot yank the view off
  the active match. `Z` still resumes follow.
- The Contents sidebar scrolls the active row into view with `scroll_to_me`
  when the active chapter index changes or the sidebar reopens.

Regression fixed after the first #14 pass: `g`/`G` cleared `follow_suspended`,
and auto-follow preferred the spoken highlight even in Paused and Finished
state, so the next frame pulled the view back to the last spoken section. The
`audio_follow` split separates “browsing now” from “following speech”. Unit
tests cover g/G reaching the document edges and releasing audio-follow, and the
spoken word being ignored while audio-follow is off.

Manual script: `.agents/docs/manual-search.md` (centring, same-paragraph
matches, suspended follow, contents row, and `Z` in all four formats) and
`.agents/docs/manual-cursor-follow.md` (default spoken follow, manual release,
`Z` resume, g/G at the document edges).

## Current tickets and pending manual checks

Tickets 49, 50, 53, 55, 56, 58, 59, 64, 66, and 67 are resolved after the user's
2026-12-05 manual run.

- Ticket 49 `.agents/issues/listentomyhomework/issues/49-epub-reader-slice.md`
  is resolved in `48659ff`; the EPUB read-aloud script passed.
- Ticket 50 `.agents/issues/listentomyhomework/issues/50-epub-chapters-toc.md`
  is resolved in `57dc6c9`; chapter navigation and Contents passed.
- Ticket 53 `.agents/issues/listentomyhomework/issues/53-bookmarks.md`,
  ticket 55 `.agents/issues/listentomyhomework/issues/55-highlight-settings.md`,
  ticket 56 `.agents/issues/listentomyhomework/issues/56-voice-cache-settings.md`,
  ticket 58 `.agents/issues/listentomyhomework/issues/58-file-relink.md`, and
  ticket 59 `.agents/issues/listentomyhomework/issues/59-error-states.md` are
  resolved in `5ccdb53`; their manual scripts passed.
- Ticket 66 `.agents/issues/listentomyhomework/issues/66-cursor-follow-line-keys.md`
  is resolved in `01bf6ea`; cursor follow, line keys, and remapping passed.
- Ticket 67 `.agents/issues/listentomyhomework/issues/67-bug-squashing.md` is
  resolved in `505d247`; all five checks passed. Tickets 62 and 63 are unblocked.

Ticket 52 `.agents/issues/listentomyhomework/issues/52-search-overlay.md` is
resolved: the overlay and Prev/Next passed, and the user confirmed `n`/`N` work
once the query field loses focus.

Ticket 51 `.agents/issues/listentomyhomework/issues/51-selection-copy.md` is
resolved: drag selection passed in every format, and `Ctrl+C` copy passed to the
system clipboard after `01fae7d` handled `egui::Event::Copy` and `80bfb47`
enabled eframe's `clipboard` feature.

Ticket 60 `.agents/issues/listentomyhomework/issues/60-cache-integrity.md` is
resolved by automated tests: corrupt parsed entries regenerate, corrupt audio
and timing entries read as misses, the segmentation-version bump invalidates
audio, clearing audio keeps parsed text and models, and cache-key components are
pinned.

Ticket 61 `.agents/issues/listentomyhomework/issues/61-perf-signoff.md` is
resolved. `.agents/docs/perf-signoff.md` records the machine, build, and every
budget. Cold first audio remains 3.75 s against 1.5 s and is filed as ticket 68
`.agents/issues/listentomyhomework/issues/68-cold-audio-latency.md`.

Ticket 62 `.agents/issues/listentomyhomework/issues/62-linux-package.md` is
claimed in `019a05c`. `scripts/package-linux.sh` builds the tarball and
`scripts/smoke-linux-package.sh` verifies the extracted package under `xvfb`.
The GitHub Actions workflow is in place but has not run. Manual script:
`.agents/docs/manual-linux-package.md`.

Ticket 65 `.agents/issues/listentomyhomework/issues/65-markdown-inline-speech.md`
is claimed. Its parser half landed with ticket 67: `pulldown-cmark` removes
inline markup before display and speech, and heading chapters use the parsed
text. Visual heading weight and list chrome are still open; egui's bundled fonts
have no bold face.

Ticket 62 `.agents/issues/listentomyhomework/issues/62-linux-package.md` is the
next ready issue. Ticket 63
`.agents/issues/listentomyhomework/issues/63-macos-windows-ci.md` follows it.
Ticket 64 `.agents/issues/listentomyhomework/issues/64-reference-layout.md` is
resolved in `7a84b9e` after the user's 2026-12-05 manual pass, recorded in
`4f80e5d`: all checks passed at `1100×800`, `1600×1000`, and `800×700`, in both
light and dark page themes.
The chrome overhaul, bundled serif fonts, centred page card, transport bar,
speaker/volume icon, voice labels, PDF page counter, and highlight defaults are
implemented. Follow-up work is in tickets 70–73; ticket 69 is resolved.

Tickets 69–73 were the agreed follow-up split from the user's 2026-12-05 review:

- 69 `69-chrome-transport-search.md` — resolved in `717e89b`. Voice moved to
  Settings > Playback; Keybindings/Help left the Reading submenu; search became
  a bottom-left strip; seek track is full width with a hover timestamp; Help is
  a usage guide.
- 70 `70-settings-input-focus.md` — resolved in `c2bce52` after the user's
  manual pass. Highlights reset-to-default; bare-key reader shortcuts blocked
  while any text field has focus (`f` no longer toggles fullscreen in the blend
  field).
- 71 `71-reading-flow.md` — implemented in `727ddb7`, restyled in `c971f13`;
  awaiting the final visual check. Mouse wheel overrides outline-follow; `c`
  toggles a flush-left 220 px Contents sidebar.
- 72 `72-rendering-fidelity.md` — implemented in `727ddb7`, PDF compositing
  fixed in `c971f13`; awaiting the PDF re-check. Content-only zoom; PDF pages
  render through PDFium with source fonts plus an invisible text layer; clean
  highlight bands; dark-theme-aware highlight colours.
- 73 `73-cpu-threads.md` — implemented in `727ddb7`, final controls in
  `c971f13` plus the Advanced slider; closed as GitHub issue #8. Removed the
  eight-thread cap; defaults to physical cores minus one with 25/50/75/100%
  presets and a collapsed Advanced slider capped at the usable pool.

Screenshots for 69, 70, and 72 are stored beside the ticket files.

## Recents-open crash report

The user reports the app crashes when opening a recent item. The screenshot
hovered `manual-keybinds.md`; the recents list also includes several PDFs, EPUBs,
TXT, and missing `/tmp` paths.

Headless verification: `document::load` succeeded for every existing recent
path, including `manual-keybinds.md`, `Getting Things Done.pdf`,
`AbletonLive11.pdf` (712 chapters), `Atomic Habits.pdf`, the EPUB fixtures, and
the text fixtures. Only `/tmp/ltmh-pdf-100mb.pdf` and
`/tmp/ltmh-perf/large-book.txt` failed because those files no longer exist.
`manual-keybinds.md` also rendered through a text-reading-view egui test without
panicking. No core dump was recorded for `listentomyhomework`.

Next step: reproduce from a terminal with `RUST_BACKTRACE=1` and capture the
panic. If the window disappears with no terminal text, treat it as a compositor
or memory close and record which recent item, whether the model/audio was
loaded, and whether it was the 88 MB `AbletonLive11.pdf`. Do not guess at a fix
without the panic or a reproducible item.

2026-12-04 retest: the user opened a recent item and it opened normally;
keybindings worked. The crash did not reproduce and no panic was captured. Keep
this as an intermittent report; if it returns, get the terminal backtrace and
exit code before changing the recents path. Continue with ticket 55.

## Decisions recorded in code and tickets

- Audio cache format is FLAC, 24 kHz mono; see ticket 06 for measurements.
- `app_data::write_atomic` is shared by parsed and audio caches.
- Audio entries use `<cache-key-digest>.flac` plus `.sha256`; corrupt entries become cache misses.
- Playback pauses by gating the queue, not the cpal stream.
- `rustfmt` on `src/lib.rs` recursively formats every module; format only files intentionally changed to avoid unrelated churn.
- `.agents/handoff.md` is the canonical handoff path; the dated ticket 16 handoff was moved here.
- Kokoro assets come from `richardr1126/Kokoro-82M-OpenReader` `main`, pinned by URL, byte size, and SHA-256 in `src/model_assets.rs`. `ureq` is the HTTP client.
- ONNX Runtime comes through `ort` 2.0.0-rc.15 (`api-31`, CPU, f32). One process-wide `ort` environment exists; reuse it instead of calling `ort::init()` again.
- The real-model synthesis test is ignored by default and uses `LISTENTOMYHOMEWORK_DATA_DIR`.
- English G2P uses `misaki-rs` 0.11.0 pinned with `=`. The Kokoro vocabulary is embedded in `src/g2p.rs` and checked against `tests/fixtures/kokoro_vocab.json`.
- Out-of-vocabulary alphabetic words of 3+ characters use pure-Rust `espeak-ng` 0.2.0 with `bundled-data-en` (GPL-3.0-or-later). All-caps acronyms, 1–2 letter tokens, and symbols keep the deterministic letter spelling unless misaki resolves them. Manual Pronunciation overrides win over the fallback.
- `espeak-ng` English data is embedded in the binary, extracted lazily to `<app-data>/espeak-ng-data` on the first OOV word, and cached per word in memory. Construction is lazy; cold start and model load do no fallback work. Release measurement on the baseline: construct 96 ms (existing misaki setup), first OOV 10.9 ms, cached OOV call 2.95 ms, unique OOV word 7.98 ms.
- Square-bracket citations are stripped before G2P; phoneme characters outside the Kokoro vocabulary are dropped.
- `tests/fixtures/g2p.json` freezes phoneme output. Rerun it deliberately after any `misaki-rs` upgrade.
- Ticket 05 recommends porting OpenReader's sentence split, quoted-dialogue merge, punctuation-aware 450-char overflow, citation/bracket filter, and natural-punctuation pauses. See its `## Answer` for the port/drop list.
- Ticket 05 recommends filtering citations/brackets on the visual paragraph before TTS block splitting, so `Block` text matches the speech and the cache key stays honest. v1 default recommendation: citations on, square brackets skipped.
- Word timing comes from Kokoro duration frames: 600 samples per frame at 24 kHz, leading pad counted, punctuation excluded from word spans, no Whisper.
- `timing::TimedWord` uses sample offsets relative to the block; `source` is a character range, not bytes. `source_ranges` uses an LCS anchor map against `reading::word_ranges`.
- Word timing is persisted beside the audio as `<digest>.timing.json` + `.timing.sha256`; both checksums must match or the pair reads as a miss. The sidecar decision belongs to ticket 27.
- FLAC encoding uses `flacenc` 0.5.1 at its default fixed-block setting (16-bit mono, 24 kHz). `claxon` is test-only for decoding checks.
- TTS cache hits are served on the caller thread; one mutex serializes all cache reads and writes in a process so the hit path cannot delete an in-flight entry.
- Cancellation is checked before synthesis, after synthesis, and after FLAC encoding. A cancelled job writes nothing.
- Playback highlighting follows consumed output frames, not wall time, so pauses, underruns, and resampling do not drift.
- Highlight word rects are computed per text row from glyph positions; a wrapped word paints one rect per row.
- Block word ranges are block-local and shifted by `Block::source().start` before entering the timeline. Keep that shift when multi-block paragraphs are prefetched.
- Short clips call `AudioOutput::start` to bypass the 400 ms prebuffer because the whole clip is already loaded.
- Highlight colours are fixed in `app.rs` until ticket 55.
- Speed is a Kokoro synthesis input, not a playback-time stretcher. The cache key, request, and speed tensor share `speed_percent`; never reuse audio across speeds.
- Speed steps are 25 points, clamped 0.50x–2.00x. A playing speed change restarts at the spoken word's source offset; a burst of key presses preserves that word target.
- Measured pitch at 0.5x/1.0x/2.0x is 181.8/189.0/180.5 Hz (median), within estimator variance. The ignored `tests/speed_pitch.rs` asserts a 5% bound.
- The default voice blend string is exactly `af_alloy(0.13)+af_heart(0.13)+af_sarah(0.13)+am_eric(0.13)+am_fenrir(0.13)+am_liam(0.13)+am_michael(0.13)+am_onyx(0.13)`, in `voice::DEFAULT_VOICE_BLEND`. It is part of the cache key; do not reorder or reformat it.
- Voice weights are normalized to 1.0 before blending, so the eight 0.13 entries become 0.125 each. Row selection still uses the phoneme token count.
- A voice change uses the same restart rule as speed: playing or generating restarts at the spoken word; paused or finished only records the voice for the next Play.
- Playbar `Prev`/`Next` move one visual paragraph and restart at that paragraph's first spoken block. While a session is active they start from the spoken paragraph; otherwise they start from the browse cursor.
- Playbar `Prev`/`Next` are no-ops at the document edges; they do not wrap or restart the same paragraph. The play/pause button reads `Pause` only in `State::Playing`; paused Play keeps the `space` semantics and starts from the browse cursor.
- First-audio timing uses `PlaybackPlayer::position_seconds`, so it counts consumed output frames. Cold includes audio open, asset verification/model load, worker spawn, first synthesis, and the 400 ms prebuffer; cached excludes model load.
- Cold first audio: median 3.75 s. The original 1.5 s budget was closed by the maintainer in December 2026, so this is an accepted measurement and no longer a release gate. Model load is about 2.35 s; audio open plus start-to-audio is about 1.25–1.4 s. Keep measuring it to catch regressions.
- Cached paragraph starts are about 10–11 ms, well under 150 ms. Ticket 34's benchmark is `tests/audio_latency.rs`, ignored by default.
- Inference thread precedence is `LISTENTOMYHOMEWORK_THREADS`, then the saved `inference_threads` setting, then physical cores minus one. There is no static eight-thread cap. Physical cores come from unique `(physical id, core id)` pairs in `/proc/cpuinfo`.
- The thread count persists in the `settings` table through `Library::set_inference_threads` and is edited in the Settings window's **Performance** section. Presets are 25/50/75/100% of the usable pool; a collapsed **Advanced** slider covers 1..=usable pool for an explicit custom value. A change applies the next time the model loads; the running inference thread is not restarted.
- Ticket 35's throughput benchmark is `tests/throughput.rs`, ignored by default, release build, three representative blocks after a warm-up. Final baseline is 5.02x–5.22x RTF with 7 threads (PASS vs 2x).
- `LISTENTOMYHOMEWORK_STARTUP_TRACE=1` prints main-entry-to-first-frame time and closes the window; `scripts/startup-bench.sh` runs it three times. Baseline is 182.1 ms median / 190.7 ms worst first frame, and the first frame reports the model as not loaded.
- Startup only resolves app data, checks model asset presence, opens `library.db`, reads settings and recents metadata, and reads the thread setting. Never add model load or document parsing there.
- Reading view layout is a virtual list keyed by font size and width. Do not return to laying out every paragraph each frame; a 1.18 MB document spiked zoom frames to about 215 ms.
- Offscreen paragraph heights are estimates; visible rows are measured. The total content height and scrollbar are approximate until rows have been seen, and height corrections can shift the viewport slightly.
- `LISTENTOMYHOMEWORK_PERF_DOC` opens a document at startup and drives the benchmark. `LISTENTOMYHOMEWORK_PERF_PLAY=1` starts playback and samples RSS; `LISTENTOMYHOMEWORK_PERF_FRAMES` and `LISTENTOMYHOMEWORK_PERF_MODEL_FRAMES` control the phases. Keep the model phase out of the default test run.
- `scripts/make-perf-doc.sh` must stay deterministic; the recorded document is 1,179,497 bytes, 212,835 words, and 1,906 paragraphs.
- The RSS number is cold-cache playback high-water, not model-load RSS. Model load alone is about 822 MB; 20 seconds of cold synthesis/playback peaks around 1.65 GB.
- PDFium is pinned to `bblanchon/pdfium-binaries` tag `chromium/8125` (PDFium 158.0.8125.0, BSD-3-Clause) in `scripts/install-pdfium.sh`. The tarball SHA-256 is `e1c3ce6e…d6659` and the Linux x64 library SHA-256 is `1c251efc…ca723`; the script verifies both before installing under `target/pdfium/lib`.
- The PDFium binary is not committed. `PdfiumEngine::open` resolves `LISTENTOMYHOMEWORK_PDFIUM`, then `<app-data>/pdfium`, the executable directory, the debug `target/pdfium/lib` install, then the system library. PDF fixture tests print a skip and return when none is present, so `cargo test` stays offline. Release builds do not search the debug install; install under `<app-data>/pdfium` or set `LISTENTOMYHOMEWORK_PDFIUM` for release manual checks.
- PDF geometry uses PDF points with a bottom-left page origin. `PdfPage.chars` holds mapped characters; characters without a mapping may appear as replacement or private-use code points. Ticket 41's `pdf_text::is_unreadable` rejects mostly damaged layers, and ticket 45 owns pages with no text.
- `pdfium-render` 0.9.6 is pinned to the `pdfium_8125` API with `thread_safe`; `Pdfium` bindings are process-wide and initialized once, so a document borrows the leaked instance for its lifetime. `PdfiumEngine` checks its own `OnceLock` before binding, so later PDF opens reuse the first instance instead of failing with `PdfiumLibraryBindingsAlreadyInitialized`.
- `pdf_layout::lines` uses baseline tolerance `0.3 * font`, horizontal line continuity `2.5 * font + 2`, and inline space insertion above `0.18 * font`. Column gutters are detected from narrow line extents with a minimum width of `1.25 * font`.
- Paragraph breaks use a column or spanning change, a font-size change over 15%, a baseline gap over `1.9 * font`, a baseline rise of more than `1 * font`, or a first-line indent over `0.75 * font` relative to the column's left edge. The rise rule keeps structure-ordered and spanning blocks from merging when reading order jumps upward.
- Full-width lines are excluded from gutter detection and tagged `spans_columns`. Spanning lines above the column content come first; remaining spanning lines come after all columns.
- PDF geometry golden fixtures store PDFium character dumps, not PDFium calls, so `cargo test` stays offline and independent of the installed library. `examples/dump_pdf_layout.rs` regenerates a dump from a fixture PDF, including `structure_order`.
- `PdfPage.structure_order` is `None` when PDFium finds no tree, no marked-content IDs, or no character maps to a tree ID. A partially valid order appends untagged characters in extraction order.
- `PdfiumEngine` opens a second low-level document handle from the same path solely for the structure walk; `pdfium-render` 0.9.6 exposes no page handle for structure-tree calls. `StructureDocument` closes that handle on drop.
- The structure walk is depth-capped at 64. Marked content inside `BT`/`ET` is visible to PDFium; tagged fixture content streams must put `BDC`/`EMC` inside the text object or `FPDFPageObj_GetMarkedContentID` returns -1.
- `pdf_layout` uses structure order only at line granularity. Characters inside a line still sort left-to-right, and untagged whitespace does not affect a line's rank.
- PDF speech text is rebuilt from `PdfParagraph.lines`, never from the already-joined paragraph text. Wrapped lines join with one space; a word hyphen joins lowercase continuations without the hyphen, while `Anglo-` + `Saxon` keeps it.
- Page-break stitching merges only the first paragraph of a page into the previous page's last paragraph, only when the previous text has no terminal `.!?…` and both paragraphs use the same font size within 15%.
- Unreadable-layer detection requires at least 8 damaged characters and a 20% damaged share, or 2 common mojibake markers and a 10% share. A page with text but no mapped characters is also unreadable; an empty page is not.
- Skip-block detection uses the top and bottom 12% as margin zones. Repeated margin text needs to appear on at least half the pages (minimum two); page-number shapes are skipped even on one page.
- The document body font is the font size carrying the most non-whitespace characters. Lines at 85% of body or less are labels; 90% or less in the bottom 35% is a footnote. Superscript characters are removed inside a line when they are at most 85% of the line font and raised by 12%.
- Table rows are three or more short fragments on one baseline, two or more short fragments on one column and baseline, or any line with two internal gaps above `1.8 * font`.
- Rotated text is skipped when the median glyph angle exceeds 15 degrees. Watermark-sized text is 2.5 times body or larger; large text at 1.5 times body repeated on half the pages is also skipped.
- The `pdf_skip` result stays parallel to the input page list so `pdf_text` keeps page indices for stitching and errors.
- Verse detection needs two neighbouring short-line stanzas with a stanza gap. A short line is at most 45 non-whitespace characters and at most 55% of the page width; stanza lines need left edges within one font size; the gap is at least 1.5 font sizes. A single stanza with no gap is intentionally not verse.
- `pdf_text::normalize` keeps verse lines separated by `\n`; prose still joins with spaces and de-hyphenates. `pdf_text::document` does not stitch verse across a page break.
- `tts::segment` treats `\n` as a hard TTS block boundary, so each verse line becomes its own block. Prose paragraphs carry no newlines, so sentence packing is unchanged. `SEGMENTATION_VERSION` is 4 (bumped for the best-effort G2P fallback and the PDF generated-whitespace fix); the cache-key golden digest changed each time.
- `pdf_reader::PdfReaderDocument::from_pages` keeps one `ReaderPage` per PDF page. A stitched paragraph is split into consecutive page runs, so the same global paragraph index renders on both source pages.
- `PdfLine.text_sources` maps line-text characters to `PdfLine.chars`; inserted spaces map to `None`. `pdf_text::normalize` expands that into `PdfParagraph.char_sources`, keeping one source box per normalized speech character.
- PDF page cards scale from PDF points to the available width and use `zoom` as a width multiplier. Text is painted black on a white card in both themes until ticket 64 owns the full page colour and chrome contract.
- `PdfReaderDocument::target_at` takes PDF page coordinates (bottom-left origin) and returns the paragraph plus word. The app converts the pointer position before calling it; line bounds provide a paragraph-start fallback for whitespace clicks.
- `PdfReaderDocument::open` extracts two warm-up pages and leaves the rest `ReaderPageState::Pending`. `ensure_through` extracts pages in order on demand; `ensure_all` runs before Playback builds its schedule.
- The 100 MB synthetic fixture shows its first page in 0.424 s median of five release runs, including the 100 MB read and SHA-256. Only 2 of 120 pages are extracted at open.
- A scanned page is a page where `pdf_text::has_text` is false, not a page whose reconstructed paragraph list happens to be empty. A text page with only skipped blocks stays a text page.
- `PdfReaderDocument::from_engine` renders scanned pages eagerly at open. Do not add page-image rendering to text pages; ticket 46 owns deferral for large scanned documents.
- `PdfReaderDocument::has_text` drives the whole-document `No text found` state. Cursor navigation stays paragraph-based, so scanned pages have no paragraph index to land on.
- EPUB rendering uses a semantic block model: headings, paragraphs with inline bold/italic/code/link runs, nested list items, quotes, pre code, image placeholders, and row-fallback tables. Publisher CSS is ignored in v1.
- EPUB block extraction must allow a DTD, treat an inline-only container as one paragraph, and unwrap table sections such as `tbody`. Do not emit one paragraph per text node.
- EPUB rendering and TTS share one flattening pass: headings, paragraphs, list items, quotes, and code become visual paragraphs; images and rules do not.
- `epub_blocks::parse_chapter` preserves `<br>` as a visual newline and `speech_text` turns it into a space. Trim the parsed spans rather than the raw text so inline styles and word ranges stay aligned.
- `EpubBlock.paragraph` maps each display block to its speech paragraph. Do not renumber speech paragraphs without rebuilding that mapping; highlights, click-to-play, and the playback schedule all use it.
- `epub_reading_view` virtualizes by block, not paragraph, because images and rules have no speech paragraph. Height estimates are keyed by font size and width, matching the text reading view.
- PDF selection uses `PdfLine.text` + `PdfLine.text_sources` and the reader's page/paragraph/line order. Copy preserves visual line breaks and hyphens; it does not apply `pdf_text` de-hyphenation.
- Selection hit tests snap to the nearest `PdfChar` box centre. Rotated and scanned text are not selectable; unusual multi-column layouts inherit the paragraph heuristics.
- Bookmark anchors store the document content hash, a normalized paragraph text key, the paragraph ordinal as a hint, the word index, and a character offset. Order: exact hash/key, rekey by paragraph key, approximate by ordinal, then stale.
- A moved file with the same hash re-links without touching anchors. Missing files keep anchors as unavailable. A changed hash resolves read-only; only an explicit jump rewrites the anchor to the current values.
- The bookmark schema needs `document_hash`, `paragraph_key`, `char_offset`, and a display-only `snippet`; `positions` should use the same resolver.
- Chapters are ordered by reading position; `[`/`]` collapse duplicate targets, while the Contents overlay keeps nested rows. The model is `Chapter { title, depth, target }` with `ChapterTarget::Paragraph` or `ChapterTarget::PdfPage`.
- PDF chapter jumps must stay lazy: `ensure_through(page)` only when the user selects the chapter. Do not call `ensure_all` during open or outline parsing.
- PDF outlines are read through `PdfBookmark::destination()` then a local GoTo action fallback. Depth is capped at 64 and top-level siblings at 10,000 to bound malformed outlines.
- Markdown/TXT chapter detection happens after the raw parsed cache is read. The parsed cache stores source text, so no cache version bump is needed for chapter splitting. ATX headings may have at most three leading spaces; fenced code suppresses heading detection.
- Keybindings persist as action-id/binding-string rows in `keybinds`. Binding strings use `Ctrl+`, `Alt+`, `Shift+`, and `Key::name()`; `$` is displayed for the default `Shift+Num4` line-end binding.
- `keymap::Keymap::from_entries` starts from defaults, applies saved rows, then migrates an old `reset_zoom = Num0` row to `Ctrl+0`. Unknown rows are ignored.
- While `capturing` is active, normal shortcuts are blocked. Escape cancels capture. Closing the keybind window clears capture so the keyboard cannot stay blocked.
- The keybind editor uses a three-column egui grid: action label, fixed-width binding button, Reset button. Preserve that alignment when adding actions.
- Settings is one window with a left tab column: Keybinds, Help, Model. `show_settings` plus `SettingsTab` replace the old `show_keybinds`, `show_help`, and `show_models` flags. Menu > Keybindings and Menu > Help open the matching tab; Menu > Settings opens Model. Opening Contents closes Settings and opening Settings closes Contents.
- Closing Settings always clears `capturing` and `keybind_error`; switching away from the Keybinds tab also clears them.
- Voice selection lives only in Settings > Playback: the `Default` row, each single voice, and the custom blend field. The transport bar must not gain a second voice trigger or popup.
- `step_word` in `app.rs` owns cross-paragraph word movement. It takes per-paragraph word counts, skips empty paragraphs, and returns `None` at the document edges; `ReadingState` stays paragraph-local.
- Markdown parsing uses `pulldown-cmark` 0.13.6 with tables, strikethrough, footnotes, and task lists. Inline images and HTML are skipped. Code blocks stay visible and speakable. Display and speech use the same string, so no source map is needed.
- Markdown parsing happens after the raw parsed cache is read; changing it does not need a cache version bump. Chapter targets are paragraph indices into the cleaned paragraph stream.

- Viewport follow uses `follow_scroll`: visible outlines do not move the view; an out-of-frame outline advances one viewport page and lands near the top when moving down or bottom when moving up. It tracks the browse cursor, never the spoken word.
- `0`/`$` use `line_edge_word` for text/EPUB galleys and source-box vertical overlap with `PdfLine` for PDFs. Scanned PDF pages are no-ops. Reset zoom is `Ctrl+0`; bare `0` is line start.
- `KokoroSynthesizer` splits text above the 510-row voice limit at a word boundary, then concatenates waveform and timing with sample/source offsets. Do not reintroduce a hard error at that limit.
- `about::APPLICATION_LICENSE` and `about::THIRD_PARTY_NOTICES` embed the top-level files with `include_str!`; the About window also shows the pinned model SHA-256 prefix and the ONNX Runtime 1.31.0 / PDFium 158.0.8125.0 versions. Keep those constants in step with `Cargo.lock`, `scripts/install-pdfium.sh`, and `THIRD_PARTY_NOTICES.md` when a runtime moves.
- The About window opens the Licenses and notices window; its text tabs use selectable monospace labels inside a 480 px scroll area. PDFium and Kokoro full license text stays upstream, linked from their tabs.
- Library schema version 2 adds `document_hash`, `paragraph_key`, `char_offset`, and `snippet` to `bookmarks`. Existing rows migrate with empty anchors and resolve through the ordinal as `approx` until rewritten.
- `bookmark::resolve` never guesses across a changed document silently. Exact requires both the stored document hash and paragraph key; a key match is `Rekeyed`, an in-range ordinal is `Approximate`, and a missing file is `Unavailable`.
- Only an explicit bookmark jump rewrites a rekeyed or approximate anchor. Loading a document resolves read-only; stale and unavailable rows stay visible but cannot be jumped to.
- `Library::relink_document` updates the path/hash/title on the same document id, so recents, bookmarks, and positions survive a move. A replacement whose SHA-256 differs from the stored content hash is refused.
- Selection uses character offsets, not bytes. `TextSelection::text` joins multi-paragraph selections with a blank line; PDF selection is copied from the reconstructed paragraph text, preserving the reader's line order rather than re-running de-hyphenation.
- The search overlay blocks reading shortcuts while its text field has focus. Enter and the Prev/Next buttons jump while it is open; `n`/`N` navigate once the field loses focus, with the window still open. `ReaderApp::search_text_focused` tracks that distinction.
- Highlight opacity is one shared value; the paragraph layer uses 45% of it so the word and cursor layers stay readable on top. Colours and opacity persist as `highlight.paragraph`, `highlight.word`, `highlight.cursor`, and `highlight.opacity`.
- Settings tabs are Keybinds, Help, Playback, Highlights, and Model. Playback persists `voice` and `speed_percent`; the RTF row reads the worker's most recent cache-miss synthesis.
- `TtsWorker::real_time_factor` is measured around synthesis plus FLAC encode on a cache miss; cache hits do not update it. A running player exposes it through `PlaybackPlayer::real_time_factor`.

- Linux packaging ships a tarball, not an AppImage. `ort` links ONNX Runtime 1.31.0 statically into the binary; PDFium 158.0.8125.0 is the only bundled shared library. Keep `libpdfium.so` beside the executable so `pdf::library_candidates` finds it. The package smoke uses `LISTENTOMYHOMEWORK_STARTUP_TRACE=1` and must see `startup first-frame:`. Build on `ubuntu-24.04` or newer; the static ORT cannot link on `ubuntu-22.04`.

- The app chrome is always dark (`#111111` surround, `#171717` panels); the page card follows the reading theme (`#ffffff` light, `#1c1c1c` dark). `page_style` owns page, text, rule, code, and quote colours, and `page_geometry` owns the 80% card / 72% measure.
- Reader text uses the embedded Liberation Serif `reader-serif` family; headings use `reader-serif-bold`. The four OTFs and the OFL license live in `assets/fonts/` and ship inside the binary; packaging also copies the OFL text.
- The transport clock is estimated from speech characters at 13.75 chars/s scaled by speed. `PlaybackPlayer::timing` reports elapsed/total; `seek_fraction` chooses a block by character weight. The seek thumb is draggable.
- Top-bar and transport controls are custom-painted; do not replace them with text buttons. The transport bar has no voice control; Settings > Playback is the only voice selector and its default row reads `Default`.
- `transport_layout` owns the full-width seek bar, the time position, the previous/play/next centers, and the right-edge volume group. The seek track spans the bar near its top, time is centred above it, and the icons sit lower. Hovering the track shows the time at the pointer in a tooltip; volume width shrinks on narrower windows.
- Search renders in a fixed bottom-left `egui::Area` above the transport bar, not an `egui::Window`. It overlays the page card without moving it. Keep the query, match count, Previous/Next, and close button, and keep search focus separate from match navigation (`n`/`N` work after the field loses focus).
- The volume slider has a painted speaker icon; zero volume draws the muted cross. Keep it left of the slider at the bottom right.

- Wheel scrolling sets `follow_suspended`; `follow_scroll` is skipped until a
  keyboard cursor, chapter, line-edge, or snap action clears the flag. Read
  `smooth_scroll_delta` for the active reading view; Ctrl+wheel arrives as a
  zoom event, not scroll, so it must not suspend follow.
- Contents is a flush-left 220 px `egui::Area` sidebar, pinned to the window's
  left edge below the top bar and above the transport bar. It overlays the page
  card; never convert it back to a floating window or a layout panel that
  reflows the card. It keeps a compact Contents header and Close button, no
  chapter icons or three-dot menus, and a full-width blue selected row.
- `ToggleContents` is a keymap action with default bare `c`. `Copy` stays
  `Ctrl+C`; a bare-`c` copy binding is a test-only construct and now conflicts
  with Contents.
- egui's global keyboard zoom stays disabled (`options.zoom_with_keyboard =
  false`). Ctrl+wheel and the zoom actions feed `ReadingState::zoom`, clamped
  50–250%, so chrome, transport, Settings, Search, and Contents never scale.
- PDF display is the PDFium raster of every page, rendered only when the page is
  visible, at display pixel width, and cached by page index. The text layer is
  invisible source boxes for click, selection, and highlights. Do not paint PDF
  prose with `reader_font` again.
- PDF paragraph highlights are one band per line. Word, selection, and search
  highlights union source boxes into per-line rounded bands with a small gap
  limit so columns do not merge. Do not return to per-character boxes.
- Highlight colours are stored once and composited by `color32_for_page`. Dark
  pages darken the same hue; the saved RGB values are never rewritten. PDF
  highlights paint over the raster, so they use 20% (paragraph) and 40% (word)
  of the stored opacity; text/EPUB/Markdown keep the full under-glyph colours.
- `default_intra_threads` is `physical_cores - 1` with no static cap, falling
  back to logical CPUs. The environment override still clamps to
  `MAX_INTRA_THREADS = 64`. Settings shows 25/50/75/100% presets of the usable
  pool, with 100% as the computed default, plus a collapsed Advanced slider
  from 1 to the usable pool. A saved non-preset value keeps applying and reads
  `(custom)` until a preset or the slider is used.

## Watch out

- cpal 0.18 streams start paused; `stream.play()` is required.
- `AudioOutput::open` requests a f32 default output config and returns an error otherwise.
- The playback example needs a real audio device; do not add it to the default test run.
- The recents-open crash did not reproduce on the 2026-12-04 retest. Loading every existing recent headlessly succeeds; no core dump exists. Do not change the recents path until the user reports a terminal panic with `RUST_BACKTRACE=1` or a reproducible item.
- Ticket 67 is resolved; tickets 62 and 63 are unblocked.
- Search still sets `keys_blocked` while its window is open so typing cannot move the cursor. `n`/`N` are routed only when the query field does not own focus; do not move them into the general shortcut block while the field is focused.
- Re-link must keep the same document id. Inserting a new row would orphan recents, positions, and bookmarks.
- Bookmark rows written before schema version 2 have empty anchors. `bookmark::resolve` intentionally treats them as `Approximate` by ordinal; do not delete them during migration.
- PDF selection maps through `PdfReaderDocument::char_at`, not `target_at`; `target_at` returns a word and would lose the exact drag endpoint.
- `Ctrl+C` is a keymap action. Do not add a second copy path in the views. egui-winit sends the default `Ctrl+C` as `egui::Event::Copy` rather than a `Key::C` press, so `ReaderApp::copy_shortcut_pressed` also accepts that event when the Copy binding is the default and no text widget has focus. `eframe` must keep the `clipboard` feature enabled; without it egui-winit stores copies in an in-process buffer and the system clipboard never changes.
- Do not re-add separate Keybindings or Help windows, or a floating Recents window. Keep the single Settings window and the nested Recents menu.
- Do not reintroduce a transport voice control or a second voice menu. Do not turn the search strip back into an `egui::Window`; keep it a fixed bottom-left `egui::Area` above the transport bar. Do not restore Keybindings/Help to the Reading submenu.
- Keep Settings > Help as a plain usage guide. Do not turn it back into a dynamic shortcut table; shortcuts stay in Settings > Keybinds.
- Keep the transport responsive: icon spacing and volume width shrink on narrow windows. Keep the seek track as a thin full-width bar above the icon row with centred time and a hover timestamp tooltip; the no-overlap test covers widths down to 500 px.
- Ticket 65's list chrome is still open. The bundled Liberation Serif bold face now supplies visual heading weight; keep using `reader-serif-bold` for headings and do not fake bold by changing the text.
- Do not re-enable egui `zoom_with_keyboard`; it scales the entire UI including chrome and transport. Reading zoom belongs to `ReadingState`.
- Keep PDF page rasterization lazy. `ensure_through` extracts text only; `render_page_image` is called by the view for visible pages, and textures are cleared when the document or display width changes.
- Keep the invisible PDF text layer aligned with `PdfCharSource` boxes. Do not replace click, drag, or highlight mapping with raster coordinates. PDF highlight bands must stay translucent because they paint over the raster text; do not restore full-opacity fills.
- Contents must close when Settings, Search, Bookmarks, or About opens. Keep the sidebar an `Area` overlay; do not turn it into an `egui::Window` or `SidePanel`.
- `Ctrl+C` copy is unchanged. Bare `c` belongs to the Contents sidebar; if a user remaps Copy to bare `c`, the keymap conflict check rejects it like any other duplicate.
- Ticket 64's reference files are tracked. Do not overwrite or delete `references/reference-layout.png` or `references/current-bad-ui.png`.
- Keymap defaults now include `LineStart = 0`, `LineEnd = $` (`Shift+Num4`), and `ResetZoom = Ctrl+0`. The `from_entries` migration must keep moving an old bare-`0` reset-zoom row.
- `keymap` actions are the source of truth for shortcuts. Do not add another hard-coded key check; add an `Action`, default, label, help row, and route it through the keymap.
- Capture mode must remain isolated: block shortcuts, accept Escape to cancel, and clear capture when the window closes.
- `follow_scroll` deliberately does not recenter a visible outline. It follows the browse cursor, not playback, and must stay independent of the `z` snap-to-spoken path.
- `0`/`$` are visual-row edges, not paragraph edges. Keep the text/EPUB galley row mapping and the PDF `PdfLine` y-overlap mapping aligned; scanned pages stay no-ops.
- Ticket 65 is the place for remaining Markdown visual styling. Do not silently strip Markdown in `chapters` or TTS; the display and speech model now share one cleaned paragraph stream.
- Playback is wired document-wide. `PlaybackPlayer` owns the generation/decode windows and cancellation; do not add a second queue for speed or voice.
- Default tests must stay offline and use temporary app-data directories.
- PDF fixture tests need `scripts/install-pdfium.sh` or `LISTENTOMYHOMEWORK_PDFIUM`; without a library they skip. Do not commit the 7.7 MB `libpdfium.so` or download it at test time.
- Keep PDF parsing behind `pdf::PdfEngine`. The reader and TTS layers must not import `pdfium-render`; `pdf_layout` consumes `PdfChar` geometry only.
- `pdf_layout` is page-local and heuristic. Keep normalisation, dehyphenation, and page-break stitching in `pdf_text`; keep header/footer, footnote, table, rotation, and watermark filtering in `pdf_skip`. Ticket 43 owns verse detection.
- Keep `PdfLine.chars` with the reconstructed line. PDF click, selection, and highlight mapping need the original character boxes.
- `pdf_text::document` skips empty pages without an error and returns one `UnreadableTextLayer { page_index }` error for the first damaged page. `PdfReaderDocument` keeps those empty pages as `ReaderPageState::Scanned` and `from_engine` renders their image; a missing image still shows the placeholder label.
- Do not replace PDF page rendering with the text reading view: highlights and clicks must use `PdfChar` source boxes, not egui galley glyph rects. Keep `PdfParagraph.char_sources` aligned with normalized speech text; a normalization change must update the source map.
- `PdfReaderDocument::open` must keep the first-page path lazy. Only the two warm-up pages are extracted at open; do not move `ensure_all` into `open_path`. Playback extracts the rest synchronously before it builds the schedule, which is fine for the 120-page fixture but would need a background schedule for thousands of pages.
- Verse detection is deliberately conservative: it needs a stanza gap. Do not drop that requirement to catch single-stanza poems without a real fixture; short prose stanzas will regress.
- Never pass prose text with embedded newlines into `tts::segment`; newlines are now hard block boundaries reserved for verse. Keep `pdf_text` prose joining and `paragraph::segment` behaviour.
- `pdf_skip` runs before paragraph reconstruction, so skipped lines never become paragraphs. It strips superscript characters from retained lines, so `PdfLine.chars` and `text` stay consistent when a marker is removed.
- `pdf_skip::SkipStats` makes the cross-page counters incremental. Lazy extraction filters each page when it is added, using the pages loaded so far; warm-up pages seed the repeated-margin and body-font statistics. Eager `from_pages` still filters against the whole document.
- `pdf_text::push_page` exposes the incremental paragraph pass. A continuation on a later page merges into the previous paragraph and returns the new page's line run, so paragraph indices already issued do not move.
- `pdf_layout::cluster_lines` caches each candidate line's baseline, font, and horizontal extent. Do not reintroduce per-character medians over every group; that made one 80-line page take about 196 ms in release.
- The skip heuristics are deliberately blunt: small body text may be removed if it is below 85% of the dominant font, and wide justified gaps can look like table cells. Revisit with real fixtures before widening the thresholds.
- A spanning line below the top of the columns is appended after every column. Mid-page full-width blocks are not interleaved by vertical position; revisit only if a real fixture needs it.
- PDFium bindings are process-wide and initialized once by the first `Pdfium::new`; later library paths do not replace them. `PdfiumEngine::open_with_library` must keep reusing the existing instance, not call `Pdfium::bind_to_library` again. Do not unload the library while a document lives.
- `PdfPageStructureTree` in `pdfium-render` 0.9.6 has no public element accessors. Keep structure extraction behind `pdf.rs` and do not leak raw PDFium handles into `pdf_layout` or the reader.
- Keep EPUB XHTML parsing in `epub_blocks`; it consumes raw chapter strings from `epub.rs` and must not depend on app or playback state. `epub_reader` owns the block-to-paragraph mapping.
- `epub_blocks` skips `script`, `style`, `head`, and non-block nested content. Do not add publisher CSS handling to the block parser; CSS fidelity is optional later work.
- EPUB image and rule blocks render but have no speech paragraph. Any new non-speech block must also return `None` from `speech_text` and keep `EpubBlock.paragraph` unset.
- EPUB word ranges come from `display_text` (with `<br>` newlines) while playback source ranges come from `speech_text` (newline as space). Both keep one character per break, so ranges align; changing that replacement to delete characters will break word highlights.
- Model downloads must never start automatically; only the **Download** button calls `DownloadJob::start`.
- `ModelStore::present()` checks existence only. Digest verification happens on download and in `ModelStore::verify()`, which `KokoroModel::load` calls before ONNX load.
- A debug-build Kokoro load measured 15.6 s on the 8-core baseline; latency work belongs to tickets 34/35/36, not the G2P seam.
- Keep `ort` out of G2P unit tests so `cargo test` needs no model or runtime device.
- Keep the crate and binary name `listentomyhomework`. Tooling has rewritten it to the directory name once; check `Cargo.toml` after dependency commands.
- Real-model checks can reuse the verified assets at `/home/jonesjc/.cache/ltmh-kokoro-bench`; `/tmp/ltmh-kokoro-smoke` was removed on this host.
- `tts::segment` currently caps strictly at 450 chars and lacks OpenReader's quote merge, citation filter, and overflow-to-punctuation rule. A segmentation change must bump `SEGMENTATION_VERSION`; do not hide it inside the TTS worker ticket.
- `timing::word_timings` expects one duration per encoded phoneme plus the two pad tokens. Keep `G2p::tokenize` and `KokoroModel::synthesize` on the same phoneme string or the counts diverge.
- Word timing is cached and rendered. Highlighting uses the queue position against a timeline rebuilt at each start or seek; every appended block must keep audio order and timeline order identical.
- `space` while paused starts from the browse cursor rather than resuming the exact paused word, following desires story 25; `PlaybackPlayer::toggle` owns the decision.
- Word and paragraph clicks hit-test painted glyph rects, not character indices, so the end of a line still selects the word under the pointer.
- A start/seek reloads the queue from decoded PCM; it never rewinds consumed samples.
- `h`/`l` seek is clamped to already-decoded audio; a relative seek while generating, or past the decoded window, is a no-op. Target seeks (click, `Enter`, cursor start) cancel and restart at the target block.
- The first Play loads the model synchronously (debug ~15 s) and opens the audio device before the model, so a device failure does not reload the model.
- Playback starts once 400 ms of decoded audio is queued; a final clip shorter than that starts once no more blocks are coming.
- The generation window is `current + 1 ..= current + 6`; the decode window is `next_block <= current + 2`. Before the first start it may decode more to reach the prebuffer.
- A seek cancels all jobs and recreates the window at the target block; prioritisation comes from job order, not a priority queue.
- Voice and speed persist through Settings > Playback. A voice change keeps the existing restart rule: playing or generating restarts at the spoken word; paused or finished only records the voice for the next Play.
- A custom voice blend must use the bundled eight voice names; a missing voice file surfaces as a synthesis I/O error. Parsing validates syntax and positive weights, not asset presence.
- `PlaybackPlayer::is_playing` means `State::Playing` only. Generating blocks cannot be paused, so the playbar shows `Play` and treats a click as the existing no-op `toggle` during the initial generation window.
- The latency benchmark needs an audio device and disk-backed assets. `/tmp` is tmpfs on the baseline, so use `/home/jonesjc/.cache/ltmh-kokoro-bench` and `--release`; the OS page cache is warm, so it is not a true cold-disk measurement.
- `LISTENTOMYHOMEWORK_THREADS` overrides the saved intra-op setting for one-off benchmarks; it is not persisted. Ticket 35 wired the persisted setting.
- Speed changes while paused only record the value; the next Play starts from the browse cursor. Do not add a label to the playbar; keep it minimal for ticket 33.
- The current `strip_bracketed_citations` removes every square-bracket group and runs after block hashing. Replace it with the exact citation/bracket filter when that change is scheduled.
- `TtsJob::wait` blocks; the UI should poll or move it off the frame thread, and ticket 29 cancels stale jobs instead of letting their results play.
- The real-model worker smoke `tests/tts_worker_smoke.rs` is `#[ignore]`d and includes the long-block split check; run it against `/home/jonesjc/.cache/ltmh-kokoro-bench`.

## Suggested skills

- `tdd` — chapter detection and keymap persistence tests.
- `code-review` — Standards and Spec review before resolving each ticket.
- `domain-modeling` — only if chapter/keymap terminology settles into new glossary terms.
- `grilling` — design branches for ambiguous reading-cursor and line-edge work.

## Verification

```
cargo test
cargo clippy --all-targets -- -D warnings
cargo build
cargo build --release
```

Real-model smoke, only after ticket 23 assets are present:

```
LISTENTOMYHOMEWORK_DATA_DIR=/home/jonesjc/.cache/ltmh-kokoro-bench cargo test --test kokoro_smoke -- --ignored --nocapture
LISTENTOMYHOMEWORK_DATA_DIR=/home/jonesjc/.cache/ltmh-kokoro-bench cargo test --test tts_worker_smoke -- --ignored --nocapture
```

The worker smoke includes a long block above the 510-row voice limit; it must
split and stitch rather than fail.

Latency benchmark on disk-backed assets:

```
LISTENTOMYHOMEWORK_DATA_DIR=/home/jonesjc/.cache/ltmh-kokoro-bench cargo test --release --test audio_latency -- --ignored --nocapture
```

Throughput benchmark on disk-backed assets:

```
LISTENTOMYHOMEWORK_DATA_DIR=/home/jonesjc/.cache/ltmh-kokoro-bench cargo test --release --test throughput -- --ignored --nocapture
```

Memory and scroll/zoom benchmark (release, real display; model phase needs
assets and an audio device):

```
cargo build --release && scripts/perf-bench.sh
LISTENTOMYHOMEWORK_DATA_DIR=/home/jonesjc/.cache/ltmh-kokoro-bench \
LISTENTOMYHOMEWORK_PERF_PLAY=1 LISTENTOMYHOMEWORK_PERF_MODEL_FRAMES=1200 \
  scripts/perf-bench.sh /tmp/ltmh-perf/large-book.txt 1
```

Cold start benchmark (needs a display):

```
cargo build --release && scripts/startup-bench.sh
```

PDF first-page benchmark:

```
LISTENTOMYHOMEWORK_PDFIUM="$PWD/target/pdfium/lib/libpdfium.so" \
LISTENTOMYHOMEWORK_PDF_PERF_DOC=/tmp/ltmh-pdf-100mb.pdf \
  cargo test --release --test pdf_first_page -- --ignored --nocapture
```

Mark the ticket `Status: resolved` with checked criteria and the commit hash under `## Comments`, then commit.
