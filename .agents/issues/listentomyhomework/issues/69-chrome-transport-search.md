# 69: chrome, menu, transport, and search cleanup

Type: task

**What to build:** Tighten the ticket 64 chrome to the agreed final layout. The page card itself is good; this ticket removes duplicate controls and fixes the transport/search placement.

**Related:** 64 (chrome overhaul baseline, implemented in `7a84b9e`).

**Status:** resolved

![Reading submenu and Recents](69-menu-recents.png)

![Transport bar with seek track](69-transport-seek.png)

## Voice control

- Remove the `Voice` trigger from the bottom transport bar.
- Keep one voice selector in **Settings > Playback**. It lists `Default`, the single voices, and the custom blend field.
- The transport bar keeps playback, time, seek, and volume only.
- No second voice menu or floating voice window.

## Reading menu

- Remove `Keybindings` and `Help` from the burger menu's **Reading** submenu.
- Keep the Keybinds tab inside Settings.
- Keep the Help tab inside Settings as a short usage guide; shortcuts stay in
  Keybinds.
- Keep Open, Recents, Reading, Settings, About, and Exit at the top level. Recents stays nested in the same dropdown surface.

## Search strip

- Replace the floating Search `egui::Window` with a fixed search strip anchored at the **bottom-left** of the window, just above the transport bar.
- It overlays the lower-left page-card area and does not move the page card.
- Contents: query field, match count, Previous/Next, close button. `/` opens it; Escape closes it; Enter jumps to the next match.
- The PDF page counter stays visible in the transport bar while search is open.
- Typing in the query must not trigger reader shortcuts.

## Seek track

- The seek track spans the transport width above the icon row.
- Elapsed and total time sit centred above the track in monospace.
- Hovering the track shows the time at the pointer in a tooltip.
- The track and thumb must not overlap the play/pause, previous/next, volume, or speaker icons.
- Dragging the thumb seeks; clicking the track seeks.

## Acceptance criteria

- [x] No `Voice` button appears in the transport bar; Settings > Playback owns voice selection.
- [x] `Keybindings` and `Help` are absent from the Reading submenu and still present in Settings.
- [x] Search opens as a bottom-left strip above the transport bar, not a floating window.
- [x] Search shows query, match count, Previous/Next, and close; `/`, Escape, and Enter behave as above.
- [x] The PDF page counter remains visible while search is open.
- [x] The seek track spans the transport width above the icons; time sits centred above it, and no control overlaps.
- [x] Light and dark page themes keep the chrome fixed.
- [x] Manual script records the visible result for the menu, transport, search strip, and PDF page counter.

## Comments

Claimed in `38d4e04`. Implementation is `b12288f`.

- The transport voice trigger and `voice_menu` are gone; Settings > Playback is
  the only voice selector and shows an `Active:` line.
- Reading keeps Previous chapter, Next chapter, Contents, Search, and Bookmarks;
  Keybindings and Help remain Settings tabs.
- Search is a fixed bottom-left `egui::Area` above the transport bar, with query,
  match count, Previous/Next, and a close button. `/`, Escape, and Enter keep
  their behaviour.
- `transport_layout` owns the icon, time, track, and volume geometry. The seek
  bar spans the transport width above the icons, time is centred above it, and
  hovering shows the time at the pointer; volume is anchored 24 px from the right
  edge and shrinks on narrow windows.
- Automated checks: `cargo test`, `cargo clippy --all-targets -- -D warnings`,
  `cargo build`, and `cargo build --release` pass.
- Manual script: `.agents/docs/manual-chrome-transport-search.md`.

Manual follow-up: the transport icon spacing and volume width now shrink on
narrow windows so controls cannot overlap. The seek track is a thin full-width
bar above the icon row, with elapsed/total time centred above it and a
YouTube-style timestamp tooltip when the track is hovered. Settings > Help is
now a short usage guide, not a dynamic shortcut table; shortcuts stay in
Settings > Keybinds.

Resolved after the user's manual pass: "Working well now." Implementation is
`717e89b`; the manual result is recorded in
`.agents/docs/manual-chrome-transport-search.md`. Automated checks pass:
`cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo build`, and
`cargo build --release`.
