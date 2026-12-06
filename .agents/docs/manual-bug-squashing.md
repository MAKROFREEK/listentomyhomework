# Manual: bug squashing

Ticket 67 fixes word flow, Recents, the Settings window, voice-blend focus, and
Markdown speech. The Markdown renderer now removes inline markup before the
reading view and TTS see the text.

## Setup

```sh
cargo build --release
cargo run --release
```

Open `tests/fixtures/chapters/rich.md` for the Markdown check. A document with
several short paragraphs is best for the word-flow check.

## Word-by-word flow

1. Put the cursor on the last word of a paragraph and press `w`.
   - The cursor lands on the first word of the next paragraph.
   - The viewport follows across the boundary.
2. Put the cursor on the first word of a paragraph and press `b`.
   - The cursor lands on the last word of the previous paragraph.
   - The viewport follows back across the boundary.
3. Press `b` on the first word of the document.
   - Nothing moves.
4. Press `w` on the last word of the document.
   - Nothing moves.
5. Repeat in a Markdown file, an EPUB, and a text PDF.
   - The same boundary behaviour holds.

## Recents dropdown

1. Open **Menu > Recents**.
   - A list opens attached to the menu; no separate window appears.
2. Select a document.
   - It opens and the menu closes.
3. Reopen **Menu > Recents**, then click outside or press `Escape`.
   - The menu closes and the open document does not change.
4. With no recents, **Menu > Recents** still shows `No recent documents.`
5. Put a missing path in the recents list and select it.
   - The normal read-error line appears.

## Settings tabs and window overlap

1. Open **Menu > Settings** and choose the **Keybinds** tab.
   - One **Settings** window opens on the Keybinds tab.
2. Capture a key, reset one binding, and reset all.
   - Behaviour and persistence match `manual-keybinds.md`.
3. Press `Shift+?`.
   - Settings opens on the **Help** tab with the short usage guide.
4. Open **Menu > Reading > Contents**.
   - Settings closes and the Contents window opens.
5. Open **Menu > Settings** while Contents is open.
   - Contents closes and Settings opens.
6. Start key capture, then close Settings with the window close button.
   - The next key press is not captured and normal shortcuts work.

## Voice-blend focus

1. Open **Menu > Settings** and choose the **Playback** tab.
2. Click the **Custom blend** text box once.
   - The caret appears and typing starts immediately.
3. Type `af_heart(0.5)+am_onyx(0.5)` and press **Apply blend**.
   - The `Active:` line shows the blend and playback uses it.
4. Click elsewhere in the Settings window, then click the text box again.
   - The caret returns and typing still works.

## Markdown display and speech

1. Open `tests/fixtures/chapters/rich.md`.
   - `**bold**`, `*italic*`, and `` `code` `` display without their markers.
   - `[link](https://example.com)` displays as `link`, never the URL.
   - `snake_case_name` stays one word.
   - escaped `\*literal asterisks\*` keeps the asterisks.
   - the unclosed `**unfinished` stays literal.
2. Navigate chapters with `[` and `]`.
   - `Title`, `Setext Heading`, and `Final` still appear in Contents.
3. Start playback and listen to the first paragraphs.
   - Bold, italic, inline code, and links speak their visible words.
   - No asterisk or backtick is spelled.
4. Click a word while playing.
   - The paragraph and word highlights match the visible word under the click.

## Pass criteria

- Word movement crosses paragraph boundaries in every text format.
- Recents is an anchored menu, not a floating window.
- One Settings window owns Keybinds and Help; Contents and Settings never
  overlap.
- One click focuses the custom-blend box and typing starts immediately.
- Markdown speech and highlights use the visible, marker-free words.
