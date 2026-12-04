# Handoff: reading, segmentation, cache, playback, and speech seams

**Date:** 2026-12-03
**Repo:** `/home/jonesjc/Documents/Vault/1_projects/listentoyourhomework`
**Next focus:** ticket 26, `.agents/issues/listentomyhomework/issues/26-word-timing.md` (implementation)

## State

Ticket 05 is resolved; tickets 02, 05, and 16–25 are resolved. `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `cargo build` are clean.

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
- `g2p::G2p` converts text to Kokoro phonemes and ids; `g2p::EnglishG2p` wraps `misaki-rs` with a letter-name fallback for unknown words.

TTS generation and audio playback are not wired into `ReaderApp` yet.

## Read first

1. `.agents/issues/listentomyhomework/spec.md` — contract, seams, testing decisions.
2. `.agents/issues/listentomyhomework/issues/05-segmentation-port.md` — segmentation and timing rules to port.
3. `.agents/docs/desires.md` — G2P, segmentation, model delivery, and audio pipeline sections.
4. `.agents/glossary.md` — use `TTS block`, `Cache key`, `Segmentation version`, and `Document` exactly.
5. `.agents/docs/manual-kokoro-smoke.md` — real-model smoke check.

## Next ticket: word timing

Ticket 26 maps Kokoro duration frames through token spans to source text offsets. Ticket 05 recorded the rules to port and drop, the pause behavior, and the duration-align method; read its `## Answer` first.

Ticket 26 should keep timing pure and model-free in default tests. It needs the Misaki token stream (`text`, `whitespace`, `phonemes`) from `G2p`, not only `Vec<i64>` ids. `Synthesis.durations` already includes the leading and trailing pad tokens; the leading pad must be counted before the first word.

Tickets 27+ follow the TTS worker. Ticket 64 is the visual target for the reader layout and follows the playback tickets.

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
- English G2P uses `misaki-rs` 0.11.0 pinned with `=`, espeak disabled. The Kokoro vocabulary is embedded in `src/g2p.rs` and checked against `tests/fixtures/kokoro_vocab.json`.
- Square-bracket citations are stripped before G2P; unknown words are spelled by letter name; phoneme characters outside the Kokoro vocabulary are dropped.
- `tests/fixtures/g2p.json` freezes phoneme output. Rerun it deliberately after any `misaki-rs` upgrade.
- Ticket 05 recommends porting OpenReader's sentence split, quoted-dialogue merge, punctuation-aware 450-char overflow, citation/bracket filter, and natural-punctuation pauses. See its `## Answer` for the port/drop list.
- Ticket 05 recommends filtering citations/brackets on the visual paragraph before TTS block splitting, so `Block` text matches the speech and the cache key stays honest. v1 default recommendation: citations on, square brackets skipped.
- Word timing comes from Kokoro duration frames: 600 samples per frame at 24 kHz, leading pad counted, punctuation excluded from word spans, no Whisper.

## Watch out

- cpal 0.18 streams start paused; `stream.play()` is required.
- `AudioOutput::open` requests a f32 default output config and returns an error otherwise.
- The playback example needs a real audio device; do not add it to the default test run.
- Do not wire TTS or playback into the app until their tickets call for it.
- Default tests must stay offline and use temporary app-data directories.
- Model downloads must never start automatically; only the **Download** button calls `DownloadJob::start`.
- `ModelStore::present()` checks existence only. Digest verification happens on download and in `ModelStore::verify()`, which `KokoroModel::load` calls before ONNX load.
- A debug-build Kokoro load measured 15.6 s on the 8-core baseline; latency work belongs to tickets 34/35/36, not the G2P seam.
- Keep `ort` out of G2P unit tests so `cargo test` needs no model or runtime device.
- Keep the crate and binary name `listentomyhomework`. Tooling has rewritten it to the directory name once; check `Cargo.toml` after dependency commands.
- Real-model checks can reuse the verified assets at `/tmp/ltmh-kokoro-smoke`.
- `tts::segment` currently caps strictly at 450 chars and lacks OpenReader's quote merge, citation filter, and overflow-to-punctuation rule. Do not change block boundaries inside ticket 26; a segmentation change must bump `SEGMENTATION_VERSION`.
- `G2p::tokens()` returns only ids. Ticket 26 needs the Misaki token stream (`text`, `whitespace`, `phonemes`) to recover per-word token spans.
- The current `strip_bracketed_citations` removes every square-bracket group and runs after block hashing. Replace it with the exact citation/bracket filter when that change is scheduled.

## Suggested skills

- `tdd` — ticket 26 duration-to-word timing fixtures and source mapping.
- `code-review` — Standards and Spec review before resolving ticket 26.
- `code-review` — Standards and Spec review before resolving each ticket.
- `domain-modeling` — only if G2P terminology settles into new glossary terms.

## Verification

```
cargo test
cargo clippy --all-targets -- -D warnings
cargo build
```

Real-model smoke, only after ticket 23 assets are present:

```
LISTENTOMYHOMEWORK_DATA_DIR=/tmp/ltmh-kokoro-smoke cargo test --test kokoro_smoke -- --ignored --nocapture
```

Mark the ticket `Status: resolved` with checked criteria and the commit hash under `## Comments`, then commit.
