# 67: bug squashing

Type: task

**What to build:** Fix the reported reading, recents, window, voice-blend, and
Markdown speech bugs before cross-platform work starts.

**Blocked by:** None

**Status:** resolved

- [x] Word-by-word movement continues into the next or previous sentence.
- [x] Recents opens as a dropdown, not a separate window.
- [x] Settings is one window with left-side Keybinds and Help tabs; windows no
      longer overlap.
- [x] The custom voice-blend text box focuses and accepts typing on the first
      click.
- [x] Markdown bold/italic/code formatting is spoken as words, not spelled out.

## Problem

These are user-observed defects. They block the cross-platform and packaging
work in tickets 62 and 63 until they are resolved.

## Word-by-word flow

Moving word by word currently stops at the paragraph boundary. After the last
word of a sentence, the next word move should continue into the next sentence;
from the first word, the previous word move should continue into the previous
sentence. This is one continuous document flow, not a wrap and not a no-op.

Acceptance:

- `w` from the last word of a paragraph lands on the first word of the next one.
- `b` from the first word of a paragraph lands on the last word of the previous
  one.
- The document's first and last words remain no-ops at the true edges.
- The browse viewport follows the cursor across the boundary (ticket 66).
- TXT, Markdown, EPUB, and text PDF keeps the same behaviour.

## Recents dropdown

The Recents entry opens a separate egui window. It should open as a dropdown or
popup from the menu item instead.

Acceptance:

- Menu > Recents shows a popup list anchored to the menu.
- Selecting an item opens the document and closes the popup.
- Clicking outside or pressing Escape closes the popup without changing the
  document.
- Missing files still show the normal error state.
- The empty state is still clear when there are no recents.

## Window overlap and Settings tabs

Contents, Keybindings, and Settings can all be open at once and overlap. Replace
the separate Keybindings and Help windows with one Settings window.

Acceptance:

- Settings opens one window with tabs down the left side: **Keybinds** and
  **Help**.
- Menu > Keybindings opens Settings on the Keybinds tab.
- Menu > Help and `Shift+?` open Settings on the Help tab.
- Capture, conflict, reset, persistence, and the help rows keep working from the
  tabs.
- Only one secondary window is open at a time; opening Contents closes Settings
  and the other way around.
- Closing Settings while capturing still clears capture.

## Voice blend focus

After the voice menu is open, clicking the custom-blend text box only accepts
typing when the pointer is held down for a while; a normal click closes it. The
first click must focus the field and keep it open.

Acceptance:

- One click on the custom-blend box places the caret and the popup stays open.
- Typing starts immediately; no hold, double click, or second click is needed.
- Clicking elsewhere in the voice menu does not steal focus or close it.
- Applying a valid blend still updates the voice and cache key.

## Markdown formatting speech

Markdown inline formatting is reaching G2P. A word wrapped like
`**example highlight**` is spelled out instead of spoken. Ticket 65 owns the
inline-parsing fix; this ticket records the user-visible symptom and must not
close until that fix lands.

Acceptance:

- Bold, italic, inline code, and links speak their visible text.
- The spoken words match the highlighted words in the reading view.
- The Markdown source map keeps click-to-play and word highlights aligned.

## Comments

Reported by the user on 2026-12-04. Keep this ahead of tickets 62 and 63.

Implementation is in place in `505d247`. Word movement now steps through the
whole paragraph stream, skips empty paragraphs, and stays put only at the true
document edges.
Recents is a nested menu instead of an `egui::Window`. Keybindings and Help are
left-side tabs in the single Settings window; Contents and Settings close each
other, and closing Settings clears capture. The voice menu uses an
outside-click popup so the custom-blend field keeps focus and accepts typing on
the first click.

The Markdown item uses the ticket 65 parser work: `pulldown-cmark` now removes
inline markup before both the reading view and TTS see the text, so speech and
word highlights share the visible words. Ticket 65's optional visual heading
weight and list chrome remain separate.

Automated checks pass: `cargo test`, `cargo clippy --all-targets -- -D
warnings`, and `cargo build`. The manual script is
`.agents/docs/manual-bug-squashing.md`; it is waiting for the user's run.

Manual check passed on 2026-12-05: word flow across paragraphs, the Recents
menu, Settings tabs and window overlap, one-click voice-blend focus, and
Markdown speech all worked. Ticket resolved in `505d247`; tickets 62 and 63 are
unblocked.
