# Handoff: reading, segmentation, cache, playback, and speech seams

**Date:** 2026-12-04
**Repo:** `/home/jonesjc/Documents/Vault/1_projects/listentoyourhomework`
**Next focus:** ticket 28, `.agents/issues/listentomyhomework/issues/28-playback-highlights.md` (implementation)

## State

Ticket 27 is resolved in `e370901`; tickets 02, 05, and 16–27 are resolved. `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `cargo build` are clean.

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
- `g2p::tokenize` returns `Tokenized`: the phoneme string plus `SpeechToken { text, whitespace, phonemes }` for timing.
- `timing::word_timings` maps Kokoro duration frames to `TimedWord` values with sample offsets and source character ranges.
- `tts_worker::TtsWorker` runs one inference thread, serves cache hits on the caller thread, and returns `TtsResult { audio, timing, cache_hit }`.
- `tts_worker::KokoroSynthesizer` connects G2P, Kokoro, and word timing behind the `SpeechSynthesizer` trait.
- `audio_cache::AudioCache::read_block`/`write_block` store FLAC plus a `.timing.json` and `.timing.sha256` sidecar.

TTS generation and audio playback are not wired into `ReaderApp` yet.

## Read first

1. `.agents/issues/listentomyhomework/spec.md` — contract, seams, testing decisions.
2. `.agents/issues/listentomyhomework/issues/05-segmentation-port.md` — segmentation and timing rules to port.
3. `.agents/docs/desires.md` — G2P, segmentation, model delivery, and audio pipeline sections.
4. `.agents/glossary.md` — use `TTS block`, `Cache key`, `Segmentation version`, and `Document` exactly.
5. `.agents/docs/manual-kokoro-smoke.md` — real-model smoke check.

## Next ticket: playback highlights

Ticket 28 `.agents/issues/listentomyhomework/issues/28-playback-highlights.md` renders the playback paragraph and word highlights, with `z` to snap the view. Its blockers 18, 26, and 27 are resolved.

Consume `TtsResult.timing`; sample offsets are relative to the block, and `source` is a character range in the block text. Audio is FLAC bytes, so ticket 28 also needs a decoder (claxon is currently a test-only dev-dependency) and the playback clock that turns elapsed output time into the active word. Keep the browse cursor independent.

Ticket 29 seeks next, ticket 30 adds the prefetch window, and ticket 64 is the visual target for the reader layout.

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
- `timing::TimedWord` uses sample offsets relative to the block; `source` is a character range, not bytes. `source_ranges` uses an LCS anchor map against `reading::word_ranges`.
- Word timing is persisted beside the audio as `<digest>.timing.json` + `.timing.sha256`; both checksums must match or the pair reads as a miss. The sidecar decision belongs to ticket 27.
- FLAC encoding uses `flacenc` 0.5.1 at its default fixed-block setting (16-bit mono, 24 kHz). `claxon` is test-only for decoding checks.
- TTS cache hits are served on the caller thread; one mutex serializes all cache reads and writes in a process so the hit path cannot delete an in-flight entry.
- Cancellation is checked before synthesis, after synthesis, and after FLAC encoding. A cancelled job writes nothing.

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
- `tts::segment` currently caps strictly at 450 chars and lacks OpenReader's quote merge, citation filter, and overflow-to-punctuation rule. A segmentation change must bump `SEGMENTATION_VERSION`; do not hide it inside the TTS worker ticket.
- `timing::word_timings` expects one duration per encoded phoneme plus the two pad tokens. Keep `G2p::tokenize` and `KokoroModel::synthesize` on the same phoneme string or the counts diverge.
- Word timing is cached but not rendered. Ticket 28 consumes `TtsResult.timing` for highlights and needs a FLAC decoder plus a playback clock.
- The current `strip_bracketed_citations` removes every square-bracket group and runs after block hashing. Replace it with the exact citation/bracket filter when that change is scheduled.
- `TtsJob::wait` blocks; the UI should poll or move it off the frame thread, and ticket 29 cancels stale jobs instead of letting their results play.
- The real-model worker smoke `tests/tts_worker_smoke.rs` is `#[ignore]`d and was not run in ticket 27 because `/tmp/ltmh-kokoro-smoke` was absent.

## Suggested skills

- `tdd` — ticket 28 highlight timing and playback-clock slices.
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
LISTENTOMYHOMEWORK_DATA_DIR=/tmp/ltmh-kokoro-smoke cargo test --test tts_worker_smoke -- --ignored --nocapture
```

Mark the ticket `Status: resolved` with checked criteria and the commit hash under `## Comments`, then commit.
