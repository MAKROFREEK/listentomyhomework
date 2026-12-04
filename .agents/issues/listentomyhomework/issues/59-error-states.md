# 59: empty and error state audit

Type: task

**What to build:** Cover every empty and error state defined by the desires document.

**Blocked by:** 15 (recents, open dialog, and empty state), 23 (Kokoro model and voice download), 45 (scanned and mixed PDF states)

**Status:** ready-for-agent

- [ ] Empty library, missing model, no PDF text, unreadable text layer, and corrupt cache states exist.
- [ ] Each state has a clear message and a next action.
- [ ] No state falls through to a panic.
