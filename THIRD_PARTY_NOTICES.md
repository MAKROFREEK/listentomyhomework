# Third-Party Notices

`listentomyhomework` is distributed under GPL-3.0-or-later. See `LICENSE`.

## Direct Rust dependencies

| Crate | Version | License |
|---|---|---|
| `claxon` | 0.4.3 | Apache-2.0 |
| `directories` | 6.0.0 | MIT OR Apache-2.0 |
| `eframe` | 0.38.0 | MIT OR Apache-2.0 |
| `flacenc` | 0.5.1 | Apache-2.0 |
| `misaki-rs` | 0.11.0 | MIT |
| `ort` | 2.0.0-rc.15 | MIT OR Apache-2.0 |
| `rusqlite` | 0.43.0 | MIT |
| `serde` | 1.0.229 | MIT OR Apache-2.0 |
| `serde_json` | 1.0.154 | MIT OR Apache-2.0 |
| `sha2` | 0.11.3 | MIT OR Apache-2.0 |
| `ureq` | 3.5.2 | MIT OR Apache-2.0 |

Transitive Rust dependencies are pinned in `Cargo.lock`. The complete notice
set for a release is generated from that lockfile during packaging. `hound`
is a test-only dev-dependency and is not distributed.

## Planned bundled assets

These are not bundled yet. Each entry must gain a confirmed license before the
asset ships.

| Asset | Planned license | Confirmed by |
|---|---|---|
| PDFium binaries | BSD-3-Clause | ticket 38 |
| ONNX Runtime CPU binaries | MIT | ticket 24 |
| Kokoro-82M model | Apache-2.0 | ticket 01 |
| Kokoro voice/style assets | Apache-2.0 | ticket 01 |
| G2P lexicons and tagger data (`misaki-rs`) | MIT | ticket 02 |

## Downloaded runtime assets

Downloaded assets are pinned by size and SHA-256 in `src/model_assets.rs`. The
app writes the completed set to `models/assets.sha256`.

| Asset | Source | License |
|---|---|---|
| Kokoro-82M ONNX with durations | `richardr1126/Kokoro-82M-OpenReader` | Apache-2.0 |
| Eight default voice packs | `richardr1126/Kokoro-82M-OpenReader` | Apache-2.0 |

The OpenReader export scripts are BSD-3-Clause; see the upstream
`EXPORT-LICENSE.txt` and `PROVENANCE.md`.

## Build-time runtime

`ort` downloads the ONNX Runtime CPU binaries at build time from the `ort`
project's pinned release. Packaging copies the dynamic library beside the
executable. ONNX Runtime is MIT-licensed.

## Attribution

Bundled assets keep their upstream copyright notices alongside their license
entry. The SHA-256 for every bundled asset is recorded in the asset manifest
described in `.agents/docs/asset-manifest.md`.
