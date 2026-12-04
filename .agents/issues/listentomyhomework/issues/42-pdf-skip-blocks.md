# 42: skip headers, footers, footnotes, and figures

Type: task

**What to build:** Drop non-prose blocks from PDF narration by default.

**Blocked by:** 39 (geometric reconstruction and column order)

**Status:** resolved

- [x] Repeated headers, footers, and page numbers are skipped.
- [x] Footnote blocks and superscript references are skipped.
- [x] Table cell text, figure labels, and axis labels are skipped.
- [x] Rotated text and watermark-sized text are skipped.

## Comments

Completed in `248321e`.

`pdf_skip::document` filters lines before paragraph reconstruction and returns
one line list per input page, so `pdf_text::document` keeps page indices for
errors and page-break stitching. `pdf_layout::paragraphs_from` lets the skip
pass feed filtered lines into the existing paragraph rules.

Detection rules:

- Margin zones are the top and bottom 12% of the page. Repeated margin text is
  matched after digits become `#` and must appear on at least half the pages
  (minimum two). Page-number shapes such as `12`, `Page 12`, `12 of 30`,
  `- iv -`, and `p. 7` are skipped in the margin even on a single page.
- The document body font is the font size carrying the most non-whitespace
  characters. Lines at 85% of body or less are labels; lines at 90% or less in
  the bottom 35% are footnotes. Superscript characters are removed inside a
  line when they are at most 85% of the line font and raised by 12%.
- Table rows are three or more short fragments on one baseline, two or more
  short fragments in one column and baseline, or a line with two internal gaps
  above `1.8 * font`. This skips table cell text and figure/axis labels that
  use the small-label rule.
- `PdfChar.rotation_degrees` now carries PDFium's glyph angle. Lines whose
  median rotation exceeds 15 degrees are skipped.
- Lines at 2.5 times body font or larger are treated as watermark-sized.
  Large text at 1.5 times body or larger repeated on at least half the pages is
  also skipped.

Tests cover repeated headers and footers, a non-repeated page number,
footnotes and superscripts, table rows and a figure label, rotated and
watermark text, a two-column page on a shared baseline, page-number patterns,
and digit-normalised repeat keys. `cargo test` (163 tests),
`cargo clippy --all-targets -- -D warnings`, and `cargo build` are clean. See
`.agents/docs/manual-pdf-skip.md`.

The rules are heuristic. Small body text below 85% of the dominant font can be
dropped, and wide justified gaps can look like table cells. Revisit with real
fixtures before loosening or tightening the thresholds.
