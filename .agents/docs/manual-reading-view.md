# Manual script: reading view and browse cursor

Fixture: `tests/fixtures/manual-reading.txt` (12 visual paragraphs).

Run the app from the repository root:

```
cargo run
```

## Steps

1. Open `tests/fixtures/manual-reading.txt` from Menu → Open.
   - The 12 paragraphs render in order.
   - The first paragraph has a thin outline (the browse cursor).
2. Press `j` three times.
   - The outline moves to paragraphs 2, 3, and 4.
   - No audio starts and the playbar Play button is not triggered.
3. Press `k` twice.
   - The outline moves to paragraph 2.
4. Press `g`.
   - The outline returns to paragraph 1 and the view scrolls to the top.
5. Press `G`.
   - The outline moves to paragraph 12 and the view scrolls to the bottom.
6. Press `Ctrl+d`.
   - The view scrolls down by roughly half the viewport height.
   - The browse cursor outline stays on paragraph 12.
7. Press `Ctrl+u`.
   - The view scrolls up by roughly half the viewport height.
8. Press `+` three times.
   - Text grows by one 0.1 zoom step per press (16 → 17.6 → 19.2 → 20.8 points).
9. Press `-` once.
   - Text shrinks one 10% step.
10. Press `0`.
    - Text returns to 16 points.
11. Hold `Ctrl` and scroll the wheel up, then down.
    - Text size follows the wheel and stays within 8–40 points.
    - The document does not scroll while `Ctrl` is held.
12. Press `t`.
    - The theme switches between dark and light.
13. Scroll with the wheel while `Ctrl` is not held.
    - The document scrolls.
    - The outline does not move and no playback starts.
14. Press `q`.
    - The app exits.

## Pass criteria

- Paragraph 3 renders as one visual paragraph despite three source lines.
- The browse cursor never moves because of wheel scrolling.
- No key in this script starts audio.
- Text size and theme changes are visible immediately.
