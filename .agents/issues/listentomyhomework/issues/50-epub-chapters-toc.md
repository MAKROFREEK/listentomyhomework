# 50: chapter navigation and TOC overlay

Type: task

**What to build:** Navigate chapters across supported formats with keys and an overlay.

**Blocked by:** 04 (chapter detection per format), 49 (EPUB read-aloud slice)

**Status:** resolved

- [x] `[` and `]` move to the previous and next chapter.
- [x] The TOC overlay lists chapters and jumps on selection.
- [x] The menu exposes the same chapter navigation.
- [x] Behaviour is defined for documents without chapters.

## Comments

Implementation is in place. `chapters::Chapter` / `ChapterTarget` carry a title,
TOC depth, and either a paragraph target or a lazy PDF page target. `Document`
exposes `chapters()`.

- EPUB flattens the parsed TOC and falls back to linear spine chapters.
- PDF reads nested bookmarks through `PdfEngine::outline`; the page target is
  resolved with `ensure_through` only when the user jumps.
- Markdown detects ATX and setext headings before paragraph grouping.
- TXT detects conservative `Chapter`/`Part`/`Book`/`Volume`/`Section` labels.
- `[`/`]`, Menu Previous/Next chapter, and the Contents overlay share one
  navigation path. Documents without chapters show `No chapters in this
  document.`

Automated coverage pins EPUB nested TOC order and fallback titles, PDF outline
extraction against `tests/fixtures/pdf/outline.pdf`, lazy PDF chapter jumps,
Markdown and TXT detection, navigation edges, and duplicate-target collapse.

Manual script: `.agents/docs/manual-chapters.md`. It is waiting for the user's
run. Ticket 49's manual script is also still pending, so ticket 50 is not marked
resolved yet.

Manual check passed on 2026-12-05 for EPUB, PDF outline, Markdown, and TXT
chapter navigation, nested Contents, no-wrap edges, and no-chapter documents.
Ticket resolved in `57dc6c9`.
