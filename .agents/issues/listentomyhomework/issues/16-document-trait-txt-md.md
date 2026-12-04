# 16: Document seam with TXT and Markdown loading

Type: task

**What to build:** Load plain text and Markdown through a common document seam exposing ordered visual paragraphs.

**Blocked by:** 15 (recents, open dialog, and empty state)

**Status:** resolved

- [x] TXT and Markdown files load into ordered visual paragraphs.
- [x] Parsed output is cached by content hash and reused.
- [x] Unit tests cover empty, short, and multi-paragraph documents.
- [x] A filesystem failure returns a typed error.

## Comments

Completed in `9c4cdf9`.

`document::load` exposes the `Document` seam. The parsed cache stores extracted text under `<content-hash>.txt`; paragraph splitting runs on load so ticket 17 can change the rules without invalidating the cache. Cache writes are atomic. The SQLite row type is now `DocumentRecord`, freeing `Document` for the seam. App wiring waits for ticket 18.
