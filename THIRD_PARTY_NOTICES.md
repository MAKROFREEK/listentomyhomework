# Third-Party Notices

`listentomyhomework` is distributed under GPL-3.0-or-later. See `LICENSE`.

## Direct Rust dependencies

| Crate | Version | License |
|---|---|---|
| `directories` | 6.0.0 | MIT OR Apache-2.0 |
| `eframe` | 0.38.0 | MIT OR Apache-2.0 |
| `rusqlite` | 0.43.0 | MIT |
| `sha2` | 0.11.3 | MIT OR Apache-2.0 |

Transitive Rust dependencies are pinned in `Cargo.lock`. The complete notice
set for a release is generated from that lockfile during packaging.

## Planned bundled assets

These are not bundled yet. Each entry must gain a confirmed license before the
asset ships.

| Asset | Planned license | Confirmed by |
|---|---|---|
| PDFium binaries | BSD-3-Clause | ticket 38 |
| ONNX Runtime CPU binaries | MIT | ticket 24 |
| Kokoro-82M model | Apache-2.0 | ticket 01 |
| Kokoro voice/style assets | Apache-2.0 | ticket 01 |
| G2P crates | to confirm | ticket 02 |

## Attribution

Bundled assets keep their upstream copyright notices alongside their license
entry. The SHA-256 for every bundled asset is recorded in the asset manifest
described in `.agents/docs/asset-manifest.md`.
