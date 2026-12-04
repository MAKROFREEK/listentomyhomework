# Manual: playback paragraph and word highlights

Fixtures: `tests/fixtures/manual-reading.txt`. This check needs the Kokoro
assets and a working audio output device, so it is not part of `cargo test`.

Run the app from the repository root:

```
cargo run
```

## Steps

1. If the model window appears, choose Download and wait for the assets to
   verify.
2. Open `tests/fixtures/manual-reading.txt` from Menu → Open.
3. Press `j` twice.
   - The browse cursor outline is on paragraph 3 (the wrapped paragraph).
4. Click Play in the playbar.
   - The first run loads the model; audio starts after synthesis.
   - A light blue paragraph highlight covers paragraph 3.
   - A darker blue word highlight moves word by word in time with the audio.
   - The thin browse cursor outline stays on paragraph 3 and does not follow the
     spoken word.
5. Press `j` while the paragraph plays.
   - The thin browse cursor outline moves to paragraph 4.
   - The paragraph and word highlights stay on paragraph 3.
   - Audio does not change.
6. Scroll the view away with the wheel, then press `z`.
   - The view snaps back so the spoken word is near the centre.
   - Audio is not restarted or interrupted.
7. Let the paragraph finish.
   - Playback continues into paragraph 4 without a pause.
   - The paragraph highlight moves to paragraph 4 and the word highlight to its
     first spoken word.
8. Press `space` to pause, then click Play.
   - Playback restarts from the browse cursor target (still paragraph 4 if the
     cursor has not moved).

## Pass criteria

- The paragraph highlight marks the whole visual paragraph being spoken,
  including wrapped lines.
- The word highlight tracks the audio timing without drifting.
- The browse cursor outline and the playback highlights move independently.
- `z` scrolls the spoken word into view without touching playback.
- Playback continues across paragraph boundaries and the paragraph highlight
  follows the spoken paragraph.
