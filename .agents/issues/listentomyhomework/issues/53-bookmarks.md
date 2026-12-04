# 53: bookmarks and restore

Type: task

**What to build:** Toggle and list bookmarks anchored to a paragraph or word.

**Blocked by:** 09 (bookmark anchor and re-link model), 12 (SQLite schema and migrations), 44 (PDF read-aloud slice), 49 (EPUB read-aloud slice)

**Status:** ready-for-agent

- [ ] `m` toggles a bookmark at the cursor.
- [ ] The bookmark list jumps to the anchor.
- [ ] Bookmarks survive relaunch and are keyed by document hash and version.
- [ ] A missing or changed document produces a defined state.
