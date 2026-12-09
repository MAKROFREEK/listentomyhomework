# Manual: async player and file loading

Covers ticket 20. The player build and the EPUB parse run off the UI thread;
PDF full extraction is sliced across frames. Default tests use the injectable
loader seam, so this script is the real-model and real-audio check.

## Setup

Use a writable scratch library. Kokoro assets live under `<data dir>/models`;
copy a verified model tree there once, or download and verify it from
**Settings > Model** on first launch.

```sh
SCRATCH=/tmp/ltmh-async-loading
VERIFIED_KOKORO=/path/to/verified-kokoro   # directory containing models/
mkdir -p "$SCRATCH/models"
cp -a "$VERIFIED_KOKORO/models/." "$SCRATCH/models/"
LISTENTOMYHOMEWORK_DATA_DIR="$SCRATCH" cargo run --release
```

If `$SCRATCH/models` is empty, the Model tab opens; choose **Download** and wait
for verification before running the checks.

Fixtures:

- A large EPUB, for example `tests/fixtures/epub/rich.epub`.
- A long PDF such as the output of `scripts/make-pdf-perf-doc.sh`.
- Any TXT file for the synchronous control.

## First Play

1. Open a TXT or PDF and press `space`.
   - The play glyph is replaced by a spinner and the time label reads
     `Loading voice…`.
   - The window keeps painting; dragging the window or opening the menu works
     during the load.
   - When ready, audio starts at the paragraph or word captured at the click.
2. Press `space` again while the spinner is visible.
   - No second load starts and the target does not change.
3. Move the browse cursor with `j`/`k`, or click `Next`, during the load.
   - The cursor moves, but the load still starts at the original target.
4. Press `Play` after the first run.
   - Cached playback starts immediately; no spinner.
5. Click an uncached word or paragraph. If the first block takes longer than
   150 ms, the Play glyph becomes a spinner until audio starts. The time text
   stays. Retargeting with another click or `Enter` keeps the spinner running.

## Cancellation

1. Start a cold Play, then open another document from Recents while the spinner
   runs.
   - The pending player is discarded; the new document does not auto-play.
2. Quit during the spinner.
   - The app exits without waiting for the model load.

## Failure and retry

1. Quit. In the scratch app data, back up one file under `models/` and replace
   its contents with corrupt bytes (for example `printf 'x' > <asset>`).
2. Relaunch, open a document, and press `space`.
   - The presence check passes and the background load fails verification.
   - The inline error names the failure; the playbar returns to Play; no
     spinner remains.
3. Restore the backed-up asset and press `space` again.
   - The load retries and playback starts.

## EPUB open

1. Open the large EPUB while another document is visible.
   - The old book stays visible under a dimmed overlay with a centred spinner
     and `Loading document…`.
   - Reading clicks, scrolling, transport keys, and the volume slider are
     inactive during the load. The menu, Settings, and opening another document
     still work.
2. Open another EPUB while the first is loading.
   - The latest open wins; only the second document appears.
3. Corrupt the EPUB file and open it.
   - The overlay disappears, the old book remains usable, and an inline error
     names the parse failure.
4. Report a parse failure while an old player was audible.
   - The old player stays paused; resume it manually.

## PDF full extraction

1. Open the long PDF and press `space` before scrolling to the end.
   - A dimmed overlay shows a centred spinner and `Loading pages…`.
   - The spinner animates; scrolling and transport are inactive.
   - Once extraction completes, the overlay disappears and the playbar shows
     `Loading voice…`.
2. Repeat using **Menu > Reading > Search** on an unextracted PDF.
   - The same overlay appears, then the Search window opens with every
     paragraph.
3. On a fresh, unextracted long PDF, add a bookmark with `m`, then reopen the
   PDF to reset its extraction state. Open **Menu > Reading > Bookmarks**
   before scrolling to the end.
   - The overlay appears, then bookmark resolutions fill in.
4. Start a Play extraction, then use **Menu > Reading > Search** before it
   completes.
   - The newer Search action replaces the pending Play; playback does not start
     after extraction.
5. Open another document mid-extraction.
   - Extraction stops; the new document shows no overlay.

## Pass criteria

- First Play never blocks the UI; the spinner animates during player
  construction.
- Playback starts at the captured paragraph and word.
- Duplicate Play/Pause does not start a second load or retarget it.
- Opening another document discards the pending player and does not auto-play.
- A load failure shows an inline error and the next Play retries.
- EPUB open and PDF full extraction show the centred spinner and keep the UI
  responsive.
- A pending PDF Play, Search, or bookmark action resumes exactly once.
- No file-loading progress bar appears; the model download bar is unchanged.
