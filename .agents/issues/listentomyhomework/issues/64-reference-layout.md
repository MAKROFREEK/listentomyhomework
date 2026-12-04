# 64: reference reader layout

Type: task

**What to build:** Make the app match `references/reference-layout.png`. The image is the visual target; this ticket is authoritative for layout, spacing, colour, and chrome where it conflicts with earlier UI notes.

![reference layout](../../../../references/reference-layout.png)

**Blocked by:** 28 (playback paragraph and word highlights), 33 (playbar paragraph navigation)

**Status:** ready-for-agent

## Layout contract

- Dark surround fills the window behind a centred white page card. Sampled colours: surround `#111111`, chrome `#171717`, page `#ffffff`, paragraph highlight `#cccccc`, word highlight `#a8bdde` with blue text `#71a5f8`.
- Top bar: burger menu on the left, open document title centred, window controls on the right. The bar is one row and never crowds the page.
- Page card: centred, fixed comfortable measure (about 78% of window width). Page colours follow the active light/dark theme; the surround and chrome stay dark in both.
- Reader text: serif body font, generous line height, left aligned, continuous vertical scroll. Running page/chapter header above the body, hairline rules above and below the page area.
- Paragraph highlight covers the text column only, not the full page width. Word highlight is a filled box on the spoken word. The browse cursor stays visually distinct from both.
- Page break marker: small centred monospace label between hairline rules, e.g. `page_136`.
- Bottom transport bar: fixed, dark, does not cover text. Elapsed and total time in monospace, thin seek track with a draggable thumb, previous/play/next centred, voice menu present. No extra controls.
- Bottom page row: page counter on the left (`92/151`), previous/next page buttons centred. These are PDF-only; hide the row for formats without pages.
- Keep the document body inside a `ScrollArea`; the page card scrolls under the fixed chrome.

## Acceptance criteria

- [ ] Window layout matches the reference: dark surround, centred page card, one-row top bar, fixed bottom transport bar.
- [ ] Page measure, margins, type size, line height, and rule placement match the reference at the default window size.
- [ ] Paragraph and word highlights match the reference colour, extent, and layer order.
- [ ] Transport bar shows elapsed/total time, seek track, previous/play/next, and the voice menu without covering text.
- [ ] Page counter row appears for PDFs and is absent for TXT, Markdown, and EPUB.
- [ ] Light and dark themes keep the surround chrome dark and the page readable.
- [ ] A manual script records window sizes and the visible result for each checklist item.

## Comments

Created from the user-supplied reference image `references/reference-layout.png`. The reference shows a PDF audiobook player; adapt its chrome to the existing burger menu and keyboard-first reading model rather than copying its window controls.
