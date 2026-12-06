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
   - The active match is painted more strongly and the view scrolls to it.
5. Click **Previous**.
   - The active match moves backward and the view follows.
6. Click the strip close button or press `Esc`.
   - The strip closes; highlights stay visible.
7. Press `n` and `N`.
   - `n` moves to the next match; `N` moves to the previous match.
   - The view scrolls to each active match.
8. Search for text that is not present.
   - The count reads `0 matches`; no highlights are painted.

## EPUB

1. Open `multi.epub`.
2. Search for a word that appears in two chapters.
3. Use `n`/`N` while the strip is closed.
   - The view moves between chapters as needed.

## PDF

1. Open `simple.pdf`.
2. Search for a word on a later page.
   - The reader extracts the pages it needs before searching.
   - The PDF page counter stays visible in the transport bar.
3. Use **Next** and **Previous**.
   - The view scrolls to the match's page and highlights the exact characters.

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
