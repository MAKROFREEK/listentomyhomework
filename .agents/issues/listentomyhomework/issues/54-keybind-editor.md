# 54: keybind editor and help overlay

Type: task

**What to build:** Let the user capture, reset, and inspect keybindings with conflict detection.

**Blocked by:** 13 (egui application shell)

**Status:** claimed

- [ ] A key can be captured and bound to an action.
- [ ] Conflicting bindings are reported before saving.
- [ ] One binding or all bindings can be reset.
- [ ] Bindings persist in SQLite.
- [ ] `?` shows a help overlay that reflects the active bindings.

## Comments

Implementation is in place. `keymap` owns the action list, default bindings,
conflict checks, persistence encoding, and key capture. `Library` reads and
replaces the `keybinds` table. The reader routes transport, reading, chapter,
theme, fullscreen, open, quit, snap, and help keys through the active keymap.

**Menu > Keybindings** captures a key, reports conflicts without saving, and
resets one or all actions. **Menu > Help**, and `?`, list the active bindings.
Capture accepts Escape to cancel and blocks normal shortcuts while active.

`cargo test` covers default conflict freedom, encoding round trips, unknown
saved rows, conflict rejection, and reset. The manual script is
`.agents/docs/manual-keybinds.md`; it is waiting for the user's run.
