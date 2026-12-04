# Manual: PDF first-page budget

Ticket 46 keeps large PDFs from parsing every page before the first page shows.
`PdfReaderDocument::open` extracts two warm-up pages and leaves the rest pending;
the reading view extracts pages as they scroll into view, and Playback extracts
the whole document before it builds its schedule.

The user runs the GUI checks at the machine. Do not drive the GUI, request
remote control, or report an interactive check as passed without the user's
result.

## Automated check

Build the fixture, then run the ignored benchmark in release:

```
scripts/make-pdf-perf-doc.sh /tmp/ltmh-pdf-100mb.pdf
LISTENTOMYHOMEWORK_PDFIUM="$PWD/target/pdfium/lib/libpdfium.so" \
LISTENTOMYHOMEWORK_PDF_PERF_DOC=/tmp/ltmh-pdf-100mb.pdf \
  cargo test --release --test pdf_first_page -- --ignored --nocapture
```

The test reads and hashes the source, opens the PDF, and requires the first page
inside 1.5 s. It also requires that some pages were still pending at open.

Baseline on the 8-core x86-64 Linux machine, release build, 105,993,375-byte
fixture, warm OS page cache:

```
first page ready in 0.424s; 2 of 120 pages extracted at open
```

Five runs ranged from 0.424 s to 0.429 s. Most of that time is reading and
hashing the 100 MB source; PDF extraction of the two warm-up pages is about
40 ms.

## GUI check

Use a release build. The release search path does not include the debug
`target/pdfium/lib` install, so pass the library explicitly:

```
LISTENTOMYHOMEWORK_PDFIUM="$PWD/target/pdfium/lib/libpdfium.so" cargo run --release
```

1. Menu → Open → `/tmp/ltmh-pdf-100mb.pdf`.
2. Time from choosing the file to the first page card showing readable text.
3. Scroll to the bottom. Further pages appear as you reach them.
4. Press `G`. The view reaches the last page.
5. Press `space`. Playback starts after the document finishes extracting and
   speaks through page breaks.

Record the machine, build profile, fixture byte size, and the Open-to-first-page
time. The budget is 1.5 s; do not classify a slower result as a pass.
