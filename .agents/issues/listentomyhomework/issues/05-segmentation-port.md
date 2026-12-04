# 05: OpenReader segmentation and duration-align approach

Type: research

**What to build:** Map the OpenReader paragraph-reading behaviour that v1 ports, including sentence splitting, quoted dialogue merge, citation and bracket skipping, pause rules, and the duration-to-word alignment method.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] The rules to port and the rules to drop are listed.
- [x] The duration-to-word alignment approach is described.
- [x] A fixture list for segmentation and timing tests is proposed.
- [x] The result is recorded under `## Answer` in this ticket.

## Answer

Primary source: OpenReader checkout at commit `6f5310ce2df25216b9fec9fb5d3211088956e13f` (2026-12-02), read from `/home/jonesjc/Downloads/openreader`. The relevant files are `packages/tts/src/audio-text.ts`, `packages/tts/src/language.ts`, `packages/tts/src/nlp.ts`, `packages/tts/src/segment-plan.ts`, `packages/tts/src/speech-text.ts`, `packages/compute-worker/src/inference/kokoro/engine.ts`, `packages/compute-worker/src/inference/kokoro/misaki/g2p.ts`, `packages/compute-worker/src/jobs/playback/segment-generation.ts`, and the matching tests under `tests/unit/` and `packages/compute-worker/tests/unit/`.

### Unit model

Keep the local model: a **visual paragraph** is the navigation and highlight unit; a **TTS block** is built only inside one visual paragraph. Do not port OpenReader's cross-page/cross-source merging. OpenReader combines source units into a canonical plan and can emit one segment that spans a PDF page or EPUB boundary (`spansSourceBoundary` in `segment-plan.ts`). That exists to solve its page/viewport model; our `Document` seam already supplies ordered visual paragraphs.

### Rules to port

#### 1. Text normalization before speech

Port these from `audio-text.ts` into a speech-text step before G2P:

- Rewrite a bare or explicit URL to a spoken phrase: `- (link to <domain>) -`. The path/query is not spoken.
- Join line-break hyphenation: `exam- ple` becomes `example`. The pattern is `([\p{L}\p{N}\p{M}]+)-\s+([\p{L}\p{N}\p{M}]+)`.
- Strip decorative, non-spoken glyphs: `*∗•◦‣⁃∙▪▫■□●○◆◇★☆▶▸►▹➤➢❖`. Do not strip U+00B7 middle dot; it is a letter in Catalan.
- Collapse every run of whitespace to one space and trim.
- Repair a PDF extraction artifact where a sentence boundary lost its space: insert one space after `. ! ?` when a lowercase letter or digit precedes it and an uppercase letter follows. Do not split decimals such as `3.14`. OpenReader applies this only to the PDF/flow splitter; EPUB does not because it needs exact DOM matches. Our PDF extraction should normally fix this earlier (tickets 41/44), but keeping the guard in the flow splitter is cheap and safe.
- Do not duplicate document-level normalization here. Ligature expansion, quote/dash normalization, de-hyphenation across lines, and mojibake rejection belong to the `Document` extraction layer (tickets 38-46).

#### 2. Sentence splitting

Port the sentence behavior from `language.ts` and `nlp.ts`:

- Split with UAX #29 sentence boundaries. OpenReader uses `Intl.Segmenter` with `{ granularity: 'sentence' }`; the Rust equivalent is `unicode-segmentation`'s `split_sentence_bounds`, already present transitively through `egui`/`misaki-rs`.
- Trim every sentence and discard empty ones.
- Fallback when the locale segmenter fails: split after `. ! ? 。 ！ ？ ؟ ।` followed by optional whitespace.
- Treat double newlines as paragraph boundaries in a raw flow. Our `Document` usually removes this need, but keep the behavior for TXT/PDF text that still arrives as a multi-paragraph block.
- Treat a single newline as a normal space in prose. Do **not** port OpenReader's `splitTextToTtsBlocksEPUB` rule that every single newline is a block boundary; that exists for exact DOM matching. The one exception is **verse**: when `Document` marks preserved line breaks, a line break is a block boundary and must survive reading.

#### 3. Quoted dialogue merge

Port `mergeQuotedDialogue` from `nlp.ts` unchanged in behavior:

- Count double quotes (`"`, `“`, `”`) and non-apostrophe single quotes (`'`, `‘`, `’`).
- A single quote is an apostrophe only when both neighbours are letters, numbers, or combining marks. So `don't`, `Richard’s`, and `WizardLM’s` do not toggle quote state.
- If a sentence starts outside a quote and has an odd quote count, start buffering it. Continue buffering later sentences until all opened quotes close; then emit the merged item.
- If a sentence starts inside a quote, keep appending until the open quote closes.
- Flush any unclosed buffer at the end. Never drop text because a quote is malformed.
- This merge runs before block packing so a multi-sentence quotation stays together and is not split across TTS blocks.

#### 4. Block packing and oversized-sentence splitting

Port the `splitTextToTtsBlocks` policy from `nlp.ts`:

- Block separator is one space for English; no separator for CJK when that lands.
- Pack whole sentences into the current block while the result stays at or below 450 characters. A visual paragraph may therefore produce one or more TTS blocks.
- For a sentence over 450 characters, `splitOversizedText` chooses a cut in this order:
  1. Backward from 450 to the last hard break `. ! ? 。 ！ ？ ؟ ।` that is followed by end-of-text, whitespace, or an uppercase letter. Include trailing closers `" ' ” ’ ) ] } 」 』 】`. Ignore a dot between two digits so `3.14` is not split.
  2. Forward from 450 up to 900 for the same hard break. This deliberately lets a block exceed 450 to finish a sentence, up to 900.
  3. Backward from 450 for a soft break `; : ； ：`, with the same after-boundary rule.
  4. Forward from 450 up to 900 for a soft break.
  5. The last space at or before 450.
  6. A hard cut at 450 for an unbroken token.
- Trim every block, reject empty blocks, and never emit a newline or double space.
- This differs from the current `tts::segment` implementation, which caps strictly at 450 and prefers clause punctuation/whitespace. Adopting the OpenReader overflow-to-punctuation rule changes block boundaries and requires a `SEGMENTATION_VERSION` bump.

#### 5. Citation and bracket skipping

Port the filter algorithm from `speech-text.ts`; do not keep the current broad square-bracket strip in `g2p.rs` as the final behavior.

- Scan the text once with a stack for `[` and `(` only. `]` and `)` close the matching opener; an unmatched opener is kept, an unmatched closer is ignored, and a mismatched close clears the stack so malformed text cannot suppress a later paragraph.
- **Citations** (`citations: true`) omit:
  - a balanced square-bracket group whose content is only numbers/ranges, e.g. `[1]`, `[1, 3–5]`, `[12-14]`;
  - a balanced group whose content is an author-year citation, e.g. `(Smith, 2024)`, `(Smith et al., 2024; García, 2022)`, `(Smith, 2024, pp. 4–6)`.
  - Bare numbers and bare years stay spoken.
- **Bracketed text** (`brackets`) omits every balanced group of the selected kind: `square`, `parentheses`, or `both`.
- Merge overlapping omitted ranges; map the surviving spoken characters to their original source offsets. When an omission joins two alphanumeric characters, insert one separating space in the spoken text and attach it to the preceding source character. Preserve punctuation and trim doubled spaces.
- If filtering leaves a block empty, skip synthesis for it; do not ask the model to speak silence. A paragraph that is entirely filtered still advances the playback position with no audio.
- Apply the filter to the visual paragraph before splitting it into TTS blocks, then split the spoken paragraph. This keeps a bracket from spanning two blocks, keeps each `Block`'s text equal to the audio it produces, and lets the cache key hash the actual spoken text. OpenReader instead filters the whole ordered plan and resets bracket context per section; our visual paragraph is the section.
- **v1 default recommendation:** `citations: true`, `brackets: square`. This satisfies the desires document's citation and bracket skipping while keeping ordinary parenthetical prose. OpenReader itself defaults both off; this is a deliberate product divergence. If the change should wait, document the divergence in the implementation ticket rather than silently speaking citations.

The filter must be part of the segmentation version. Changing filter rules or defaults must bump `tts::SEGMENTATION_VERSION`; otherwise cached audio can be reused for different spoken text. If the filter ever becomes user-configurable, add the filter version/options to the cache identity instead of relying on a global bump.

#### 6. Pause rules

Port the natural-pause behavior; do not add fixed silence in v1.

- Pauses come from punctuation phonemes that G2P keeps as tokens: `; : , . ! ? — …` plus quotes `" “ ”` and parentheses `( )`. The model's own duration output gives each punctuation token frames, so the pause is part of the audio and the timing math.
- G2P normalizes quotes to curly quotes and turns a standalone dash or a numeric range into `—`. A hyphen inside a compound (`well-known`) has no pause.
- OpenReader's default `piecePauseMilliseconds` and `blockPauseMilliseconds` are null and add no PCM silence. Keep that default. Added piece/block pauses are a later setting; if added, their samples must be included in word timings exactly as `engine.ts` does.
- Do not insert silence between TTS blocks merely because they are separate blocks. The sentence-ending punctuation supplies the pause. If a cut had to fall at whitespace with no punctuation, accept the model's chunk prosody; adding silence there is not a v1 requirement.

### Rules to drop

- Provider-specific TTS adapters, instructions, cloned voices, OpenRouter/Fish/Google request shaping, and external-provider scheduling.
- The Whisper alignment lane and `mapWordsToSentenceOffsets`' Whisper purpose. Local Kokoro already returns durations; no forced-alignment dependency is allowed.
- PDF page/source locators, page-turn estimates, `spansSourceBoundary`, canonical source keys, and cross-page/cross-chapter segment merging.
- The EPUB-specific `splitTextToTtsBlocksEPUB` single-newline rule; keep only the verse exception.
- OpenReader segment keys (`buildSegmentKey`, FNV stable hash), plan version `tts-segment-plan-v2`, settings hashes, S3 object keys, CBR-MP3 streaming layout, and per-book overrides.
- PDF layout/extraction normalization (rotated-text rejection, header/footer/footnote/table skipping, reading order). Those belong to the PDF tickets, not the TTS block splitter.
- Multi-language G2P tables and CJK sentence separators beyond keeping the seam language-aware. English is the v1 speech target.

### Duration-to-word alignment approach

The local Kokoro graph already returns the two tensors this needs: `waveform` and per-input-token `duration` frames. `src/kokoro.rs` already exposes both in `Synthesis`. Port the timing method from `packages/compute-worker/src/inference/kokoro/engine.ts`:

1. **Frame unit and pads.** One duration frame is 600 samples at 24 kHz, i.e. 25 ms. The model input adds one leading and one trailing pad token. `durations[0]` is the leading pad and must be accumulated before the first phoneme; dropping it makes every word early. The trailing pad is after the last word and is only part of the audio duration.
2. **Keep token structure, not just ids.** Misaki's `MToken` has `text`, `whitespace`, and `phonemes`. Extend the `G2p` seam to expose the token stream (or a timing view of it); the current `G2p::tokens()` returning only `Vec<i64>` throws away exactly the information needed. Do not re-tokenize the text a second way.
3. **Encode with offsets.** Build the phoneme string per token exactly as OpenReader's `tokensToPhonemes` does (token phonemes plus a space when `token.whitespace` is set, then trim). Map each character to a Kokoro id and remember the phoneme-character offset for every accepted id. Characters outside the vocabulary are dropped and have no duration.
4. **Locate each token's phonemes.** Rebuild the joined phoneme string while remembering each token's `[from, to)` character range. Account for the leading whitespace trim once; subtract that from every range. For each speakable token (`[\p{L}\p{N}]`), take the first and last phoneme that has a frame entry: start sample is `base + first_frame * 600`, end sample is `base + (last_frame_start + last_frame_count) * 600`. A token with no phoneme in the vocabulary gets no timing.
5. **Group tokens into words.** Walk the token stream accumulating `text`. A word ends at a token followed by whitespace, or at the end of the chunk. Its span runs from its first speakable phoneme to its last. Punctuation is included in the word's text (so `mat.` and `Hello,` stay intact) but its frame is not part of the word's start/end; the model's punctuation pause is a gap after the word. A word with no speakable phoneme has no timing.
6. **Chunk long phoneme strings.** Respect Kokoro's 510-phoneme context. Split at the latest sentence-ish break that fits, in the order `!.?…`, then `:;`, then `,—`; include a following `)` or `”`. Each chunk is one ONNX run. Accumulate `baseSample` across chunks and add optional piece silence before the next chunk's word spans. A block can therefore contain several model runs and still produce one monotonic word list.
7. **Speed.** Pass speed to the model and use the returned frames unchanged. The model's duration output already reflects the speed tensor; do not separately divide timings by speed.
8. **Source offsets.** Kokoro word text comes from the same normalized text that was synthesized, so a direct monotonic mapping is usually enough. Use OpenReader's LCS/anchor method from `whisper/timestamps.ts` as the fallback for the cases where text and spoken words diverge (numbers, units, symbols, acronyms, filtering):
   - Normalize a word key with NFKC, lowercase, and removal of everything except letters, numbers, and combining marks.
   - Tokenize the source by whitespace (same tokenization as `reading::word_ranges`) and find a longest-common-subsequence anchor alignment between spoken words and source words.
   - Matched anchors map to their exact source word range. Unmatched runs between anchors distribute the intervening source words proportionally, one monotonic range per spoken word. If no source word remains, give the word an empty range at the next source position rather than moving backwards.
   - Map through the speech-text filter first (spoken offset → filtered source offset → original visual-paragraph offset), or compose the maps once. Drop words that fall entirely inside an omitted citation/bracket; keep the remaining ranges monotonic.
   - Use character offsets, not bytes. `reading::word_ranges` and Kokoro's token phoneme offsets are both character-indexed.
9. **Storage.** The word list is part of the block's cached result, not something recomputed from FLAC later. Store it in a sidecar next to the `.flac` entry (or an equivalent metadata file) keyed by the same cache key, and invalidate it with the segmentation version. A missing sidecar is a cache miss for timing at minimum; do not fabricate timings.

Result invariants for ticket 26:

- Every timed word has `start >= 0`, `end > start`, and `end <= audio_seconds`.
- Word starts and ends are monotonic; no word overlaps the previous word. Gaps are allowed and represent spaces/punctuation/silence.
- Every spoken word's source range is monotonically non-decreasing; a matched word has `start < end`, and punctuation-only words have no timing.
- No Whisper, no forced alignment, no second model.

### Fixture list

Use the existing golden style under `tests/fixtures/tts/` plus pure unit fixtures. Keep default tests offline and model-free.

Segmentation golden files (`<name>.txt` plus `<name>.expected`, one block per line):

- `segments/normalization.txt` — URL with path, `hyp- henated` line break, `*bold*`, `∗`, bullet/arrow glyphs, middle dot `Col·legi`, multiple spaces, CRLF.
- `segments/sentences.txt` — `Dr. Smith`, `U.S.A.`, `3.14`, `end.Next` without whitespace, ellipsis, `!`/`?`, closing quote after terminal.
- `segments/dialogue.txt` — straight and curly double quotes across sentences, single-quoted speech, `don't`, `Richard's`, `James's`, `boys'`, nested/unclosed quote, quote merge followed by block packing.
- `segments/citations.txt` — `[1]`, `[1, 3–5]`, `[12-14]`, `(Smith, 2024)`, `(Smith et al., 2024; García, 2022)`, `(Smith, 2024, pp. 4–6)`, ordinary `[ordinary prose]`, `(aside)`, nested `[the (the)]`, unmatched `[note`, fully filtered paragraph, citation spanning two candidate blocks.
- `segments/long-sentence.txt` — a sentence over 450 that ends at punctuation inside the forward window; a 1200-character unbroken token; punctuation-free words; a long PDF-like run with no whitespace after periods; verify blocks end at punctuation when available and never exceed 900.
- `segments/verse.txt` — preserved line breaks and stanza gaps; single newlines stay boundaries only when verse is marked.
- `segments/empty.txt` — empty, spaces, newlines, and text that becomes empty after filtering.

Timing fixtures (`tests/fixtures/tts/timing.json`):

- Synthetic `tokens` with `text`, `whitespace`, and `phonemes`, plus an explicit `durations` array. This exercises the pure timing function without ONNX or a model download.
- `The cat sat on the mat.` — leading pad included, first word starts at two frames, last word ends before its full stop, spaces are gaps.
- `"I can't believe it," she said.` — quote marks do not create words, contraction is one word, comma is excluded from timing.
- `He paused—then continued… slowly.` — em dash and ellipsis produce punctuation gaps; no words overlap.
- `It's 3:15 already.` and `1,234 dollars and 5% of $20` — G2P expansions; one source word may map to a larger spoken phrase or several timing tokens.
- A text longer than 510 phonemes — multiple model chunks, monotonic accumulated timings, `waterfallLast` break at sentence punctuation.
- A single word with an out-of-vocabulary phoneme — that phoneme is dropped and the word still times from its remaining phonemes.
- An all-punctuation string — no words, valid short clip.

Source-map fixtures (`tests/fixtures/tts/source-map.json`):

- `source`, `spoken`, and expected `[start, end)` character ranges for every spoken word.
- Repeated words (`the cat and the dog`), multiple spaces, leading/trailing whitespace, contractions, curly apostrophes, quoted speech, punctuation attached to words.
- A filtered citation: spoken text omits `[1]` / `(Smith, 2024)` but the source ranges point at the original positions.
- A filtered block that becomes empty: no words, no source range regression.
- A synthetic mismatch where G2P expands a token, so the LCS anchor path is exercised rather than a direct index.

Invariant tests (no fixture text needed):

- `start >= previous.end`, `end > start`, `end <= audio_seconds` for every word.
- Source ranges are monotonically non-decreasing.
- For fixed synthetic durations, timings equal the frame arithmetic exactly; no floating-point tolerance is needed beyond the frame boundary.
- A real-model smoke test, ignored by default and run only with `LISTENTOMYHOMEWORK_DATA_DIR`, checks one sentence: monotonic word timings, final end <= `Synthesis::seconds()`, and non-empty audio. Keep it out of `cargo test`.

### Consequences for the next tickets

- Ticket 26 can implement the timing math and source mapping without changing block text. If the segmentation rules above are adopted, make that a separate change that bumps `SEGMENTATION_VERSION` and updates the ticket 20 golden fixture; do not hide a block-boundary change inside the timing ticket.
- Ticket 25's current `strip_bracketed_citations` removes every square-bracket group after block hashing. Replace it with the paragraph-level speech-text filter above when citations/brackets are wired; otherwise timing will map words to text the model never saw.
- `G2p::tokens()` must gain a token-stream sibling before ticket 26. `SynthesisRequest` currently takes ids only; the timing path needs the per-token phoneme spans. Keep both changes out of the ONNX unit tests.

## Comments

Resolved in `b2b960b`.
