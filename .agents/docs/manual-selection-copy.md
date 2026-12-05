# Manual: drag selection and copy

Ticket 51 adds drag selection and `Ctrl+C` in TXT, Markdown, EPUB, and PDF.
This check does not need the Kokoro model.

## Setup

```sh
cargo run
```

Fixtures:

- `tests/fixtures/manual-reading.txt`
- `tests/fixtures/chapters/headings.md`
- `tests/fixtures/epub/rich.epub`
- `tests/fixtures/pdf/simple.pdf`

## TXT and Markdown

1. Open `manual-reading.txt`.
2. Drag from the middle of one word to the middle of a later word in the same
   paragraph.
   - The drag is painted as a text selection.
3. Press `Ctrl+C`.
4. Open **Menu > Settings > Playback** and click the custom-blend field, then
   press `Ctrl+V`.
   - The selected text is pasted exactly, without the surrounding paragraph.
5. Drag across two paragraphs and copy again.
   - The two paragraphs are separated by a blank line in the pasted text.
6. Press `Esc`.
   - The selection clears. Playback and the browse cursor behave as before.
7. Start playback with `space`, then drag a selection while audio plays.
   - Audio continues and the playback highlights keep moving.
8. Repeat steps 2–3 in `headings.md` across a heading and a body paragraph.

## EPUB

1. Open `rich.epub`.
2. Drag inside a paragraph, a heading, a quote, and a list item. Copy each.
   - The pasted text matches the visible text.
3. Drag from a paragraph into the next block and copy.
   - The blocks are separated by a blank line.

## PDF

1. Open `simple.pdf` (install PDFium first if the reader asks).
2. Drag across a line of text and copy it.
   - The copied text follows the visual line order.
3. Drag across a word that wraps to the next line.
   - Both parts of the word are selected and copied once.
4. Drag across a paragraph break and copy.
   - Line breaks and hyphens follow the PDF reader's copy order.
5. Press `Esc`.
   - The selection clears.

## Pass criteria

- Drag selection works in TXT, Markdown, EPUB, and PDF.
- `Ctrl+C` copies exactly the selected characters.
- Selection never pauses, seeks, or restarts playback.
- `Esc` clears the selection without stopping audio.
- PDF selection uses character boxes, not whole lines or pages.
