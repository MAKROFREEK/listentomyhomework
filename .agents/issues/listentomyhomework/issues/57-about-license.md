# 57: about and license screen

Type: task

**What to build:** Show version, licenses, and bundled asset versions.

**Blocked by:** 13 (egui application shell), 14 (license and provenance baseline)

**Status:** resolved

- [x] The About screen shows the app version.
- [x] Third-party and model licenses are reachable.
- [x] Bundled model and runtime versions are visible.

## Comments

Implemented `src/about.rs` with embedded `LICENSE` and `THIRD_PARTY_NOTICES.md`
text plus the pinned model, ONNX Runtime, and PDFium versions. The About window
shows them and opens a Licenses and notices window with Application,
Third-party, Kokoro model, and PDFium tabs. `cargo test`, Clippy, and debug and
release builds pass.

Resolved in `effdacc`. The user confirmed the manual script in
`.agents/docs/manual-about.md` as "perfect".
