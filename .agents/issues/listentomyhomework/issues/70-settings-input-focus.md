# 70: settings reset and text-field shortcut isolation

Type: task

**What to build:** Add a reset-to-default control to the Highlights tab and stop reader shortcuts from firing while any text field owns the keyboard.

**Related:** 64 (reference highlight defaults and chrome).

**Status:** claimed

![Highlights tab while a text field has focus](70-highlight-settings.png)

## Highlights reset

- Add a **Reset to defaults** button to Settings > Highlights.
- Defaults are the ticket 64 reference palette: paragraph `#cccccc`, word `#a8bdde`, cursor `#71a5f8`, opacity `1.0`.
- Reset updates the colour pickers, the live preview, and the persisted settings immediately.
- Reset does not touch playback, voice, speed, keymaps, or other settings.
- Keep the existing legacy-blue migration; reset is an explicit action for custom values.

## Text-field shortcut isolation

- While any text input has focus, block every bare-key reader shortcut: `f`, Space, `n`, `N`, `t`, `c`, `g`, `G`, `w`, `b`, `h`, `l`, `/`, `[`, `]`, `0`, `$`, and the rest.
- Escape still cancels/closes the active field or overlay.
- Enter still submits where the field defines submission.
- The specific reported bug: typing `f` in the voice-blend field must insert `f` and must not toggle fullscreen.
- The same rule applies to the search query, voice-blend field, and any future settings text field.
- Do not rely on a hard-coded list of fields. Use egui's text-focus state so future text fields inherit the rule.

## Acceptance criteria

- [ ] Reset to defaults restores the four reference values and persists them.
- [ ] Reset updates the Highlights preview without closing Settings.
- [ ] Typing `f` in the voice-blend field inserts `f`; the window stays windowed.
- [ ] Typing Space, `n`, `t`, and `c` in a text field types the character or space instead of moving, searching, toggling theme, or opening Contents.
- [ ] Escape closes the field/overlay and then reader shortcuts work again.
- [ ] A unit test pins the default highlight values and the reset path.
- [ ] Manual script records the reset and the `f`-in-blend check.

## Comments

Implementation is `c2bce52`. Reset writes the reference palette and full
opacity through the existing settings save path, and a focused text edit blocks
bare reader shortcuts through `reader_keys_active`. Automated checks pass:
`cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo build`, and
`cargo build --release`. Manual script:
`.agents/docs/manual-settings-focus.md`. Awaiting the user's manual pass before
marking resolved.
