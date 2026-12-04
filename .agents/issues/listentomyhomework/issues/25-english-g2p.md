# 25: English G2P seam

Type: task

**What to build:** Convert English text into phoneme tokens behind a language-extensible seam.

**Blocked by:** 24 (ONNX Runtime CPU synthesis smoke)

**Status:** ready-for-agent

- [ ] A G2P trait exists with an English implementation.
- [ ] Punctuation, quoted dialogue, and citations are handled by fixtures.
- [ ] Unknown words have a defined fallback.
- [ ] Phoneme output is stable for fixture sentences.
