# Manual: keybind editor and help overlay

Ticket 54 captures and persists keybindings, rejects conflicts, resets one or
all actions, and lists the active bindings in the help overlay. No model or
audio device is needed.

## Setup

```sh
cargo run
```

Open **Menu > Keybindings**.

## Capture and persist

1. Click the binding next to **Toggle theme** (default `T`).
   - The button reads `Press a key...`.
2. Press `Y`.
   - The button reads `Y` and capture stops.
3. Press `Y`.
   - The theme toggles.
4. Close the app and reopen it.
5. Open **Menu > Keybindings**.
   - **Toggle theme** still reads `Y`.

## Conflict detection

1. Click the binding next to **Toggle theme**.
2. Press `J` (already bound to **Next paragraph**).
   - A red message says `J is already bound to Next paragraph.`
   - Capture stays open.
   - The previous theme binding is unchanged.
3. Press `Escape`.
   - Capture stops and the conflict message clears.

## Reset

1. Change **Toggle theme** to `Y` again.
2. Click **Reset** on that row.
   - The binding returns to `T`.
3. Change two different bindings, then click **Reset all**.
   - Every row returns to its default.
4. Close and reopen the app.
   - The reset values persist.

## Help overlay

1. Press `?`.
   - A Keyboard shortcuts overlay opens.
2. Confirm each row shows the current binding:
   - **Toggle theme** shows the saved binding, not the old default.
   - Chapter navigation shows `[` and `]`.
   - Play or pause shows `Space`.
3. Close the overlay with `?` or the window close button.

## Defaults to record

| Action | Default |
| --- | --- |
| Open document | `O` |
| Next / previous paragraph | `J` / `K` |
| Next / previous word | `W` / `B` |
| First / last paragraph | `G` / `Shift+G` |
| Half page down / up | `Ctrl+D` / `Ctrl+U` |
| Zoom in / out / reset | `+` / `-` / `Ctrl+0` |
| Start / end of line | `0` / `$` |
| Previous / next chapter | `[` / `]` |
| Play or pause | `Space` |
| Restart from cursor | `Enter` |
| Seek back / forward | `H` / `L` |
| Clear cursor | `Escape` |
| Slow down / speed up | `,` / `.` |
| Toggle theme | `T` |
| Toggle fullscreen | `F` |
| Quit | `Q` |
| Help overlay | `Shift+?` |
| Snap to spoken word | `Z` |

## Pass criteria

- A captured key changes the action immediately and survives a restart.
- A conflicting key is rejected before saving, and the old binding stays.
- Reset one and Reset all both persist.
- The help overlay reflects the active bindings, not a hard-coded list.
- Action labels, binding buttons, and Reset buttons line up in columns.
- Closing the keybind window while capturing does not leave keys blocked.
