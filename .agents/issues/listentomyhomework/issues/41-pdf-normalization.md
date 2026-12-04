# 41: PDF text normalization

Type: task

**What to build:** Normalise extracted PDF text for faithful speech.

**Blocked by:** 39 (geometric reconstruction and column order)

**Status:** resolved

- [x] Ligatures expand and smart quotes and dashes normalise.
- [x] Line-end hyphenation is removed and wrapped lines are joined.
- [x] Paragraphs stitch across page breaks when a sentence continues.
- [x] Unreadable text layers report a typed error instead of mojibake narration.

## Comments

Completed in `bd91c2c`.

`pdf_text::document` reconstructs paragraphs with `pdf_layout`, rebuilds each
paragraph's speech text from its retained lines, skips pages with no text, and
merges a continuation into the previous page's last paragraph. Stitching
happens only for the first paragraph of a page, when the previous paragraph
does not end in `.`, `!`, `?`, or `…`, and when the font sizes match within
15%. The merged paragraph keeps every source line so verse and highlight
mapping can still use them.

`pdf_text::normalize` expands `ﬀ ﬁ ﬂ ﬃ ﬄ ﬅ ﬆ`, maps curly quotes and primes to
ASCII quotes, maps en/em dashes and minus signs to `-`, and drops soft
hyphens. Wrapped lines join with one space. A line ending in an attached word
hyphen joins without a space; the hyphen is removed when the next word starts
lowercase and kept for compounds such as `Anglo-` + `Saxon`.

`pdf_text::is_unreadable` rejects a page with at least 8 damaged characters and
a 20% damaged share, or 2 common mojibake markers and a 10% share. Damaged
characters are replacement characters, private-use characters, and
non-whitespace control characters. A page with text but no mapped characters
is unreadable; an empty page is not. `document` returns
`PdfTextError::UnreadableTextLayer { page_index }` for the first bad page.

`cargo test` (155 tests), `cargo clippy --all-targets -- -D warnings`, and
`cargo build` are clean. See `.agents/docs/manual-pdf-text.md`.

Open question for ticket 44: stitched paragraphs keep per-page bounds but the
current `PdfLine` has no page index. The reader slice must associate merged
lines with their source pages when it builds highlights and click targets.
