# 48: EPUB block renderer

Type: task

**What to build:** Render EPUB content as document blocks without a web engine.

**Blocked by:** 07 (EPUB rendering approach), 18 (reading view and paragraph browse cursor), 47 (EPUB container, spine, and TOC parsing)

**Status:** claimed

- [ ] Headings, paragraphs, lists, emphasis, and code render.
- [ ] Images render as placeholders.
- [ ] Rendering is scrollable and works with the reading view.
- [ ] Fixture snapshots pin the block output.

## Comments

Implementation is in place. `epub_blocks` extracts headings, paragraphs, list
items with depth, quotes, preformatted code, image placeholders, rules, and
row-fallback table paragraphs. Inline runs carry bold, italic, code, and link
styles. A `<br>` keeps a visual newline but becomes a space in the spoken text.
The parser allows a DTD and treats an inline-only container as one paragraph.

`epub_reader::EpubReaderDocument` maps every speech block to a visual paragraph
and skips images and rules for speech. It owns chapter paragraph starts for
ticket 50. The `Document` seam now opens EPUB, and `ReaderApp` renders a
virtualized, styled EPUB view with scroll, browse cursor, word outline, zoom,
theme, paragraph/word highlights, and click-to-play.

`tests/fixtures/epub/rich.epub` covers a DTD, headings, all inline styles, a
hard break, nested lists, a quote, code, images with and without alt text,
table rows under `tbody`, and a rule. `tests/fixtures/epub/rich.snap` pins every
block, its chapter and paragraph mapping, and the flattened speech paragraphs.
`scripts/make-epub-fixtures.py` regenerates the fixture.

Automated gates pass: `cargo test`, `cargo clippy --all-targets -- -D warnings`,
`cargo build`, and `cargo build --release`.

Manual script: `.agents/docs/manual-epub-renderer.md`. It is waiting for the
user's GUI result before the status is resolved.

