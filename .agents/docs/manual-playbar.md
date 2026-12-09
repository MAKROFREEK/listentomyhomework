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
12. Start a cold playback (fresh process or model not yet loaded). The play
    glyph becomes a spinner and the time label reads `Loading voice…`. The
    window keeps painting. When the player is ready, audio starts at the target
    captured when the playbar was clicked. `Play`, `space`, and `Pause` are
    ignored until then; `Next`/`Prev` move the browse cursor without retargeting
    the pending start.
13. Restart the app to drop the loaded player, then start a cold playback and
    open another document. The pending player is discarded and the new document
    does not auto-play.
14. In the newly opened document, start playback once so the player is loaded,
    then click a word or paragraph whose audio is not cached. If the first block
    takes longer than 150 ms, the Play glyph becomes a spinner until audio
    starts; the elapsed/total time stays visible. `Play` and `space` are
    ignored while that spinner is visible. Clicking another word, pressing
    `Enter`, or using `Next`/`Prev` retargets playback and keeps the spinner
    running until the newest start produces audio.
