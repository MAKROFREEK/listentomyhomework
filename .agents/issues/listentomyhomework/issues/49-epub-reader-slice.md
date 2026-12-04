# 49: EPUB read-aloud slice

Type: task

**What to build:** Speak EPUB paragraphs with highlights and seek.

**Blocked by:** 28 (playback paragraph and word highlights), 48 (EPUB block renderer)

**Status:** claimed

- [ ] An EPUB opens and speaks from the active paragraph.
- [ ] Paragraph and word highlights align to EPUB text.
- [ ] Click-to-seek works in EPUB.
- [ ] A manual script covers a multi-chapter fixture.

## Comments

Implementation is in place. The EPUB view already had word highlights,
click-to-play, and playback scheduling, but it never painted the playback
paragraph highlight; `paint_epub_block` now fills the spoken block's text
column with `paragraph_highlight()` before the word highlight.

Unit tests pin one aligned display block per speech paragraph, identical word
ranges for display and speech text, and a playback schedule that covers every
EPUB paragraph in the multi-chapter fixture. The manual script is
`.agents/docs/manual-epub-reader.md`; it is waiting for the user's run.
