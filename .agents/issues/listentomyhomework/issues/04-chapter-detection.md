# 04: chapter detection per format

Type: research

**What to build:** Define chapter detection for EPUB, PDF, Markdown, and plain text.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Rules for EPUB TOC and spine, PDF outline, Markdown headings, and TXT heuristics are recorded.
- [x] Fallback behaviour for documents without chapters is defined.
- [x] Edge cases such as a single-chapter document are noted.
- [x] The rules are recorded under `## Answer` in this ticket.

## Answer

### Shared chapter model

One model serves every format. A chapter is a title plus a jump target in
reading order:

```rust
pub struct Chapter {
    pub title: String,
    /// Nesting depth for the TOC overlay. Top-level chapters are 0.
    pub depth: usize,
    pub target: ChapterTarget,
}

pub enum ChapterTarget {
    /// Paragraph index in the `Document` paragraph stream.
    Paragraph(usize),
    /// PDF page index. Resolved to a paragraph when the page is extracted.
    PdfPage(usize),
}
```

`Document` gains `fn chapters(&self) -> &[Chapter]` with an empty default.
Chapters are ordered by reading position. The list may keep duplicate targets for
nested TOC rows, but `[`/`]` navigation collapses them.

Why a target enum: ticket 46 keeps PDF page extraction lazy. Resolving every
PDF bookmark to a paragraph at open would need `ensure_all`, which breaks the
first-page budget on large PDFs. A PDF chapter stores its destination page and
resolves to the first text paragraph on that page when the user jumps.

`[`/`]` use chapter target positions, not titles. "Previous" means the nearest
chapter before the current browse or spoken position; "next" means the nearest
one after. Both are no-ops at the document edges and never wrap. A current
position before the first chapter moves to the first chapter.

### EPUB: TOC first, spine fallback

- Parse the existing nested `EpubDocument::toc` depth-first and flatten it into
  `Chapter` values, preserving `depth`.
- `TocEntry.chapter` already resolves archive hrefs to spine indices. Its target
  is the chapter's first speech paragraph from
  `EpubReaderDocument::chapter_paragraph_start`.
- TOC entries whose href is missing or not in the spine are skipped. They do not
  guess a nearby chapter.
- Fragments are dropped by the existing parser. Every TOC entry pointing into
  the same spine file lands on that chapter's start. Fragment-level anchors are
  deferred; adding them later must not change chapter order.
- If the book has no usable TOC entries, fall back to linear spine chapters.
  Title is the resolved TOC title, then a non-empty file stem, then
  `Chapter {index + 1}`. `linear="no"` spine items are omitted from the fallback
  but remain jumpable if a TOC entry points at them.
- A TOC entry with an empty title is skipped; its children stay eligible.
- Duplicate targets are kept in the overlay but collapsed for `[`/`]`, keeping
  the first entry in reading order.

### PDF: document outline

- Read `PdfDocument.bookmarks()` through `pdfium-render` 0.9.6. Walk
  `PdfBookmark::iter_all_descendants` recursively, preserving child depth.
- Title is `PdfBookmark::title()`, whitespace-collapsed. Empty titles are
  skipped.
- Destination is `PdfBookmark::destination().page_index()`. If that is absent,
  use a local GoTo action (`PdfAction::as_local_destination_action`) and its
  destination page.
- Store `ChapterTarget::PdfPage(page_index)`. On jump, call
  `ensure_through(page_index)`, then pick the first paragraph whose
  `page_of_paragraph` is `page_index` or the next page with text. Scanned pages
  with no paragraph are skipped.
- Out-of-range destinations, non-local actions, remote/embedded actions, and
  encrypted or malformed outlines are ignored. A PDF with no usable outline has
  no chapters; do not synthesise chapters from page numbers.
- Bookmark destinations on the same page collapse for `[`/`]` but remain
  separate overlay rows. Full destination coordinates are not required in v1;
  jumping to the page start is the contract.
- PDF outline handling stays behind `pdf::PdfEngine`, like page rendering and
  structure order. The reader and app must not import `pdfium-render`.
- A fixture with a nested outline is required before implementation. None of
  the current PDF fixtures carries `/Outlines`.

### Markdown: ATX and setext headings

- Detect headings from source lines before `paragraph::segment` loses line
  boundaries. A Markdown loader must emit heading paragraphs in the same pass as
  body paragraphs.
- ATX heading: up to three leading spaces, one to six `#` characters, then
  whitespace or end of line. Strip the leading markers and an optional closing
  run of `#` characters. Example: `## Part One ##` becomes `Part One` at depth
  1.
- Setext heading: a nonblank text line followed immediately by a line of `===`
  (level 1) or `---` (level 2). The text line is the title; the underline is not
  a paragraph.
- A heading is its own visual paragraph even when the author did not put a blank
  line after it. The heading text still goes through TTS like any paragraph.
- Levels 1-6 all become chapters, with `depth = level - 1`.
- A `#` inside a paragraph or a line that is not wholly a heading is body text.
  Fenced code blocks must suppress heading detection inside the fence. The
  existing app ignores Markdown syntax when rendering; chapter detection must
  not drop the heading text.

### Plain text: conservative line heuristic

- Detect only an explicit chapter label at the start of a standalone line,
  case-insensitively: `Chapter`, `Part`, `Book`, `Volume`, or `Section`, then
  whitespace and a number, Roman numeral, or number word (`One`, `Two`, ...).
- The candidate line must be at most 80 characters, contain at least one
  non-label word or numeral, and end without `.,;:!?`.
- A candidate line is split out as its own paragraph even if the author omitted
  a blank line after it. This avoids swallowing the heading into the first body
  paragraph and keeps chapter selection stable.
- No all-caps or numeric-only heuristic in v1. They produce false positives in
  bibliographies, tables of contents pasted as text, and verse. Revisit only
  with a fixture that shows the need.
- Plain text with no matching line has no chapters.

### Fallback and edge cases

- Every format may return an empty chapter list. The reader stays usable: `[`
  and `]` are no-ops, and the TOC overlay shows `No chapters in this document`.
- A one-chapter document lists that chapter; both `[` and `]` are no-ops.
- A chapter at paragraph 0 is valid. A chapter target equal to the current
  position is skipped when searching in that direction.
- Titles are whitespace-collapsed, trimmed, and never empty after fallback.
- Chapter detection never changes the paragraph stream that playback already
  uses. For EPUB and PDF it only reads existing paragraph mappings. For
  Markdown and TXT, heading paragraphs are produced after the raw parsed cache
  is read, so the existing parsed cache stays valid. Bump a cache format only
  if the cached text itself stops being raw source text.
- The overlay is a keyboard-driven panel, not a new window, matching the
  Recents/menu direction in ticket 64.

### Test plan for ticket 50

- EPUB: flat and nested TOCs, TOC-less spine fallback, duplicate targets,
  empty titles, a single chapter, and a TOC entry outside the spine.
- PDF: nested outline, bookmark without destination, remote action, out-of-range
  page, scanned destination page, no outline, and proof that opening does not
  extract all pages.
- Markdown: ATX levels 1-6, closing hashes, setext level 1 and 2, heading with
  no following blank line, heading inside a fenced code block, and no headings.
- TXT: each label keyword, Roman and word numerals, a body line that merely
  starts with `Chapter`, overlong candidates, terminal punctuation, and no
  matches.
- Navigation: previous/next from before, between, and after chapters; no wrap;
  single chapter; empty chapter list; TOC selection jumps to the target and
  closes the overlay.

## Comments

Researched against `epub.rs`, `epub_reader.rs`, `pdf_reader.rs`, `pdf.rs`,
`document.rs`, `paragraph.rs`, `desires.md`, and `pdfium-render` 0.9.6's
bookmark API. Ticket 50 implements the model and UI; this ticket records the
rules only.
