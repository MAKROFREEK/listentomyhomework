# 51: drag selection and copy across formats

Type: task

**What to build:** Select text by dragging and copy it in every supported format.

**Blocked by:** 08 (PDF drag selection and copy), 44 (PDF read-aloud slice), 49 (EPUB read-aloud slice)

**Status:** resolved

- [x] Drag selection works in TXT, Markdown, EPUB, and PDF.
- [x] `Ctrl+C` copies the selected text exactly.
- [x] Selection does not change playback.
- [x] `Esc` clears the selection.
- [x] PDF selection maps through character boxes.

## Comments

Implementation is in place. `selection::TextSelection` stores character-offset
anchors over paragraphs, `Ctrl+C` copies the normalized range joined with blank
lines, and `Esc` clears the selection without touching playback. TXT/EPUB drag
uses the laid-out galley cursor position; PDF drag maps page coordinates through
`PdfReaderDocument::char_at` to the exact source character box. The manual
script is `.agents/docs/manual-selection-copy.md`; it is waiting for the user's
run. Implementation commit: `5ccdb53`.

Manual run on 2026-12-05: drag selection passed in TXT, Markdown, EPUB, and PDF,
but `Ctrl+C` only copied once and then failed. Root cause: egui-winit converts
`Ctrl+C` into `egui::Event::Copy`, not a `Key::C` press, so the keymap never saw
it; a focused Settings text field could also keep the clipboard event. Fixed in
`01fae7d`: the app handles `Event::Copy`, and a drag now surrenders text focus.
A second run showed the green notice with no system clipboard change: `eframe`
was built with `default-features = false` and omitted the `clipboard` feature,
so copies went to an in-process buffer. Enabled in `80bfb47`.
`Ctrl+C` copy is waiting for the user's retest. The `Esc` and playback checks
passed.

Final manual retest passed on 2026-12-05: `Ctrl+C` copies to the system
clipboard and pastes externally and inside the app, across formats and after
reopening files. Ticket resolved in `5ccdb53`, with fixes in `01fae7d` and
`80bfb47`.
