# Manual: PDF verse detection

Ticket 43 detects verse so line breaks survive reading.

## Check the rules

```
cargo test --lib pdf_layout
cargo test --lib pdf_text
cargo test --lib tts
```

No PDFium library is needed; the tests build character boxes directly.

## Rules

- A line counts as short when it has at most 45 non-whitespace characters and
  is at most 55% of the page width.
- A stanza needs at least two short lines with left edges within one font size
  of each other.
- Two neighbouring stanzas must sit in the same column and be separated by a
  stanza gap of at least 1.5 font sizes. A single run of short lines without a
  stanza gap is not verse, so wrapped prose with a short last line stays
  prose.
- `PdfParagraph.verse` records the result. `pdf_text::normalize` joins verse
  lines with `\n` instead of a space and skips de-hyphenation, so each source
  line survives.
- Verse paragraphs never stitch across a page break.
- `tts::segment` treats every newline as a hard TTS block boundary. Prose
  paragraphs contain no newlines, so their blocks still merge sentences up to
  the 450-character cap.
- The newline rule is part of `tts::SEGMENTATION_VERSION`; it is now 3 after the G2P fallback bump.
