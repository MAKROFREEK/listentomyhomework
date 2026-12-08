# Manual: popup windows centre on first open

Fixture: any document, or none. This check needs a graphical session; it is not
part of `cargo test`.

Run the app from the repository root:

```
cargo run
```

## Steps

1. Open the burger menu and choose Reading → Bookmarks, with a document open
   and at least one bookmark saved.
   - The Bookmarks window opens centred in the reading area, not at egui's
     cascade offset.
   - No flicker or visible jump on the opening frame.
2. Close it with its X, then open Bookmarks again.
   - It reopens where it was.
3. Drag the Bookmarks window up and to the left, close it, then reopen it.
   - It reopens at the dragged spot, not centred again.
4. Repeat the open/close/reopen check for Settings, About, and Licenses.
   - Each centres on its first open of the session and keeps its spot
     afterwards.
   - Licenses opened from the About button centres too.
5. Open the Re-link window by opening a document whose file has moved.
   - It centres on its first open of the session.
   - Closing it and re-linking another missing document does not re-centre.
6. Switch between Settings tabs, including Help and Keybinds.
   - The window keeps the same size on every tab; tall content scrolls.
7. Drag every window towards each screen edge and corner.
   - Windows stay fully inside the viewport and never leave the screen.
   - Windows remain draggable after their first open.
8. Resize the app window, then close and reopen a dragged popup.
   - The popup keeps its remembered position; it is not re-centred.
9. Resize the app window smaller than 760×560, then open a popup.
   - The popup shrinks to fit the content area.
10. Quit and relaunch.
   - Popups open centred again, because eframe has no `persistence` feature.

## Recorded geometry

The opening frame's centred rect was recorded through egui's own memory with an
`#[ignore]`d test, at a 1600×1000 content area:

```
cargo test --lib -- --ignored --nocapture popup_geometry_for_the_manual_script
```

| Window | Content centre | Window centre | Size |
|---|---|---|---|
| About | (800, 500) | (800, 500) | 760×560 |
| Licenses and notices | (800, 500) | (800, 500) | 760×560 |
| Settings (every tab) | (800, 500) | (800, 500) | 760×560 |
| Bookmarks | (800, 500) | (800, 500) | 760×560 |

Every popup shares one outer size of 760×560, clamped to the content area when
the app window is smaller. Content that does not fit scrolls inside the window.

Re-link needs a missing-file record to paint, so it is not included in that
table. It uses the same helper and is covered by the transition unit tests.

## Pass criteria

- Settings, About, Licenses, Bookmarks, and Re-link open centred in the
  content area on their first open of the session.
- Every popup uses the same 760×560 outer size, clamped to the content area,
  and does not change size when a Settings tab changes.
- No one-frame jump or flicker on the opening frame.
- A dragged window keeps its position when closed and reopened.
- Windows stay draggable and constrained inside the viewport.
- Positions reset between launches; persistence settings untouched.

## Result

Not yet run. Record the date, platform, window size, and a screenshot per window
here after a human pass on a real display.
