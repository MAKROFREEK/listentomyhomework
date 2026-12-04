# 39: geometric reconstruction and column order

Type: task

**What to build:** Reconstruct lines and paragraphs from character boxes and read multi-column pages in column order.

**Blocked by:** 38 (PDF engine seam and PDFium integration)

**Status:** ready-for-agent

- [ ] Characters cluster into lines by baseline.
- [ ] Lines cluster into paragraphs by indent, gap, and font size.
- [ ] Two-column pages read each column fully before the next.
- [ ] Golden fixtures pin line and paragraph output.
