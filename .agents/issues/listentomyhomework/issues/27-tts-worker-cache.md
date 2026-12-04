# 27: TTS worker with audio cache integration

Type: task

**What to build:** Generate TTS blocks on a dedicated inference thread and persist them in the audio cache.

**Blocked by:** 21 (audio cache store), 24 (ONNX Runtime CPU synthesis smoke), 25 (English G2P seam)

**Status:** resolved

- [x] A cache miss synthesizes a block and writes it to the cache.
- [x] A second request for the same block is a cache hit.
- [x] Generation runs on one dedicated inference thread.
- [x] Cancellation during generation does not corrupt the cache.

## Comments

Completed in `e370901`.

`tts_worker::TtsWorker` owns one dedicated inference thread. A request checks
`AudioCache::read_block` on the caller thread so a cached block never waits
behind synthesis; a miss is queued. The worker re-checks the cache before
synthesizing, so a duplicate queued while the first block is generating becomes
a hit instead of a second synthesis.

`SpeechSynthesizer` is the inference seam. `KokoroSynthesizer` is the real path:
`EnglishG2p::tokenize`, Kokoro phoneme ids, voice row selected by token count,
`KokoroModel::synthesize`, then `timing::word_timings`. Default tests use a fake
synthesizer, so the suite stays offline.

Decision: word timing is persisted with the audio entry. A cache hit cannot
recompute timing without re-synthesizing, and ticket 28 needs it. An entry is
`<digest>.flac` + `.sha256` + `.timing.json` + `.timing.sha256`; both checksums
must match, and an incomplete or corrupt pair is removed as a miss.

Cancellation is checked before synthesis, after synthesis, and after FLAC
encoding. A cancelled job writes nothing, and a dropped worker stops draining
its queue. Cache reads and writes in one process share a mutex, so the
caller-thread hit path cannot delete an in-flight entry.

FLAC is `flacenc` 0.5.1 at its default fixed-block setting; ticket 06's libFLAC
level 5 measurement is the format decision, and flacenc has no level knob.
Encoding is 16-bit mono at 24 kHz.

Pre-ticket audio entries have no timing sidecar and read as misses once. This is
a cache format extension, not a speech change, so `SEGMENTATION_VERSION` is not
bumped; audio is disposable and regenerates.

No default voice blend yet; the worker takes the voice string as given. Blends
belong to ticket 32.

Verification: `cargo test` (99 unit + 4 integration tests, 2 ignored real-model
tests), `cargo clippy --all-targets -- -D warnings`, and `cargo build` are
clean. `tests/tts_worker_smoke.rs` adds an ignored real-model check but was not
run because the Kokoro assets are absent from `/tmp/ltmh-kokoro-smoke`; manual
steps are in `.agents/docs/manual-kokoro-smoke.md`.
