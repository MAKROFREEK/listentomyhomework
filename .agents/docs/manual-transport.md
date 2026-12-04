# Manual: transport keys and mouse seek

Fixture: `tests/fixtures/manual-reading.txt`. This check needs the Kokoro
assets and a working audio output device, so it is not part of `cargo test`.

Run the app from the repository root:

```
cargo run
```

## Steps

1. Open `tests/fixtures/manual-reading.txt` from Menu → Open.
2. Press `j` once to put the browse cursor on paragraph 2, then click Play.
   - Audio starts at the first word of paragraph 2.
3. Press `space` while it plays.
   - Audio pauses and the playback word highlight stops moving.
4. Press `space` again.
   - Playback starts from the browse cursor target, which is the first word of
     paragraph 2.
5. Press `w` three times, then `Enter`.
   - The browse cursor moves to the third word of paragraph 2.
   - Playback restarts from that word, not from the paragraph start.
6. While paragraph 2 plays, click a word in paragraph 4.
   - Playback stops the old audio and starts paragraph 4 at the clicked word.
   - The browse cursor moves to paragraph 4 with its word-level outline on that
     word.
7. Click on the whitespace at the end of paragraph 5.
   - Playback starts paragraph 5 from its first word.
8. Press `l` a few times.
   - Playback jumps forward ten seconds per press and stops at the end of the
     queued audio.
9. Press `h` once.
   - Playback jumps back ten seconds and resumes there.
10. Press `Esc`.
    - The browse cursor and its word-level outline disappear.
    - Audio keeps playing and the playback highlights keep moving.
11. Hover over a word without clicking.
    - A faint outline appears around the word.
    - Playback does not change.
12. Let playback run into the next paragraph without pressing anything.
    - The paragraph highlight moves to the next paragraph and audio continues.
13. Press `q`.

## Pass criteria

- `space` pauses; pressing it again starts from the browse cursor, per the
  transport semantics.
- `Enter` always restarts from the browse cursor, including a word target.
- Clicking a word or a paragraph starts playback at that target; hover never
  does.
- `h` and `l` move ten seconds and clamp to the currently queued audio.
- `Esc` clears only the browse cursor; playback is untouched.
- The word highlight follows the seeked position after every transport action.

## Limits

- Seek is clamped to the audio that is already queued. A seek cancels
  generation past the new target and rebuilds the queue from that block.
- Prefetch keeps six blocks generating and two decoded ahead; the prefetch
  window is covered by unit tests rather than this manual script.
