# 07: EPUB rendering approach

Type: prototype

**What to build:** Decide between a custom HTML/CSS subset and a simplified block renderer for EPUB in egui.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] A throwaway spike renders representative EPUB content with the block approach.
- [x] Known limitations of each approach are listed.
- [x] The chosen approach and its risks are recorded under `## Answer` in this ticket.

## Answer

Use a **simplified semantic block renderer**. Parse each spine chapter's XHTML
into a small block model, ignore publisher CSS in v1, and render the blocks
directly with egui.

Block model for ticket 48:

- Headings `h1`–`h6` with level-derived font sizes.
- Paragraphs with inline runs carrying bold, italic, code, and link styles.
- Ordered and unordered list items with depth; nested lists recurse.
- Blockquotes and preformatted code blocks.
- Images as placeholders showing alt text and source.
- Tables as a documented fallback (one paragraph per row) until a real table
  renderer is requested.

Flatten the same blocks into visual paragraphs for the existing `Document`
seam: headings, paragraphs, list items, quotes, and code are speech units;
image placeholders and rules are not. This keeps rendering and TTS source text
aligned without a second extraction pass.

### Why not a custom HTML/CSS subset

A custom CSS engine needs a parser, cascade, inheritance, box model, inline and
block formatting, floats, tables, columns, font fallback, and layout caching.
egui has no DOM or HTML engine, so that work is entirely ours. It would take
months and still be wrong on many publisher stylesheets, while making text
selection, highlighting, and TTS source mapping harder. The spec already says
no web engine.

### Known limitations of the block renderer

- Publisher CSS is ignored: margins, colours, drop caps, floats, positioned
  art, multicolumn layouts, and most typography collapse to our defaults.
- Tables render as row paragraphs in the spike; a table renderer is separate
  work and is not required by ticket 48.
- egui's bundled fonts have no bold face. Strong text can use a stronger text
  colour or a bundled bold font later; the spike uses the colour.
- `sup`, `sub`, ruby, small caps, MathML, and inline SVG need explicit rules.
- Images are placeholders only; no image decoding or figure layout.
- XHTML must be well-formed XML. DTDs must be allowed explicitly; files with
  undefined HTML entities or malformed markup need a tolerant parser fallback
  before release.
- Reading order is document order inside a chapter plus spine order. Complex
  CSS ordering and script-generated content are out of scope.

### Why the block approach wins

The ticket 48 contract is headings, paragraphs, lists, emphasis, code, image
placeholders, and a scrollable reading view. A semantic block model delivers
that with testable conversion rules and a clean TTS mapping. CSS fidelity can
be added later as optional hints (font size, weight, alignment) without
replacing the block model.

## Comments

Prototype captured on branch `prototype/07-epub-block-renderer` in `6b855c6`.
The throwaway example is `examples/epub_block_spike.rs`.

Automated evidence:

```text
cargo run --example epub_block_spike -- --sample --dump
cargo run --example epub_block_spike -- tests/fixtures/epub/multi.epub --dump
cargo run --example epub_block_spike -- /home/jonesjc/Downloads/openreader/tests/files/sample.epub --dump
```

The rich sample produced headings, nested ordered/unordered lists, emphasis
runs, a hard line break, a blockquote, a code block, an image placeholder, and
table-row fallbacks. The real *Wizard of Oz* sample parsed into 1,196 speech
paragraphs across its spine chapters. The GUI path compiles; the headless dump
was the automated check. The example is not merged to `master`.

Implementation notes for ticket 48:

- Parse with `roxmltree::ParsingOptions { allow_dtd: true, .. }` or use a
  tolerant HTML parser; real EPUBs commonly carry a DOCTYPE.
- A block container whose children are all inline/text is one paragraph. Do not
  emit one paragraph per text node.
- Table rows may be nested under `tbody`; walk descendants or unwrap table
  sections.
- Keep raw archive hrefs on image blocks for a future placeholder caption.
