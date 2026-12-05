# 54: keybind editor and help overlay

Type: task

**What to build:** Let the user capture, reset, and inspect keybindings with conflict detection.

**Blocked by:** 13 (egui application shell)

**Status:** resolved

- [x] A key can be captured and bound to an action.
- [x] Conflicting bindings are reported before saving.
- [x] One binding or all bindings can be reset.
- [x] Bindings persist in SQLite.
- [x] `?` shows a help overlay that reflects the active bindings.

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
`.agents/docs/manual-keybinds.md`.

The user ran the keybind editor and reported: "key map is good works well". The
same review asked for aligned rows; the keybind list now uses an egui grid with
fixed-width binding buttons and a dedicated Reset column, so action labels,
bindings, and reset buttons line up. Follow-up cursor-follow and `0`/`$`
requests are recorded in ticket 66.

Resolved in `a646529` (keybind editor in `bc39773`, alignment follow-up in
`a646529`).
