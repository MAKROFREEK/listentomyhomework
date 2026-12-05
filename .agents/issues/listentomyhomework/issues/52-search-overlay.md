# 52: in-document search overlay

Type: task

**What to build:** Search within the open document and jump between matches.

**Blocked by:** 18 (reading view and paragraph browse cursor), 44 (PDF read-aloud slice), 49 (EPUB read-aloud slice)

**Status:** resolved

- [x] `/` opens a search overlay and highlights matches.
- [x] `n` and `N` move to the next and previous match.
- [x] The view scrolls to the active match.
- [x] No library-wide index is built.

## Comments

Implementation is in place. `search::find_matches` scans the open document's
visual paragraphs case-insensitively; the Search window paints all matches,
marks the active one, and jumps with Enter or the Prev/Next buttons. `n`/`N`
work while the overlay is closed; while it is open, typing stays in the query
field. The manual script is `.agents/docs/manual-search.md`; it is waiting for
the user's run. Implementation commit: `5ccdb53`.

Manual run on 2026-12-05: the overlay, match painting, and Prev/Next buttons
passed. `n`/`N` were pressed while the Search window was open and its query
field still had focus, so the app deliberately kept those keys as text input.
Fixed in `01fae7d`: after the query field loses focus, `n`/`N` move matches
with the overlay still open. The user confirmed `n`/`N` work perfectly on
2026-12-05. Ticket resolved in `5ccdb53` with the follow-up in `01fae7d`.
