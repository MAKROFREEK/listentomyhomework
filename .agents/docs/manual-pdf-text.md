# Manual: PDF text normalization

Ticket 41 turns reconstructed PDF paragraphs into speech text.

## Check the rules

```
cargo test --lib pdf_text
```

Expected: 13 passing tests. No PDFium library is needed; the tests build
character boxes directly and run the same geometry and normalization code.

## Rules

- Ligatures expand (`ﬁ` to `fi`, `ﬄ` to `ffl`), curly quotes become ASCII
  quotes, and en/em dashes and minus signs become `-`.
- `pdf_skip::document` removes repeated headers, footers, page numbers,
  footnote blocks, superscript references, table rows, figure labels, rotated
  text, and watermark-sized text before paragraphs are built. See
  `.agents/docs/manual-pdf-skip.md`.
- Wrapped lines join with a space. A line ending in a word hyphen joins the
  next line without a space; the hyphen is removed when the next line starts
  lowercase. A genuine compound such as `Anglo-` + `Saxon` keeps its hyphen.
- A paragraph rebuilds its text from `PdfParagraph.lines`; the lines and
  character boxes stay intact for verse and highlight mapping. A verse
  paragraph keeps its line breaks (`\n`) and skips de-hyphenation; see
  `.agents/docs/manual-pdf-verse.md`.
- The last paragraph of a page and the first paragraph of the next page merge
  when the previous paragraph does not end in `.`, `!`, `?`, or `…` and both
  use the same font size. The merged paragraph keeps every source line.
- Pages with no extractable text are skipped; the scanned-page state owns
  them.
- A page whose text is at least 20% damaged (replacement characters, private-use
  characters, non-whitespace control characters) and has at least 8 damaged
  characters returns `PdfTextError::UnreadableTextLayer { page_index }`.
  Common mojibake sequences also mark a page unreadable. Empty and ordinary
  pages do not.
