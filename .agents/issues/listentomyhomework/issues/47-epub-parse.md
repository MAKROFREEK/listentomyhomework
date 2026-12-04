# 47: EPUB container, spine, and TOC parsing

Type: task

**What to build:** Parse the EPUB container into a spine-ordered document with chapters and metadata.

**Blocked by:** 16 (Document seam with TXT and Markdown loading)

**Status:** resolved

- [x] Container and package documents are parsed.
- [x] Spine order drives reading order.
- [x] TOC entries map to chapters.
- [x] Fixture EPUBs cover single-chapter and multi-chapter books.

## Comments

Completed in `1896970`.

`epub::EpubDocument::open` wraps the `epub` 2.1.6 crate and exposes
`EpubMetadata { title, authors, language, identifier }`, a spine-ordered
`Vec<EpubChapter>`, and a nested `Vec<TocEntry>`. Each chapter keeps its manifest
id, archive href, media type, linear flag, TOC-derived title, and raw XHTML for
the ticket 48 block renderer. Chapters are loaded in spine order; a missing
manifest resource is a typed error.

TOC parsing handles both EPUB 2 `toc.ncx` and EPUB 3 navigation documents.
Navigation hrefs are normalised as archive-relative paths, fragments are
dropped, and every entry resolves to a spine index when its target is in the
spine. Chapter titles come from the first TOC entry that points at them, so
nested TOC entries work.

Fixtures: `tests/fixtures/epub/single.epub` is an EPUB 2 book with one chapter
and an NCX TOC; `tests/fixtures/epub/multi.epub` is an EPUB 3 book with three
chapters, two authors, and a nested navigation-document TOC. Both are generated
deterministically by `scripts/make-epub-fixtures.py`.

Automated gates: `cargo test` (188 library tests), `cargo clippy --all-targets
-- -D warnings`, `cargo build`, and `cargo build --release` pass. App wiring and
HTML block rendering belong to tickets 07, 48, and 49.
