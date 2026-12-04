# Manual: PDF skip blocks

Ticket 42 removes non-prose blocks before paragraph reconstruction.

## Check the rules

```
cargo test --lib pdf_skip
```

Expected: 8 passing tests. No PDFium library is needed; the tests build
character boxes directly.

## Rules

- Repeated headers and footers are lines in the top or bottom 12% of a page
  whose digit-normalised text appears on at least half the pages (minimum two).
  Page-number shapes such as `12`, `Page 12`, `12 of 30`, `- iv -`, and `p. 7`
  are skipped in the same margin zones even without repetition.
- A line whose font is at most 85% of the document body font is treated as a
  label and skipped. A line at most 90% of body in the bottom 35% of a page is
  treated as a footnote and skipped. Superscript characters inside a line are
  removed before the page is filtered.
- Table rows are lines that share a baseline: three or more short fragments on
  a page, or two or more short fragments in the same column. Lines with two or
  more internal gaps above `1.8 * font` are also treated as table rows.
- Lines with a median glyph rotation above 15 degrees are skipped.
- Lines at 2.5 times the body font or larger are treated as watermark-sized and
  skipped. Large text (1.5 times body or larger) repeated on at least half the
  pages is also skipped.
- The document body font is the font size carrying the most non-whitespace
  characters; ties choose the larger size.
- The result stays parallel to the page list, so `pdf_text::document` can still
  report page indices and stitch across page breaks.
