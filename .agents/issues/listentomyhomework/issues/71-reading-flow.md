# 71: wheel override and contents sidebar

Type: task

**What to build:** Let the mouse wheel take over scrolling, and add a keyboard-toggled contents sidebar.

**Related:** 50 (Contents overlay), 66 (cursor follow).

**Status:** claimed

## Scroll wheel override

- Keep the existing outline-follow behaviour for keyboard cursor and chapter movement.
- When the user scrolls with the mouse wheel, move the viewport freely and suspend outline-follow.
- Outline-follow resumes on the next keyboard cursor move, chapter move, or snap action.
- Wheel scrolling must work even while the browse cursor is visible and the viewport would normally follow it.
- Do not change the z snap-to-spoken behaviour; playback highlighting still follows the spoken word.
- Detect raw/smooth scroll deltas for the active reading view, not pointer hover alone.

## Contents sidebar

- Add a left-side Contents sidebar that overlays the page card instead of reflowing it.
- Toggle key: `c` by default. Add it as a keymap `Action`, with a help row and capture support so it is remappable.
- The sidebar lists the nested chapter tree and keeps the current chapter marked.
- Escape closes the sidebar.
- Selecting a chapter jumps to it and closes the sidebar.
- Opening Contents closes Settings, Search, Bookmarks, and other overlays; opening another overlay closes Contents.
- Keep the burger menu's Contents item as a second entry point.
- Do not replace the sidebar with a floating `egui::Window`.

## Acceptance criteria

- [ ] Mouse wheel scrolls the reading view while follow is active and stops follow.
- [ ] The next keyboard cursor/chapter/snap action resumes follow.
- [ ] `c` opens and closes the Contents sidebar.
- [ ] `c` is remappable in Settings > Keybinds and appears in Help.
- [ ] Escape closes the sidebar.
- [ ] Chapter selection jumps and closes.
- [ ] The sidebar overlays the page card; the card does not reflow.
- [ ] Unit tests cover the follow-suspension decision and the new keymap action.
- [ ] Manual script records wheel scrolling, `c`, remap, Escape, and chapter jump.

## Comments

Implementation is `727ddb7`. Wheel deltas are read from the active reading
view's `smooth_scroll_delta` and suspend `follow_scroll`; cursor, chapter, line,
and snap actions resume it. Contents is now a left `egui::Area` sidebar with a
remappable `ToggleContents` action (default `c`), a current-chapter marker,
Escape close, and mutual exclusion with Settings, Search, Bookmarks, and About.
Automated checks pass: `cargo test`, `cargo clippy --all-targets -- -D warnings`,
`cargo build`, and `cargo build --release`. Unit tests cover the follow-suspension
decision, the current-chapter marker, and the remappable action. Manual script:
`.agents/docs/manual-reading-flow.md`. Awaiting the user's manual pass.

Second pass `c971f13`: the sidebar is now flush left at 220 px, runs from the
top bar to the transport bar, keeps the Contents header and Close button, has
no chapter icons or three-dot menus, and marks the current chapter with a
full-width blue row. Automated checks still pass. Awaiting the user's final
visual check.

Final polish `8aab986`: chapter titles are laid out to the sidebar width with a
single-row ellipsis and a hover tooltip for the full title, so long names cannot
paint over the page card.
