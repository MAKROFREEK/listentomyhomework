# Handoff: reading, segmentation, cache, playback, and speech seams

**Date:** 2026-12-03
**Repo:** `/home/jonesjc/Documents/Vault/1_projects/listentoyourhomework`
**Next focus:** ticket 25, `.agents/issues/listentomyhomework/issues/25-english-g2p.md`

## State

Ticket 24 landed in `eddbdfb`; tickets 16–24 and research ticket 06 are resolved. `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `cargo build` are clean.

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

TTS generation and audio playback are not wired into `ReaderApp` yet.

## Read first

1. `.agents/issues/listentomyhomework/spec.md` — contract, seams, testing decisions.
2. `.agents/issues/listentomyhomework/issues/25-english-g2p.md` — acceptance criteria.
3. `.agents/docs/desires.md` — G2P, segmentation, model delivery, and audio pipeline sections.
4. `.agents/glossary.md` — use `TTS block`, `Cache key`, `Segmentation version`, and `Document` exactly.
5. `.agents/docs/manual-kokoro-smoke.md` — real-model smoke check.

## Next ticket: English G2P seam

Ticket 25 adds a language-extensible G2P trait and an English implementation: phoneme tokens, punctuation and quoted dialogue, citation handling, unknown-word fallback, and stable fixture output. Keep the seam independent from ONNX so tokenization tests stay offline. The Kokoro vocabulary lives in the upstream `config.json`; do not guess ids without a fixture check.

Ticket 26 is blocked by 05, 20, and 25. Ticket 05 is still open research. Tickets 27+ follow the TTS worker.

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

## Suggested skills

- `tdd` — ticket 25 G2P fixtures and fallback behaviour.
- `code-review` — Standards and Spec review before resolving each ticket.
- `research` — only if ticket 05 is picked up before the TTS chain.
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
