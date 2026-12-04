# Manual: chapter navigation and TOC overlay

Ticket 50 adds `[`/`]` chapter jumps, a Contents overlay, and the same
chapter moves in the Menu. This check does not need the Kokoro model.

## Setup

```sh
cargo run
```

Fixtures:

- `tests/fixtures/epub/multi.epub` — nested TOC over three spine chapters.
- `tests/fixtures/pdf/outline.pdf` — three pages with a nested outline.
- `tests/fixtures/chapters/headings.md` — ATX and setext headings.
- `tests/fixtures/chapters/plain.txt` — TXT chapter labels.
- `tests/fixtures/manual-reading.txt` — no chapters.

## EPUB

1. Open `multi.epub` from **Menu > Open**.
2. Press `]`.
   - The browse outline moves to `Chapter Two`.
   - The view scrolls to that paragraph.
3. Press `]` again.
   - It moves to `Chapter Three`; playback is not started.
4. Press `[`.
   - It returns to `Chapter Two`.
5. Press `[` again.
   - It returns to `Chapter One`.
6. Press `[` once more.
   - Nothing moves. Chapter navigation does not wrap.
7. Open **Menu > Contents**.
   - `Chapter One` and `Chapter Two` are top-level.
   - `Chapter Three` is indented one level under `Chapter Two`.
8. Select `Chapter Three`.
   - The overlay closes and the browse outline moves to `Chapter Three`.
9. Open the Menu and use **Next chapter** / **Previous chapter**.
   - They move exactly like `]` and `[`.

## PDF

1. Open `outline.pdf` from **Menu > Open**.
2. Confirm the page cards show `Opening page.`, `Middle page.`, and
   `Closing page.` as you scroll.
3. Press `]`.
   - The view moves to the middle page.
4. Press `]` again.
   - The view moves to the closing page and extracts it on demand.
5. Press `[` twice.
   - The view returns through the middle page to the opening page.
6. Open **Menu > Contents**.
   - `Opening` and `Closing` are top-level.
   - `Section One` is indented under `Opening` and targets the middle page.
7. Select `Section One`.
   - The overlay closes and the view jumps to the middle page.
8. Open a PDF without an outline, for example `simple.pdf`.
   - **Menu > Contents** shows `No chapters in this document.`
   - `[` and `]` do nothing.
   - **Previous chapter** and **Next chapter** are disabled.

## Markdown

1. Open `headings.md`.
2. Press `]`.
   - It moves to `## Two ##`.
3. Press `]` again.
   - It moves to `Setext Three`.
4. Open **Menu > Contents**.
   - The rows read `One`, `Two`, `Setext Three`; the heading markers `#` are
     not part of the titles.
   - `Two` and `Setext Three` are indented one level.
5. Select `One` and confirm the view returns to the first heading.

## TXT

1. Open `plain.txt`.
2. Press `]` twice.
   - It moves to `CHAPTER II`, then `Chapter Three`.
3. Press `[`.
   - It returns to `CHAPTER II`.
4. Open **Menu > Contents** and confirm all three chapter labels are listed at
   the same level.
5. Open `manual-reading.txt`.
   - **Menu > Contents** shows `No chapters in this document.`
   - `[` and `]` do nothing.

## Pass criteria

- `[` and `]` move to the nearest chapter before and after the current browse
  or spoken position.
- Chapter navigation stops at the first and last chapter and never wraps.
- The Contents overlay lists nested rows with indentation and jumps on
  selection.
- The Menu exposes previous chapter, next chapter, and Contents.
- EPUB, PDF outline, Markdown headings, and TXT labels all produce chapters.
- PDF chapter jumps extract only the pages they need.
- Documents without chapters leave the reader usable and show the no-chapters
  message.
