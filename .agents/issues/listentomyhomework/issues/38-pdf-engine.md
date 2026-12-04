# 38: PDF engine seam and PDFium integration

Type: task

**What to build:** Load PDFs through a `PdfEngine` seam that exposes page count, page text, and character boxes.

**Blocked by:** 16 (Document seam with TXT and Markdown loading)

**Status:** ready-for-agent

- [ ] A text PDF reports its page count.
- [ ] Page text and character boxes are available for each page.
- [ ] The prebuilt PDFium binary loads on Linux.
- [ ] Fixture tests cover a simple text PDF.
