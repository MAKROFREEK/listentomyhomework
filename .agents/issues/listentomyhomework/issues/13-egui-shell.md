# 13: egui application shell

Type: task

**What to build:** Stand up the desktop shell: window, burger menu, minimal playbar stub, quit, and fullscreen.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] The app opens a window and exits on `q` or Exit.
- [x] The burger menu lists Open, Recents, Settings, About, and Exit.
- [x] The playbar stub is visible and non-interactive.
- [x] `f` toggles fullscreen.

## Comments

Window launch verified under Xvfb (ran until timeout, no crash). Keyboard and menu behaviour are wired in `ReaderApp`; manual visual check remains for a desktop session.
