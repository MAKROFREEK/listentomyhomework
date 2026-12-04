# 17: visual paragraph segmentation

Type: task

**What to build:** Turn loaded text into stable visual paragraphs suitable for cursor navigation and highlighting.

**Blocked by:** 16 (Document seam with TXT and Markdown loading)

**Status:** resolved

- [x] Blank-line-separated paragraphs are preserved.
- [x] Wrapped prose lines are joined.
- [x] Golden fixtures pin paragraph boundaries and counts.
- [x] Segmentation is deterministic across runs.

## Comments

Completed in `c0a533c`.

`paragraph::segment` now owns visual paragraph rules. Fixtures under `tests/fixtures/paragraphs/` cover empty, short, wrapped, blank-line, Markdown, and CRLF input. `document::load` consumes the segmenter.
