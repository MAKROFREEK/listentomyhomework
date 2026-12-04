# 43: PDF verse and poetry detection

Type: task

**What to build:** Detect verse and preserve its line structure during reading.

**Blocked by:** 39 (geometric reconstruction and column order)

**Status:** resolved

- [x] Short lines with a consistent left margin and stanza gaps are detected as verse.
- [x] Line breaks are preserved and read line by line.
- [x] Prose with occasional short lines does not regress to verse.

## Comments

Completed in `1bbc586`.

`pdf_layout::paragraphs_from` now marks `PdfParagraph.verse` when two
neighbouring stanzas have short left-aligned lines and a stanza gap. A short
line is at most 45 non-whitespace characters and at most 55% of the page width.
A stanza needs at least two lines whose left edges stay within one font size.
The stanza gap is at least 1.5 font sizes, while paragraph reconstruction
already splits at 1.9. Requiring both a stanza shape and a gap keeps wrapped
prose with a short last line out of verse.

`pdf_text::normalize` joins verse lines with `\n` instead of a space and skips
de-hyphenation. `pdf_text::document` never stitches a verse paragraph across a
page break. `tts::segment` treats each newline as a hard TTS block boundary, so
every verse line is synthesized and read separately; prose has no newlines and
still packs sentences up to the 450-character cap. `SEGMENTATION_VERSION` is now
2 and the cache-key golden digest was updated.

Tests cover two- and three-line stanzas, a two-line stanza pair, inconsistent
left margins, prose with a short last line, existing prose fixtures, verse
speech text, page-break isolation, per-line TTS blocks, and block sources across
newlines. `cargo test` (172 library tests), `cargo clippy --all-targets -- -D
warnings`, and `cargo build` are clean. See
`.agents/docs/manual-pdf-verse.md`.

A single stanza with no gap is intentionally not detected; the heuristic needs
the stanza gap the desires document specifies. Revisit only with a real
single-stanza fixture.
