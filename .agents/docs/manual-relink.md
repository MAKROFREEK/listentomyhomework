# Manual: file-move detection and re-link

Ticket 58 adds missing-file detection and a content-hash-checked re-link flow.
This check does not need the Kokoro model.

## Setup

```sh
cargo run
```

1. Copy `tests/fixtures/manual-reading.txt` to `/tmp/ltmh-relink/book.txt`.
2. Open that copy once so it appears in Recents.
3. Place the cursor on a paragraph and press `m` to add a bookmark.
4. Quit the app.

## Missing path

1. Move the file to `/tmp/ltmh-relink/moved/book.txt`.
2. Relaunch `cargo run`.
3. Open **Menu > Recents**.
   - The entry is labelled `(missing)`.
4. Click the missing entry.
   - The re-link window opens and names the old path.
   - The app does not crash or open an empty document.
5. Click **Choose replacement…** and select a different TXT file.
   - The window reports that the content hash does not match.
   - The entry is not re-linked.
6. Choose the moved `book.txt`.
   - The window closes, the document opens, and the notice reads
     `Document re-linked.`
7. Open **Menu > Recents**.
   - The entry shows the new path without `(missing)`.

## Bookmarks and recents

1. Open **Menu > Bookmarks**.
   - The bookmark added before the move is still present and resolves exactly.
2. Quit and relaunch.
   - The re-linked path is used from Recents.

## Pass criteria

- A missing path is detected without a crash.
- The user can choose a replacement file.
- The replacement is verified by content hash; a mismatch is refused.
- Recents and bookmarks retain the same document row after re-link.
