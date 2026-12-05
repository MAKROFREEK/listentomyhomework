# 58: file-move detection and re-link

Type: task

**What to build:** Detect a moved or missing source file and offer a re-link flow.

**Blocked by:** 15 (recents, open dialog, and empty state), 53 (bookmarks and restore)

**Status:** resolved

- [x] A missing path is detected without crashing.
- [x] The user can choose a replacement file.
- [x] The replacement is verified by content hash.
- [x] Recents and bookmarks update after re-link.

## Comments

Implementation is in place. Missing recents are labelled `(missing)`, open the
re-link window, and refuse a replacement whose SHA-256 differs from the stored
content hash. A successful re-link keeps the document id, so recents, positions,
and bookmarks stay attached. The manual script is
`.agents/docs/manual-relink.md`; it is waiting for the user's run. Implementation
commit: `5ccdb53`.

Manual check passed on 2026-12-05: missing-path detection, hash-checked
replacement, refusal of a non-matching file, and recents/bookmark retention all
worked. Ticket resolved in `5ccdb53`.
