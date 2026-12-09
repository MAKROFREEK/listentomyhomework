# Manual: About and licenses

Ticket 57 shows the app version, model and runtime versions, and the license
text. No model or audio device is needed.

## Setup

```sh
cargo run --release
```

Open **Menu > About**.

## Version and runtime rows

1. Confirm **Version 0.1.0** (or the current crate version) and
   **GPL-3.0-or-later**.
2. Confirm the rows read:
   - Model: `Kokoro-82M (OpenReader ONNX export)`
   - Source: `richardr1126/Kokoro-82M-OpenReader`
   - Model pin: `d81c0d8e89a7…`
   - ONNX Runtime: `1.31.0 (ort 2.0.0-rc.15)`
   - PDFium: `158.0.8125.0 (chromium/8125)`

## Licenses and notices

1. Click **Licenses and notices**.
2. Open each tab:
   - **Application** shows the GNU General Public License text.
   - **Third-party notices** shows `THIRD_PARTY_NOTICES.md`, including the
     Kokoro, ONNX Runtime, and PDFium entries.
   - **Kokoro model** shows Apache-2.0, the upstream link, and the model
     SHA-256.
   - **PDFium** shows BSD-3-Clause, the release, and the upstream link.
3. Scroll each text tab to the end.
4. Close the window and reopen it; it must not block the rest of the app.

## Pass criteria

- The About window shows the app version and every model/runtime row above.
- Both license text tabs are readable and scrollable.
- The model and PDFium links point to their upstream license pages.
- No panic appears on the terminal.
