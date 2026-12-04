# Manual check: EPUB block renderer

Ticket 48. Use a debug build; this check does not need the Kokoro model or an
audio device.

## Setup

```text
cargo run
```

Open `tests/fixtures/epub/rich.epub` from **Menu > Open**.

## Record each result

1. **Headings:** "Chapter Seven" is largest, "A heading with emphasis" is
   smaller, and the three section headings are smaller again.
2. **Inline styles:** the prose paragraph shows bold "strong text", italic
   "italic text", monospaced `inline_code()`, and an underlined link. Bold uses
   the stronger text colour because the bundled fonts have no bold face.
3. **Lists:** the ordered list shows `1.`, `2.`, `3.`; the nested items are
   indented and show `-`. The separate unordered list shows `-`.
4. **Quote:** the quoted paragraph is italic and has a left rule.
5. **Code:** the `fn main()` block keeps its line breaks and uses monospace
   inside a darker panel.
6. **Images:** two placeholders show `[Image: …]` and the archive path. The
   second has no alt text and shows `[Image: Image]`.
7. **Table fallback:** the two table rows read `Name | Value` and `Alpha | 1`.
8. **Rule:** a horizontal rule sits above "Closing paragraph."
9. **Scrolling:** the mouse wheel, `PageDown`, and `PageUp` scroll the document.
10. **Browse cursor:** `j` and `k` move the outline between rendered paragraphs.
    `w` and `b` move the word outline inside the selected paragraph.
11. **Zoom:** `+`, `-`, and `0` change the text size and the layout stays
    readable at 0.5x and 2.5x.
12. **Theme:** `t` switches between dark and light; text and quote/code panels
    stay readable in both.

## Expected

All twelve items pass on the rich fixture. Report any item that fails and the
step number.
