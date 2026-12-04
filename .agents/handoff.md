# Handoff: reading, segmentation, cache, and playback seams

**Date:** 2026-12-03
**Repo:** `/home/jonesjc/Documents/Vault/1_projects/listentoyourhomework`
**Next focus:** ticket 23, `.agents/issues/listentomyhomework/issues/23-kokoro-download.md`

## State

HEAD is `fcd0f36`. Tickets 16–22 and research ticket 06 are resolved; `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `cargo build` are clean.

- TXT/Markdown load through `document::Document`; parsed text is cached by content hash.
- `paragraph::segment` produces visual paragraphs; `reading::word_ranges` produces word boundaries.
- `reading::ReadingState` owns the browse cursor, word cursor, zoom, and theme.
- `app::ReaderApp` renders the reading view and handles navigation, zoom, and theme keys.
- `tts::segment` produces 450-character TTS blocks; `tts::CacheKey` covers content hash, block hash, voice, speed, and segmentation version.
- `audio_cache::AudioCache` stores FLAC blocks with checksum sidecars and atomic writes.
- `playback::PlaybackQueue` handles the 400 ms prebuffer, pause/resume, and underruns.
- `audio_output::AudioOutput` runs cpal output on a dedicated thread.

TTS generation and audio playback are not wired into `ReaderApp` yet.

## Read first

1. `.agents/issues/listentomyhomework/spec.md` — contract, seams, testing decisions.
2. `.agents/issues/listentomyhomework/issues/23-kokoro-download.md` — acceptance criteria.
3. `.agents/docs/desires.md` — model delivery, audio pipeline, and cache sections only.
4. `.agents/glossary.md` — use `TTS block`, `Cache key`, `Segmentation version`, and `Document` exactly.
5. `.agents/docs/manual-reading-view.md` and `.agents/docs/manual-audio-output.md` — GUI/device checks.

## Next ticket: Kokoro model and voice download

Ticket 23 owns model and voice asset delivery into `AppData.models`: pinned SHA-256 verification, progress reporting, resumable download, and no silent multi-hundred-MB fetch. `sha2` already exists. There is no HTTP client dependency yet, so choose one deliberately (the default test run must not use the network).

Tickets 24 and 25 depend on 23. Ticket 05 is still open research and blocks 26. Ticket 60 follows the TTS worker.

## Decisions recorded in code and tickets

- Audio cache format is FLAC, 24 kHz mono; see ticket 06 for measurements.
- `app_data::write_atomic` is shared by parsed and audio caches.
- Audio entries use `<cache-key-digest>.flac` plus `.sha256`; corrupt entries become cache misses.
- Playback pauses by gating the queue, not the cpal stream.
- `rustfmt` on `src/lib.rs` recursively formats every module; format only files intentionally changed to avoid unrelated churn.
- `.agents/handoff.md` is the canonical handoff path; the dated ticket 16 handoff was moved here.

## Watch out

- cpal 0.18 streams start paused; `stream.play()` is required.
- `AudioOutput::open` requests an f32 default output config and returns an error otherwise.
- The playback example needs a real audio device; do not add it to the default test run.
- Do not wire TTS or playback into the app until their tickets call for it.
- Default tests must stay offline and use temporary app-data directories.

## Suggested skills

- `tdd` — ticket 23 download/verification seams.
- `code-review` — Standards and Spec review before resolving each ticket.
- `research` — only if ticket 05 is picked up before the TTS chain.
- `domain-modeling` — only if download or model terminology settles into new glossary terms.

## Verification

```
cargo test
cargo clippy --all-targets -- -D warnings
cargo build
```

Mark the ticket `Status: resolved` with checked criteria and the commit hash under `## Comments`, then commit.
