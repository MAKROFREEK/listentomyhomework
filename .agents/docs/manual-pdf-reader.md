# Manual: PDF reader slice

Ticket 44 opens a text PDF, renders its extracted text on page cards, speaks
each visual paragraph, paints paragraph and word highlights over the PDF
character boxes, and seeks on a click.

## Check the code

```
cargo test --lib pdf_reader
cargo test --lib pdf_text
cargo test --lib pdf_layout
```

No PDFium library is needed for those tests. The PDFium fixture tests still
skip when no library is installed:

```
cargo test --test pdf_engine
```

## Open and render

1. Run `cargo run`.
2. Menu → Open → `tests/fixtures/pdf/two-column.pdf`.
3. Confirm the page card shows the text in column order, with the left column
   read before the right column.
4. Scroll with the wheel and `Ctrl+D`/`Ctrl+U`. Scroll and zoom with `+`, `-`,
   and `0`. The page stays inside a continuous vertical scroll.
5. Switch documents to a TXT file. The reader returns to the paragraph reading
   view, not page cards.

## Speak and highlight

1. Press `j`/`k` to move the browse cursor. Each paragraph gets a distinct
   outline over its PDF lines.
2. Press `space`. The paragraph highlight follows the spoken paragraph and the
   word highlight covers the spoken word's PDF character boxes.
3. Press `w`/`b` to move by word. The browse word outline sits on the word.
4. Press `z` to snap the view back to the spoken paragraph after scrolling
   away.
5. While playing, click a word in PDF text. Playback restarts from that word.
   Click a paragraph's whitespace. Playback restarts from that paragraph.

## 100 MB fixture

Generate a deterministic synthetic PDF with ordinary text pages and a large
opaque padding object:

```
scripts/make-pdf-perf-doc.sh /tmp/ltmh-pdf-100mb.pdf
```

Open the fixture and record:

- Time from Open to the first page card visible.
- That the first page text is readable.
- That scrolling remains responsive.
- That `space` starts the first paragraph and the word highlight tracks it.

The ticket 46 budget is the first page visible within 1.5 seconds. Record the
machine, build profile, measured time, and the fixture byte size. Do not
classify a slower result as a pass; ticket 46 owns the missing lazy or
background extraction.
