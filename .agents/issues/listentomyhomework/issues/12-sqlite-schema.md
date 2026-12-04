# 12: SQLite schema and migrations

Type: task

**What to build:** Create the SQLite source of truth for documents, recents, bookmarks, positions, settings, and keybinds.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] All six data areas have tables with a documented schema.
- [x] WAL mode and one connection are configured.
- [x] An additive migration from an empty database is tested.
- [x] Opening an existing database does not lose data.

## Comments

Completed with nine passing tests, clippy clean.
