# Manual: EPUB read-aloud slice

Ticket 49 opens a multi-chapter EPUB, speaks the active paragraph, paints
paragraph and word highlights over the EPUB text, and seeks on a click. This
check needs the Kokoro assets and a working audio output device, so it is not
part of `cargo test`.

## Setup

Use a release build. Debug builds load the model synchronously on the first
Play and can freeze long enough for the window to close.

```sh
cargo build --release
./target/release/listentomyhomework
```

If the **Kokoro model and voices** window opens, choose **Download** and wait
for the assets to verify. Then open
`tests/fixtures/epub/multi.epub` from **Menu > Open**.

## Steps

1. **Spine order:** the reading view shows
   `Chapter One`, `First chapter text.`, `Chapter Two`, `Second chapter text.`,
   `Chapter Three`, `Third chapter text.` in that order.
2. **Start from the cursor:** press `j` three times so the browse outline is on
   `Second chapter text.`, then press `space`.
   - The first run loads the model first.
   - Audio starts at `Second chapter text.`, not at the first paragraph.
3. **Paragraph highlight:** a light blue paragraph highlight covers the spoken
   paragraph's text column. It follows the block, not the window width.
4. **Word highlight:** a darker blue word highlight moves word by word in time
   with the audio. The paragraph highlight stays over the whole block.
5. **Chapter boundary:** let the paragraph finish.
   - Playback continues into `Chapter Three`.
   - The paragraph highlight moves to `Chapter Three` and the word highlight to
     its first spoken word without a pause.
6. **Click a paragraph:** while playing, click inside `First chapter text.`.
   - Playback restarts at that paragraph, even though it is in an earlier
     chapter.
   - Both highlights land on the clicked block.
7. **Click a word:** while that paragraph plays, click `chapter`.
   - Playback restarts from that word.
   - The word highlight starts on `chapter`, not at the paragraph start.
8. **Playbar paragraph moves:** press the playbar **Prev** and **Next** buttons.
   - Each moves one spoken paragraph and restarts at that paragraph's first
     block.
   - The paragraph highlight follows the restart.
9. **Snap:** scroll the view away with the wheel, then press `z`.
   - The view snaps back so the spoken paragraph is near the centre.
   - Audio is not restarted or interrupted.
10. **Pause and resume:** press `space` to pause, then press `space` again.
    - Pause stops the audio and leaves both highlights in place.
    - Resume restarts from the browse cursor target, as in ticket 28.
11. **Inline spans and hard breaks:** open `tests/fixtures/epub/rich.epub` from
    **Menu > Open** and play the paragraph containing bold, italic,
    monospaced, and linked text.
    - Highlights cover only the words, not the surrounding style runs.
    - Play the paragraph with `One sentence.<br/>A hard line break follows.`
      and confirm the word highlight crosses the visual line break at the
      replaced space.
12. **No speech on images and rules:** in `rich.epub`, scroll past the image
    placeholders and the horizontal rule and play the paragraphs on either side.
    - Images and rules never receive a paragraph highlight and never start
      playback when clicked.
    - Playback skips them and continues to the next speech paragraph.

## Pass criteria

- Play starts at the browse cursor paragraph, including a paragraph in a later
  chapter.
- Paragraph and word highlights align with EPUB text and styled inline runs.
- Playback crosses chapter boundaries and keeps the highlights in sync.
- Clicking a paragraph or word restarts playback at that target.
- Image and rule blocks never speak.
- `z` snaps to the spoken paragraph without changing playback.

## Automated coverage

```sh
cargo test --lib epub
```

The unit tests pin one aligned display block per speech paragraph, identical
word-range offsets for display and speech text, and a playback schedule that
covers every EPUB paragraph.
