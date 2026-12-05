# 53: bookmarks and restore

Type: task

**What to build:** Toggle and list bookmarks anchored to a paragraph or word.

**Blocked by:** 09 (bookmark anchor and re-link model), 12 (SQLite schema and migrations), 44 (PDF read-aloud slice), 49 (EPUB read-aloud slice)

**Status:** resolved

- [x] `m` toggles a bookmark at the cursor.
- [x] The bookmark list jumps to the anchor.
- [x] Bookmarks survive relaunch and are keyed by document hash and version.
- [x] A missing or changed document produces a defined state.

## Comments

Implementation is in place. `bookmark::BookmarkAnchor` stores the document hash,
paragraph key, ordinal, word, and character offset; resolution reports exact,
rekeyed, approximate, stale, or unavailable. The library schema is migrated to
version 2 with the anchor columns. `m` toggles at the cursor, **Menu >
Bookmarks** lists and jumps, and non-exact rows self-heal after an explicit
jump. The manual script is `.agents/docs/manual-bookmarks.md`; it is waiting for
the user's run. Implementation commit: `5ccdb53`.

Manual check passed on 2026-12-05: toggling, listing, jumping, persistence, and
document-change resolution worked as specified. Ticket resolved in `5ccdb53`.
