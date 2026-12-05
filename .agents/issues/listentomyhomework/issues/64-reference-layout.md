# 64: reference reader layout and UI overhaul

Type: task

**What to build:** Make the app match `references/reference-layout.png`. The image is the visual target; this ticket is authoritative for layout, spacing, colour, and chrome where it conflicts with earlier UI notes.

![reference layout](../../../../references/reference-layout.png)

Current state for comparison: `references/current-bad-ui.png`.

**Blocked by:** 28 (playback paragraph and word highlights), 33 (playbar paragraph navigation)

**Status:** ready-for-agent

## Layout contract

- Dark surround fills the window behind a centred white page card. Sampled colours: surround `#111111`, chrome `#171717`, page `#ffffff`, paragraph highlight `#cccccc`, word highlight `#a8bdde` with blue text `#71a5f8`.
- Top bar: burger icon on the left, window controls on the right. The native window title already draws the open document name, so the top bar must not repeat the app name or the document name. The bar is one row and never crowds the page.
- Page card: centred, fixed comfortable measure (about 72% of window width). Page colours follow the active light/dark theme; the surround and chrome stay dark in both.
- Reader text: serif body font, generous line height, left aligned, continuous vertical scroll. Running page/chapter header above the body, hairline rules above and below the page area.
- Paragraph highlight covers the text column only, not the full page width. Word highlight is a filled box on the spoken word. The browse cursor stays visually distinct from both.
- Page break marker: small centred monospace label between hairline rules, e.g. `page_136`.
- Bottom transport bar: fixed, dark, does not cover text. Previous/play/next are icons, not text buttons, and sit centred. Elapsed and total time in monospace, thin seek track with a draggable thumb. No extra controls.
- Volume slider sits at the bottom right of the window, at the trailing edge of the transport bar.
- Voice control sits in the transport bar and reads `Voice` only. The selected voice is shown inside the dropdown. The default voice blend is labelled `Default`, not `Default blend` and not `Default blend (eight voices)`.
- Bottom page row: page counter at the bottom left (`92 / 151`), with a space around the slash. Previous/next page controls, if kept, are centred. Counter and controls are PDF-only; hide the row for formats without pages.
- Menu: a burger icon (three horizontal lines) opens a dropdown with Open, Recents, Settings, About, and Exit. Recents uses the same dropdown surface as the rest of the menu, as a nested menu or by replacing the menu content. Recents must not open a separate floating `egui::Window`. One interaction pattern for every menu item.
- Keep the document body inside a `ScrollArea`; the page card scrolls under the fixed chrome.

## Acceptance criteria

- [ ] Window layout matches the reference: dark surround, centred page card, one-row top bar, fixed bottom transport bar.
- [ ] Page measure, margins, type size, line height, and rule placement match the reference at the default window size.
- [ ] Paragraph and word highlights match the reference colour, extent, and layer order.
- [ ] Top bar shows a burger icon and window controls only. No app name, no duplicate document title beside the menu.
- [ ] Menu opens as a dropdown. Recents appears in the same dropdown surface and does not open a floating window.
- [ ] Transport bar is centred on previous/play/next icons, with elapsed/total time, seek track, and voice control.
- [ ] Volume slider is at the bottom right of the window.
- [ ] Page counter appears bottom left for PDFs as `92 / 151` and is absent for TXT, Markdown, and EPUB.
- [ ] Voice trigger reads `Voice`; default choice reads `Default`.
- [ ] Unit tests assert the new voice labels.
- [ ] Light and dark themes keep the surround chrome dark and the page readable.
- [ ] A manual script records window sizes and the visible result for each checklist item.

## Comments

Created from the user-supplied reference image `references/reference-layout.png`. The reference shows a PDF audiobook player; adapt its chrome to the existing burger menu and keyboard-first reading model rather than copying its window controls.

Revised after a user review of `references/current-bad-ui.png`. Corrections folded into this ticket:

- The current UI is completely different from the reference and needs a full chrome overhaul.
- Menu is a dropdown, but Recents opens a separate window. Fix the inconsistent interaction model.
- Volume belongs at the bottom right of the window.
- Previous/play/next must be centred icons.
- Page number belongs bottom left.
- Voice trigger reads `Voice`; the default blend reads `Default`.
- Menu is a three-line burger icon.
- The native window title already draws the document name, so remove the duplicate app name beside the menu.
