# 51: drag selection and copy across formats

Type: task

**What to build:** Select text by dragging and copy it in every supported format.

**Blocked by:** 08 (PDF drag selection and copy), 44 (PDF read-aloud slice), 49 (EPUB read-aloud slice)

**Status:** claimed

- [x] Drag selection works in TXT, Markdown, EPUB, and PDF.
- [x] `Ctrl+C` copies the selected text exactly.
- [x] Selection does not change playback.
- [x] `Esc` clears the selection.
- [x] PDF selection maps through character boxes.

## Comments

Implementation is in place. `selection::TextSelection` stores character-offset
anchors over paragraphs, `Ctrl+C` copies the normalized range joined with blank
lines, and `Esc` clears the selection without touching playback. TXT/EPUB drag
uses the laid-out galley cursor position; PDF drag maps page coordinates through
`PdfReaderDocument::char_at` to the exact source character box. The manual
script is `.agents/docs/manual-selection-copy.md`; it is waiting for the user's
run. Implementation commit: `5ccdb53`.
