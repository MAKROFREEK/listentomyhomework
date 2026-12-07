# Manual: in-document search

Ticket 69 replaces the floating Search window with a fixed bottom-left strip.
This check does not need the Kokoro model.

## Setup

```sh
cargo run
```

Fixtures:

- `tests/fixtures/chapters/headings.md`
- `tests/fixtures/epub/multi.epub`
- `tests/fixtures/pdf/simple.pdf`

## TXT and Markdown

1. Open `headings.md`.
2. Press `/`.
   - The search strip opens at the bottom-left, above the transport bar, with
     the query field focused.
3. Type `two`.
   - Every match is highlighted in the document.
   - The strip reports the match count.
4. Press `Enter` or click **Next**.
   - The active match is painted more strongly and the view centres it vertically.
5. Click **Previous**.
   - The active match moves backward and the view centres it again.
6. Put two matches in the same paragraph (for example search `two` in a
   paragraph that uses it twice), then press **Next**.
   - The second match is centred, even though the paragraph was already visible.
7. Scroll away with the wheel, then press `n` or `N`.
   - The view still jumps to the match. Auto-follow stays suspended.
8. Start playback, then navigate to a match.
   - Playback highlights keep advancing but do not pull the view off the match.
9. Click the strip close button or press `Esc`.
   - The strip closes; highlights stay visible.
10. Press `n` and `N`.
    - `n` moves to the next match; `N` moves to the previous match.
    - The view centres each active match.
11. Search for text that is not present.
    - The count reads `0 matches`; no highlights are painted.
12. Open the Contents sidebar (`c`) on a long outline and move through chapters
    with `[`/`]` or playback.
    - The active chapter row scrolls into view inside the sidebar.
13. Press `Z` while playing.
    - The spoken word is centred, not the paragraph or the PDF page.
14. Press `Z` while paused, then move the word cursor with `w`/`b`.
    - Each `Z` centres the word under the browse cursor. With no word cursor,
      the paragraph is centred.

## EPUB

1. Open `multi.epub`.
2. Search for a word that appears in two chapters.
3. Use `n`/`N` while the strip is closed.
   - The view moves between chapters as needed and centres the match word.

## PDF

1. Open `simple.pdf`.
2. Search for a word on a later page.
   - The reader extracts the pages it needs before searching.
   - The PDF page counter stays visible in the transport bar.
3. Use **Next** and **Previous**.
   - The view scrolls to the match's page and centres the highlighted word,
     not the whole page.

## Notes

- While the search strip is open, typing goes into the query field and normal
  reading shortcuts are suspended. Press `Esc`, close the strip, or click
  outside the field to use `n`/`N` again.
- The strip overlays the lower-left page-card area and does not move the card.
- Search covers the open document only; no library-wide index is built.

## Pass criteria

- `/` opens the bottom-left strip, focused and ready to type.
- Matches are highlighted; the active match is distinct.
- `n`/`N` move forward and backward and wrap at the ends.
- The view scrolls to the active match in TXT, Markdown, EPUB, and PDF.
- No library-wide search index exists.
