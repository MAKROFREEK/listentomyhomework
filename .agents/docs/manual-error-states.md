# Manual: empty and error states

Ticket 59 audits the empty and error states defined by the desires document.
Each state must show a clear message and a next action, and none may panic.

## Setup

Use a scratch app-data directory so the first checks do not touch the real
library:

```sh
LISTENTOMYHOMEWORK_DATA_DIR=/tmp/ltmh-error-states cargo run
```

Fixtures:

- `tests/fixtures/pdf/scanned.pdf`
- `tests/fixtures/pdf/mixed.pdf`
- `tests/fixtures/manual-reading.txt`

## Empty library

1. Launch with the scratch directory above.
   - The reading area shows `Open a document to begin.`
   - **Menu > Recents** shows `No recent documents.`
2. Open a fixture.
   - The document appears and the recents list populates.

## Missing model

1. Quit and remove `/tmp/ltmh-error-states/models`.
2. Relaunch.
   - Settings opens on the Model tab.
   - The model status and download action are visible.
3. Press `space`.
   - A clear message asks you to download the Kokoro model and voices before
     playing; the app does not panic.

## No PDF text

1. Open `scanned.pdf`.
   - Above the page cards the app shows `No text found` and explains that
     scanned pages are not OCR'd in v1.
   - The scanned page still renders with `No text on this page`.
2. Open `mixed.pdf`.
   - Text pages stay readable and speakable; the scanned page keeps its image
     and placeholder label.

## Missing file

1. Open `manual-reading.txt` once, then quit and move its source file.
2. Relaunch and click the `(missing)` recent.
   - The re-link window appears with the old path.
   - The app stays usable.

## Corrupt cache

1. Open `manual-reading.txt` once, then quit.
2. Corrupt one file under `/tmp/ltmh-error-states/cache/parsed/` with
   `printf '\xff' > <file>`.
3. Relaunch and open the same document.
   - The text is parsed from the source again; no error or panic.
4. Corrupt one `.flac` file under `cache/audio/` and play that paragraph.
   - The block is synthesized again; the old entry is discarded.

## Unreadable text layer

1. Open a PDF whose text layer is damaged if one is available.
   - The error names the page and says the text layer is unreadable and to try
     another copy.
2. The document does not narrate mojibake.

## Load failure

1. Quit. Back up one file under `/tmp/ltmh-error-states/models/` and replace
   its contents with corrupt bytes (for example `printf 'x' > <asset>`).
2. Relaunch, open a document, and press `space`.
   - The presence check passes and the background load fails verification.
   - The inline error names the failure; the playbar returns to Play.
3. Restore the backed-up file and press `space` again.
   - The load retries; the stale error clears when the retry starts.
4. Open a corrupt EPUB.
   - The dimmed overlay disappears, the old book remains usable, and the error
     is shown inline.

## Pass criteria

- Empty library, missing model, no PDF text, missing file, corrupt parsed
  cache, corrupt audio cache, and unreadable text layer all have a message.
- Each state offers a next action: open, download, re-link, retry, or open
  another document.
- No state falls through to a panic.
