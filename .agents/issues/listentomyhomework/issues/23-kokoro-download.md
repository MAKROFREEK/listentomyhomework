# 23: Kokoro model and voice download

Type: task

**What to build:** Download the pinned Kokoro model and voice assets with explicit consent, progress, verification, and resume.

**Blocked by:** 11 (app data directories and content hashing), 13 (egui application shell)

**Status:** ready-for-agent

- [ ] The download modal shows size, license, and progress.
- [ ] Downloaded files are verified against pinned SHA-256 values.
- [ ] Interrupted downloads resume rather than restart.
- [ ] No large download starts without user action.
