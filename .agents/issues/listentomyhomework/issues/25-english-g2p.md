# 25: English G2P seam

Type: task

**What to build:** Convert English text into phoneme tokens behind a language-extensible seam.

**Blocked by:** 24 (ONNX Runtime CPU synthesis smoke)

**Status:** resolved

- [x] A G2P trait exists with an English implementation.
- [x] Punctuation, quoted dialogue, and citations are handled by fixtures.
- [x] Unknown words have a defined fallback.
- [x] Phoneme output is stable for fixture sentences.

## Comments

Completed in `a448edc`.

`g2p::G2p` exposes `phonemes()` and a default `tokens()` that maps the phoneme string through the checked-in Kokoro vocabulary. `g2p::EnglishG2p` wraps `misaki-rs` 0.11.0 with espeak disabled; see ticket 02 for the licensing decision.

Behaviour covered by fixtures in `tests/fixtures/g2p.json`:

- prose with contraction and punctuation;
- quoted dialogue with curly quotes;
- parenthetical citations kept, square-bracket citations such as `[1]` dropped;
- em dash and ellipsis passed through as Kokoro punctuation tokens;
- numbers, times, currency, and percentages normalized by Misaki;
- out-of-vocabulary words spelled by letter name, e.g. `qzxwv` to `kju zi ɛks dʌbəlju vi`.

`tests/fixtures/kokoro_vocab.json` is the upstream Kokoro vocabulary; a unit test asserts every embedded id matches it. Characters outside the vocabulary are filtered before token ids reach the model.

Verification: `cargo test` (84 unit tests plus three G2P integration tests), `cargo clippy --all-targets -- -D warnings`, and `cargo build` are clean. No ONNX, model asset, or espeak-ng system dependency is needed.
