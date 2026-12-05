# 59: empty and error state audit

Type: task

**What to build:** Cover every empty and error state defined by the desires document.

**Blocked by:** 15 (recents, open dialog, and empty state), 23 (Kokoro model and voice download), 45 (scanned and mixed PDF states)

**Status:** resolved

- [x] Empty library, missing model, no PDF text, unreadable text layer, and corrupt cache states exist.
- [x] Each state has a clear message and a next action.
- [x] No state falls through to a panic.

## Comments

Implementation is in place. The audit covers the empty library, missing model,
no PDF text, scanned pages, unreadable text layers, missing files with re-link,
and corrupt parsed/audio caches. Unreadable layers now name the page and suggest
another copy. The manual script is `.agents/docs/manual-error-states.md`; it is
waiting for the user's run. Implementation commit: `5ccdb53`.

Manual check passed on 2026-12-05: the empty library, missing model, no PDF
text, missing file, corrupt cache, and unreadable-layer states all showed a
message and next action without a panic. The missing-model dialog was confirmed
working. Ticket resolved in `5ccdb53`.
