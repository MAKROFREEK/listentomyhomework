# Manual: cursor follow and line keys

Ticket 66 makes `j`/`k` keep the browse outline visible and adds `0`/`$` line
edges. No model or audio device is needed.

## Setup

```sh
cargo run
```

Open a long document with paragraphs longer than the window, such as
`tests/fixtures/manual-reading.txt` or `tests/fixtures/perf/large-book.txt` if
present.

## Cursor follow

1. Press `j` repeatedly.
   - The browse outline moves down one paragraph at a time.
   - While the outline is visible, the viewport does not move.
   - When the outline leaves the frame, the view advances roughly one viewport
     page, and the outline appears near the top with context below.
2. Press `k` repeatedly.
   - The same rule applies upward; the outline lands near the bottom after the
     view jumps back.
3. Press `g` then `G` while audio is playing.
   - The view jumps to the absolute document top/bottom and stays there.
   - Playback continues, but spoken-word follow is released.
4. Move to a chapter with `[`/`]`.
   - The chapter target scrolls into view using the same rule.
   - Spoken-word follow is released.
5. Start playback from the middle of the document.
   - The outline moves onto the spoken paragraph and then onto each spoken word.
   - The viewport follows the spoken word.
6. Pause, then let a few seconds pass.
   - The outline stays parked on the last spoken word.
7. Press `j` while the paragraph highlight is elsewhere.
   - The viewport follows the browse outline.
   - The playback paragraph and word highlights stay on the spoken paragraph.
   - Spoken-word follow stays released until `z`.
8. Press `z`.
   - The view snaps back to the spoken word, the outline moves there, and
     following resumes as playback advances.
9. Scroll the wheel, then wait for playback to advance.
   - The view stays where you scrolled; `z` resumes follow.
10. Drag-select some text during playback.
    - Selection works and spoken-word follow is released until `z`.
11. Move the cursor at the first and last paragraph.
    - Pressing outward does not scroll or wrap.

## Line keys

1. Put the word cursor inside a wrapped paragraph with `w`.
2. Press `0`.
   - The word outline moves to the first word of the current visual row.
3. Press `$`.
   - The word outline moves to the last word of the same row.
4. Press `$` again.
   - The outline stays on the last word of that row and does not jump to the
     next wrapped row.
5. Press `0` again.
   - It returns to the first word of the same row.
6. Clear the word cursor with `Esc`, then move the paragraph cursor with `j`.
7. Press `0`/`$` without a word cursor.
   - `0` selects the first word of the paragraph's first row.
   - `$` selects the last word of that first row.

## Remapping

1. Open **Menu > Settings > Keybinds**.
2. Confirm the defaults:
   - Start of line: `0`
   - End of line: `$`
   - Reset zoom: `Ctrl+0`
3. Change **End of line** to another key.
   - The Keybinds row shows the new binding.
4. Reset all.
   - `0`, `$`, and `Ctrl+0` return.

## Pass criteria

- The viewport moves only after the outline leaves the frame, then advances
  about one page.
- Upward and downward placement are directional: top for down, bottom for up.
- While audio-follow is active, the viewport follows the spoken word and the
  browse outline tracks the spoken paragraph/word.
- Any manual reading action or wheel scroll releases audio-follow; `z` resumes
  it.
- `0`/`$` select the first/last word of the current visual row.
- The old bare-`0` reset-zoom binding does not remain after loading or reset.
- No animation or smooth scrolling is used.
