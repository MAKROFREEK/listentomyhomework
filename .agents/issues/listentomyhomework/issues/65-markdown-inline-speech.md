# 65: Markdown inline rendering and speech text

Type: task

**What to build:** Parse Markdown inline markup for display and speech, so TTS
does not read or spell the syntax.

**Blocked by:** 16 (Document seam with TXT and Markdown loading)

**Status:** claimed

- [x] Bold, italic, inline code, links, and headings render without their
  Markdown delimiters.
- [x] TTS blocks never contain `**`, `*`, `` ` ``, `#`, link targets, or image
  syntax.
- [x] Word ranges and highlights stay aligned between display text and speech
  text.
- [x] Chapter detection uses the parsed heading text and still targets the right
  paragraph.

## Problem

TXT/Markdown loading keeps source lines as visual paragraphs. That means
Markdown syntax reaches both the reading view and TTS.

Observed with `.agents/docs/manual-epub-reader.md`:

```markdown
**Paragraph highlight:** a light blue paragraph highlight covers the spoken
paragraph's text column.
```

The reader paints `**Paragraph highlight:**`, the word highlight covers
`highlight:**`, and TTS spells or mispronounces the word because the trailing
asterisks are attached to it.

This is not an EPUB issue. EPUB blocks already split inline style into
`InlineSpan` runs and keep the spoken text free of markup.

## Possible solutions

### 1. Use a CommonMark parser and map events to blocks/spans

Use `pulldown-cmark` (or `comrak`) at load time. Map events to a shared block
model:

- `Event::Start(Tag::Strong)` -> bold span style
- `Event::Start(Tag::Emphasis)` -> italic span style
- `Event::Code` -> code span
- `Event::Start(Tag::Link)` -> link span; keep the label, drop the URL from
  speech
- `Event::Start(Tag::Image)` -> image placeholder or alt text
- headings, lists, quotes, code blocks, rules -> block kinds

This is the safest option for CommonMark edge cases and reuses the EPUB display
patterns. Cost: one dependency and a shared block/inline model instead of
EPUB-only `InlineSpan`.

### 2. Extend the existing hand-written parser

Add a small inline scanner for `**`, `*`, `_`, backticks, links, images, and
escapes, then reuse the existing paragraph/chapter splitter. This avoids a
dependency but repeats CommonMark rules incorrectly over time. Acceptable only
if v1 deliberately supports a documented subset.

### 3. Strip markup for speech only

Keep raw Markdown in the reading view and pass cleaned text to TTS. This is the
smallest change, but the view stays ugly, click and word-highlight ranges need a
separate display-to-speech source map, and the user cannot see the styled text
they are hearing. Not recommended.

### Recommended shape

Move the inline style/block vocabulary out of `epub_blocks` into a shared
module, parse Markdown into the same blocks, and let the reading view and TTS
consume one representation. Display text and speech text should differ only at
hard line breaks, as they already do for EPUB. If they differ more, add an
explicit source map rather than relying on equal character counts.

## Edge cases

- Nested emphasis: `***bold italic***`, `**bold with *italic* inside**`.
- Intraword underscores: `snake_case_name` must not become italic.
- Escapes: `\*literal asterisks\*`.
- Inline code containing `*`, `_`, or backticks: `` `**not bold**` ``.
- Unclosed delimiters: `**unfinished` should stay literal, not eat the rest of
  the paragraph.
- Links: `[label](https://example.com)` speaks `label`, never the URL.
- Reference links and autolinks; bare URLs should not be read character by
  character.
- Images: `![alt](path.png)` renders alt text; speech policy must match the
  image-block rule used by EPUB.
- Headings: `# Title` displays `Title`, speaks `Title`, and still creates the
  chapter target from ticket 50.
- Hard line breaks: two trailing spaces or a backslash; preserve the visual
  break and map it to a space for speech, as EPUB does for `<br>`.
- Code blocks: keep the code text visible; decide whether a code block is
  spoken verbatim, skipped, or summarized. Do not let backticks reach G2P.
- Lists, blockquotes, horizontal rules, tables, and HTML blocks.
- Markdown tables and footnote syntax should not regress chapter detection.
- Unicode punctuation and smart quotes around emphasis markers.
- Empty or marker-only paragraphs (`**`, `---`, `[]()`) must not create empty
  TTS blocks.
- Cache and anchors: changing the paragraph text changes TTS cache keys and
  bookmark paragraph keys. Reparse-on-open is safe, but existing bookmarks must
  resolve through their stored key/ordinal fallback.

## Acceptance criteria

- The manual Markdown file renders `Paragraph highlight:` as bold text and
  speaks it as normal words.
- Displayed heading markers disappear from headings and list markers render as
  list items, not literal `-` text.
- TTS and word highlights use the same word positions as the visible text.
- Markdown chapter navigation still lists the same chapters as ticket 50.
- `cargo test` covers the edge cases above, with golden output for a rich
  Markdown fixture.

## Comments

Created from the user's manual check of `.agents/docs/manual-epub-reader.md`.
The TTS crash fix in `a51db33` made playback stable; this ticket covers the
remaining markup-in-speech and raw-markup display problem.

The parser half landed with ticket 67 in `505d247`. `chapters::markdown` now uses
`pulldown-cmark` (tables, strikethrough, footnotes, task lists) and emits plain
visible paragraphs plus heading chapters. Emphasis, inline code, links, images,
HTML, escapes, intraword underscores, unclosed delimiters, and hard breaks are
covered by unit tests and the `tests/fixtures/chapters/rich.md` golden output.
Display text and speech text are the same clean string, so word ranges,
highlights, and click-to-play stay aligned. Chapter detection uses the parsed
heading text.

Still open: the reading view paints the clean text with the default body font,
so bold spans are not visually weighted and list items have no bullet/indent
chrome. egui's bundled fonts have no bold face; that needs a bundled font or a
shared styled block model.
