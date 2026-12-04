# 23: Kokoro model and voice download

Type: task

**What to build:** Download the pinned Kokoro model and voice assets with explicit consent, progress, verification, and resume.

**Blocked by:** 11 (app data directories and content hashing), 13 (egui application shell)

**Status:** resolved

- [x] The download modal shows size, license, and progress.
- [x] Downloaded files are verified against pinned SHA-256 values.
- [x] Interrupted downloads resume rather than restart.
- [x] No large download starts without user action.

## Comments

Completed in `76c51fd`.

`model_assets` pins the 325,700,391-byte Kokoro ONNX graph and the eight default
voice packs from `richardr1126/Kokoro-82M-OpenReader` (Apache-2.0). Each asset
carries its upstream URL, byte size, and SHA-256. `ModelStore` downloads into
`AppData.models`, writes a `<file>.part` during transfer, resumes with a
`Range: bytes=<offset>-` request, verifies size and digest before renaming into
place, and writes `models/assets.sha256`. A server that ignores `Range` restarts
the file instead of appending a duplicate.

`ureq` 3.5.2 (rustls, no default features) is the HTTP client. The default test
run stays offline: all download tests use an in-memory `Transport`, covering
resume offsets, ignored ranges, digest mismatch, corrupt existing files, short
bodies, and HTTP errors.

The GUI opens a model window when assets are missing and from **Menu →
Settings**. It shows the 329.9 MB total, Apache-2.0 license link, per-asset
progress, and errors. Download starts only from the **Download** button.
`DownloadJob` runs the transfer on a background thread so the UI keeps
repainting.

Verification: `cargo test` (71 unit + 1 integration), `cargo clippy
--all-targets -- -D warnings`, and `cargo build` are clean. Manual checks are in
`.agents/docs/manual-kokoro-download.md`.
