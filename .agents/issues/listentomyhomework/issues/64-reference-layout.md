# 64: reference reader layout and UI overhaul

Type: task

**What to build:** Make the app match `references/reference-layout.png`. The image is the visual target; this ticket is authoritative for layout, spacing, colour, and chrome where it conflicts with earlier UI notes.

![reference layout](../../../../references/reference-layout.png)

Current state for comparison: `references/current-bad-ui.png`.

**Blocked by:** 28 (playback paragraph and word highlights), 33 (playbar paragraph navigation)

**Status:** resolved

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

- [x] Window layout matches the reference: dark surround, centred page card, one-row top bar, fixed bottom transport bar.
- [x] Page measure, margins, type size, line height, and rule placement match the reference at the default window size.
- [x] Paragraph and word highlights match the reference colour, extent, and layer order.
- [x] Top bar shows a burger icon and window controls only. No app name, no duplicate document title beside the menu.
- [x] Menu opens as a dropdown. Recents appears in the same dropdown surface and does not open a floating window.
- [x] Transport bar is centred on previous/play/next icons, with elapsed/total time, seek track, and voice control.
- [x] Volume slider is at the bottom right of the window.
- [x] A speaker icon sits at the left of the volume slider and shows a muted symbol at zero volume.
- [x] Page counter appears bottom left for PDFs as `92 / 151` and is absent for TXT, Markdown, and EPUB.
- [x] Voice trigger reads `Voice`; default choice reads `Default`.
- [x] Unit tests assert the new voice labels.
- [x] Light and dark themes keep the surround chrome dark and the page readable.
- [x] A manual script records window sizes and the visible result for each checklist item.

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
- Added by user request: the volume slider carries a speaker icon at its left, with a muted symbol at zero volume.

2026-12-05 implementation pass:

- Replaced the top bar with one dark row containing only the three-line burger.
  The menu is a dropdown; Recents is nested in the same surface. Document actions
  live under a `Reading` submenu.
- Added a fixed dark transport bar: centred icon controls, monospace elapsed and
  total time, drag-to-seek track, voice trigger reading `Voice`, and a volume
  slider with a speaker icon at the bottom right.
- Added the centred page card over a `#111111` surround. Text, Markdown, EPUB,
  and PDF views share the `page_geometry` measure and card fill. The card fills
  the viewport when content is short.
- Added bundled Liberation Serif regular/bold/italic fonts for reader body text
  and heading weight. The `reader-serif` and `reader-serif-bold` families are
  registered in `ReaderApp::new_with_startup`; the OFL text ships beside them.
- Added the PDF page counter at the bottom left (`1 / 1`) and `page_N` markers
  between pages. The counter is absent for TXT, Markdown, and EPUB.
- Changed the default highlight colours to `#cccccc` paragraph, `#a8bdde` word,
  `#71a5f8` cursor, with shared opacity applied to each layer.
- Added `PlaybackPlayer::timing` and `seek_fraction` for the transport clock and
  draggable seek track. The clock is character-weight estimated until the
  schedule finishes.
- `ReaderApp::sync_window_title` puts the open document name in the native title,
  so the top bar does not duplicate it.
- Updated the voice label unit test to pin `Voice`, `Default`, and a single voice
  name.
- Manual script: `.agents/docs/manual-reference-layout.md`.

`cargo test`, `cargo clippy --all-targets -- -D warnings`, and `cargo build`
are clean. Implementation commit: `7a84b9e`.

2026-12-05 manual pass: the user reported all checks passing at `1100×800`,
`1600×1000`, and `800×700`, in both light and dark page themes. PDF counter,
muted speaker at zero volume, and Recents inside the dropdown all passed. Result
recorded in `.agents/docs/manual-reference-layout.md`.

Status changed to resolved after that report. Resolution commit: `4f80e5d`.
Follow-up work is split into tickets 69–73 rather than reopening this one.
