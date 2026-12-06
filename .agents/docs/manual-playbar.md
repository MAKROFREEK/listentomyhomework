# Manual: playbar paragraph navigation

Use this script to check the playbar previous, next, play/pause, and seek
controls. It needs a document with at least three visual paragraphs and the
Kokoro assets from ticket 23.

1. Open the document. The bottom playbar shows previous, play/pause, next, the
   seek track, elapsed/total time, and the volume slider. The bar does not cover
   the reading area and has no voice control.
2. Press `Play`. Audio starts at the browse cursor. The button changes to
   `Pause` and the spoken paragraph is highlighted.
3. Click `Next`. Playback stops mid-paragraph and starts the next visual
   paragraph from its first spoken block. The paragraph highlight moves to that
   paragraph.
4. Click `Next` again. Playback advances one paragraph, not one TTS block.
5. Click `Prev`. Playback returns to the start of the previous visual paragraph.
6. Click `Pause`. Audio pauses. The button changes to `Play`.
7. Click `Play`. Playback starts from the browse cursor, as with `space`.
8. Click `Next` while paused. Playback starts at the next paragraph and the
   button reads `Pause`.
9. Move the browse cursor with `j`/`k` without playing, then click `Prev` or
   `Next`. With no active playback, the button moves relative to the browse
   cursor and starts that paragraph.
10. Repeat `Prev` at the first paragraph and `Next` at the last paragraph. The
    button is a no-op; it does not wrap or restart the same paragraph.
11. Open Settings > Playback and choose another voice. Playback continues on the
    new voice at the spoken word.
