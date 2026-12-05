# Manual: bookmarks and restore

Ticket 53 adds `m` bookmarks, a bookmark list, and anchor resolution after a
document changes. This check does not need the Kokoro model.

## Setup

```sh
cargo run
```

Fixtures:

- `tests/fixtures/manual-reading.txt`
- `tests/fixtures/epub/rich.epub`
- `tests/fixtures/pdf/simple.pdf`

## Toggle and jump

1. Open `manual-reading.txt`.
2. Move the browse cursor with `j` and `w`.
3. Press `m`.
   - A bookmark is added at the current paragraph and word.
4. Open **Menu > Bookmarks**.
   - The row shows a snippet of the bookmarked text and the state `exact`.
5. Move to another paragraph.
6. Open the list and click the bookmark row.
   - The browse outline moves to the bookmarked paragraph and word.
7. Press `m` again at the same position.
   - The bookmark is removed from the list.

## Persistence

1. Add a bookmark in `rich.epub`.
2. Quit with `q` and relaunch `cargo run`.
3. Open `rich.epub` again and open **Menu > Bookmarks**.
   - The bookmark is still listed and jumps to the same block.

## Document changed

1. Add a bookmark near the end of a TXT fixture.
2. Insert a new paragraph at the top of the file in an editor and save it.
3. Reopen the file.
   - The bookmark row reports `rekeyed` when the paragraph text still matches,
     or `approximate` when the paragraph itself changed.
4. Jump to it.
   - The view lands on the resolved paragraph, and the row becomes `exact`.

## Missing file

1. Add a bookmark, quit, then move the source file to a new directory.
2. Relaunch and open the recent entry.
   - The re-link window appears.
3. Re-link to the moved file.
4. Open **Menu > Bookmarks**.
   - The bookmark is listed as `exact` and still jumps.

## PDF

1. Open `simple.pdf` and bookmark a word on a later page.
2. Quit and relaunch, then open the PDF and the bookmark.
   - The page is extracted and the view lands on the bookmarked word.

## Pass criteria

- `m` toggles a bookmark at the paragraph or word cursor.
- The bookmark list jumps to the anchor and shows exact/rekeyed/approximate/
  stale/unavailable states.
- Bookmarks survive relaunch and are keyed by document hash.
- A moved file keeps its bookmarks through the re-link flow.
- A stale or unavailable bookmark is visible but cannot be jumped to.
