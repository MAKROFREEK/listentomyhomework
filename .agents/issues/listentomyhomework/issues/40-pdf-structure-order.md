# 40: tagged-PDF structure order

Type: task

**What to build:** Prefer the PDF structure tree for reading order when it is present.

**Blocked by:** 38 (PDF engine seam and PDFium integration)

**Status:** ready-for-agent

- [ ] A tagged fixture reads in structure-tree order.
- [ ] Documents without tags fall back to geometric order.
- [ ] Malformed structure trees fall back without crashing.
