# 32: default voice blend and overrides

Type: task

**What to build:** Ship the default eight-voice blend and allow single-voice or custom-blend overrides.

**Blocked by:** 27 (TTS worker with audio cache integration)

**Status:** resolved

- [x] The default blend is active on first run.
- [x] A single voice and a blend string can both be selected.
- [x] Voice string and speed are part of the cache key.
- [x] The voice menu lists available voices and the active choice.

## Comments

Completed in `31d872d`.

- `voice::VoiceMix` parses `af_heart` and `name(weight)+name(weight)` strings
  and normalizes the weights to 1.0. `voice::DEFAULT_VOICE_BLEND` is the exact
  spec string, and `ReaderApp` starts with it active on first run.
- `KokoroSynthesizer` still chooses the style row by token count, then sums the
  256-float row from every voice in the override by normalized weight.
- `tts::CacheKey` already included the voice string and speed; the existing
  component test covers both. Every override string therefore has its own cache
  identity, and the default blend string is stable and exact.
- The playbar voice menu shows the active choice, the default blend, the eight
  voices, and a custom blend field. A live voice change restarts at the spoken
  word, like a speed change; while paused it only records the choice for the next
  Play.
- Manual script: `.agents/docs/manual-voice.md`.
- The real-model worker smoke now synthesizes the default blend as well as a
  single voice against the pinned assets. It passed at 786 ms for the first
  single-voice block and 17.75 s total for the run including model load.
- Verification: `cargo test` (124 unit + 4 integration tests, 3 ignored
  real-model tests), `cargo clippy --all-targets -- -D warnings`, and
  `cargo build` are clean.

The listening check in the manual script was not run here; the real-model
synthesis smoke was.
