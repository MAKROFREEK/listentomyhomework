# 46: PDF first-page budget

Type: task

**What to build:** Meet the first-page latency budget for large PDFs.

**Blocked by:** 44 (PDF read-aloud slice)

**Status:** claimed

- [ ] The first page of a 100 MB PDF is visible within 1.5 seconds. Automated
      open path measured; GUI confirmation pending.
- [x] The document is not fully parsed or preloaded at open.
- [x] The measurement conditions and number are recorded.

## Comments

Implemented in `3dc2261`. `PdfReaderDocument::open` now extracts two warm-up
pages and leaves the rest `ReaderPageState::Pending`. `ensure_through` extracts
pages in order as the reading view scrolls them into view; Playback calls
`ensure_all` before it builds the document-wide schedule. Warm-up pages
establish the repeated-margin and body-font statistics used by `pdf_skip`.

`pdf_skip::SkipStats` and `pdf_text::push_page` make the skip and paragraph
passes incremental without changing the eager `from_pages` output. A later page
that continues the previous paragraph merges into it, so already-issued
paragraph indices stay stable.

`pdf_layout::cluster_lines` now caches each candidate line's baseline, font, and
horizontal extent instead of rescanning every group for every character. That
cut one 80-line page from about 196 ms to 2.4 ms in release, which keeps
on-demand extraction and the Playback full extraction cheap. Golden geometry
fixtures are unchanged.

Measurement: 8-core x86-64 Linux, release build, 105,993,375-byte synthetic
fixture from `scripts/make-pdf-perf-doc.sh`, warm OS page cache. Reading and
hashing the source, then opening the PDF, took 0.424 s median of five runs
(range 0.424–0.429 s) with 2 of 120 pages extracted. Most of the time is the
100 MB read and SHA-256; PDF extraction of the warm-up pages is about 40 ms.
The ignored benchmark is `tests/pdf_first_page.rs`; the script is
`.agents/docs/manual-pdf-first-page.md`.

Automated gates pass: `cargo test`, `cargo clippy --all-targets -- -D warnings`,
`cargo build`, and `cargo build --release`. The GUI check still needs the user
at the machine.
