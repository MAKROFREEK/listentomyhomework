# Manual: highlight reset and text-field shortcut isolation

Ticket 70 adds **Reset to defaults** to **Settings > Highlights** and stops
reader shortcuts from firing while a text field owns the keyboard. This check
does not need the Kokoro model.

## Setup

```sh
cargo run
```

Fixture: `tests/fixtures/manual-reading.txt`.

## Reset to defaults

1. Open the fixture.
2. Open **Menu > Settings > Highlights**.
3. Change all three colours and set opacity to about 50%.
   - The preview and the persisted values change.
4. Click **Reset to defaults**.
   - Paragraph returns to `#cccccc`, word to `#a8bdde`, cursor to `#71a5f8`,
     opacity to 100%.
   - The preview updates without closing Settings.
5. Quit with `q`, relaunch `cargo run`, and reopen **Settings > Highlights**.
   - The four reset values are still shown.
6. Confirm playback, voice, speed, and keybind settings are unchanged.

## Text-field shortcut isolation

1. Open **Settings > Playback** and click the **Custom blend** field.
2. Type `f`.
   - The letter `f` appears in the field. The window stays windowed; fullscreen
     does not toggle.
3. Type `n`, `t`, `c`, `w`, `b`, `g`, `G`, `/`, `[`, `]`, `0`, and `$`.
   - Every character is inserted or remains unhandled by the reader. Paragraph
     navigation, theme toggle, Contents, word movement, search, chapter jumps,
     line jumps, and zoom do not fire.
4. Press Space.
   - A space is inserted. Playback does not start or stop.
5. Press Escape.
   - The field loses focus. Reader shortcuts work again: press `t` and the theme
     toggles.
6. Repeat steps 1-5 in the **Search** query field.

## Pass criteria

- Reset restores the four reference values and persists them immediately.
- Reset leaves all other settings untouched.
- Typing `f` in a text field inserts `f` and does not toggle fullscreen.
- Bare reader shortcuts do not fire while any text field has focus.
- Escape leaves the field and restores reader shortcuts.
- Enter still submits the voice-blend field.

## Result

Record the outcome here after running the check. Do not mark it passed without
the user's report.
