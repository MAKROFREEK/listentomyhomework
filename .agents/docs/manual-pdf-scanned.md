# Manual: PDF scanned and mixed pages

Ticket 45 adds pages without extractable text. A scanned page renders its page
image with "No text on this page"; a mixed document keeps its text pages
readable and speakable; a document with zero text pages shows "No text found";
and cursor navigation never lands on a scanned page.

The fixtures are checked in:

- `tests/fixtures/pdf/mixed.pdf` — page 1 is a green rectangle with no text,
  page 2 contains "Text page.".
- `tests/fixtures/pdf/scanned.pdf` — one green rectangle page with no text.

The user runs these checks at the machine. Do not drive the GUI or remote
control the desktop.

Use a release build for playback checks. The debug build loads the Kokoro model
synchronously on the first Play and can freeze long enough for the Wayland
compositor to close the window. The release search path does not include the
debug `target/pdfium/lib` install, so pass the library explicitly:

```
LISTENTOMYHOMEWORK_PDFIUM="$PWD/target/pdfium/lib/libpdfium.so" cargo run --release
```

Or install it once under the app data directory:

```
mkdir -p ~/.local/share/listentomyhomework/pdfium
cp target/pdfium/lib/libpdfium.so ~/.local/share/listentomyhomework/pdfium/
cargo run --release
```

## Automated checks

```
cargo test --lib pdf_reader
cargo test --lib pdf_text
cargo test --test pdf_reader
cargo test --test pdf_engine
```

The PDFium tests need `scripts/install-pdfium.sh` or
`LISTENTOMYHOMEWORK_PDFIUM`; without a library they print a skip and return.

## Mixed document

1. Run the release command above.
2. Menu → Open → `tests/fixtures/pdf/mixed.pdf`.
3. Record whether page 1 shows the green rectangle filling the white page card
   with a centered "No text on this page" label.
4. Record whether page 2 shows `Text page.` in black text on a white card.
5. Press `j` and `k`. Record that the browse outline appears only on page 2 and
   never on the green page.
6. Press `space`. Record whether the voice says "Text page." and the paragraph
   and word highlights track it.
7. Scroll away from page 2, then press `z`. Record whether the view snaps back
   to page 2.
8. Click inside the green page. Record that playback does not move, does not
   start, and no error appears.

## Fully scanned document

1. Menu → Open → `tests/fixtures/pdf/scanned.pdf`.
2. Record whether "No text found" appears above the page card.
3. Record whether the page card shows the green rectangle with "No text on this
   page".
4. Press `space`, `Enter`, `Prev`, and `Next`. Record that no audio starts, no
   seek happens, and the app does not panic.

## Record

Write the app build (`debug` or `release`), the display scale, each observed
result, and any mismatch with the expected text. A failed visual check is not a
pass for ticket 45.
