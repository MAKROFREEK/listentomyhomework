# 49: EPUB read-aloud slice

Type: task

**What to build:** Speak EPUB paragraphs with highlights and seek.

**Blocked by:** 28 (playback paragraph and word highlights), 48 (EPUB block renderer)

**Status:** resolved

- [x] An EPUB opens and speaks from the active paragraph.
- [x] Paragraph and word highlights align to EPUB text.
- [x] Click-to-seek works in EPUB.
- [x] A manual script covers a multi-chapter fixture.

## Comments

Implementation is in place. The EPUB view already had word highlights,
click-to-play, and playback scheduling, but it never painted the playback
paragraph highlight; `paint_epub_block` now fills the spoken block's text
column with `paragraph_highlight()` before the word highlight.

Unit tests pin one aligned display block per speech paragraph, identical word
ranges for display and speech text, and a playback schedule that covers every
EPUB paragraph in the multi-chapter fixture. The manual script is
`.agents/docs/manual-epub-reader.md`; it is waiting for the user's run.

Follow-up from the user's crash report while pressing Space on that Markdown
file: synthesis of one long TTS block failed with `536 tokens exceeds the
510-row voice pack`. `KokoroSynthesizer` now splits an over-limit span at a
word boundary, synthesizes both halves, and stitches waveform plus timing with
the correct sample and source offsets. The real-model smoke now covers a long
block. The other known first-Play hazard remains: a debug build loads the model
synchronously and can lose the window; use a release build for playback checks.

Manual check passed on 2026-12-05 for `multi.epub` and `rich.epub`: cursor
start, paragraph and word highlights, chapter-boundary playback, click-to-seek,
`z` snap, and non-speech image/rule blocks all behaved as specified. Ticket
resolved in `48659ff`.
