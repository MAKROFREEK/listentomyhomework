# 15: recents, open dialog, and empty state

Type: task

**What to build:** Open a document from the app, persist it as a recent, and restore recents after relaunch, with an empty-library prompt.

**Blocked by:** 11 (app data directories and content hashing), 12 (SQLite schema and migrations), 13 (egui application shell)

**Status:** ready-for-agent

- [ ] Opening a file records its absolute path, content hash, and metadata.
- [ ] Recents survive relaunch and can be reopened.
- [ ] An empty library shows the recents/open prompt.
- [ ] A missing file produces an error state instead of a crash.
