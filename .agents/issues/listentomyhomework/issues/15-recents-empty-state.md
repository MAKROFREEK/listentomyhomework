# 15: recents, open dialog, and empty state

Type: task

**What to build:** Open a document from the app, persist it as a recent, and restore recents after relaunch, with an empty-library prompt.

**Blocked by:** 11 (app data directories and content hashing), 12 (SQLite schema and migrations), 13 (egui application shell)

**Status:** resolved

- [x] Opening a file records its absolute path, content hash, and metadata.
- [x] Recents survive relaunch and can be reopened.
- [x] An empty library shows the recents/open prompt.
- [x] A missing file produces an error state instead of a crash.

## Comments

Native dialog via `rfd`. Recents come from SQLite and load at startup. Missing files fail at canonicalization and render an error label. Covered by library tests; interactive dialog check remains manual.
