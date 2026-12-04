# 11: app data directories and content hashing

Type: task

**What to build:** Provide the per-platform app data layout and a stable content hash for documents and assets.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] On Linux the app data root resolves to `~/.local/share/listentomyhomework/`.
- [x] The parsed, audio, and models directories are created on demand.
- [x] An environment override is supported for tests.
- [x] SHA-256 of file bytes is stable and covered by a unit test.

## Comments

Completed in `889f515`. Five unit tests, clippy clean.
