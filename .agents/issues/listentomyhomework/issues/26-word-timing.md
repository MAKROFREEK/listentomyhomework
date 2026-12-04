# 26: word timing from Kokoro durations

Type: task

**What to build:** Map Kokoro duration frames through token spans to source text offsets.

**Blocked by:** 05 (OpenReader segmentation and duration-align approach), 20 (TTS block segmentation and cache key), 25 (English G2P seam)

**Status:** resolved

- [x] Every spoken word maps to a monotonic source offset range.
- [x] Fixture sentences with quotes, contractions, and punctuation are covered.
- [x] Timing gaps and overlaps are within a tested tolerance.
- [x] No forced-alignment dependency is used.

## Comments

Completed in `e96697d`.

`g2p::G2p` now exposes `tokenize()` and returns `g2p::Tokenized` with the Misaki token stream (`SpeechToken { text, whitespace, phonemes }`) beside the existing phoneme string. `EnglishG2p` keeps the frozen `tests/fixtures/g2p.json` output unchanged.

`timing::word_timings(text, tokens, durations)` maps Kokoro's per-input-token duration frames to `TimedWord` values:

- the leading pad frame count is counted before the first phoneme; the trailing pad stays after the last word;
- punctuation remains in the word text but is excluded from its timed span;
- words are grouped at token whitespace, so contractions and attached punctuation stay one source word;
- source ranges use the existing `reading::word_ranges` character offsets and an in-order LCS anchor alignment, spreading G2P expansions over the source words they replaced;
- wrong duration counts and negative durations return `TimingError` instead of panicking.

Tests cover the explicit frame arithmetic for `The cat sat on the mat.`, quoted speech with contractions and punctuation (`"I can't believe it," she said.`), repeated words, full source-word coverage, monotonic/no-overlap invariants with a 500 ms gap tolerance, and malformed durations. No Whisper or forced-alignment dependency was added.

Verification: `cargo test` (91 unit tests plus integration tests), `cargo clippy --all-targets -- -D warnings`, and `cargo build` are clean.
