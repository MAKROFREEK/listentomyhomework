# Third-Party Notices

`listentomyhomework` is distributed under GPL-3.0-or-later. See `LICENSE`.

## Direct Rust dependencies

| Crate | Version | License |
|---|---|---|
| `claxon` | 0.4.3 | Apache-2.0 |
| `directories` | 6.0.0 | MIT OR Apache-2.0 |
| `eframe` | 0.38.0 | MIT OR Apache-2.0 |
| `espeak-ng` | 0.2.0 | GPL-3.0-or-later |
| `flacenc` | 0.5.1 | Apache-2.0 |
| `misaki-rs` | 0.11.0 | MIT |
| `ort` | 2.0.0-rc.15 | MIT OR Apache-2.0 |
| `pdfium-render` | 0.9.6 | MIT OR Apache-2.0 |
| `pulldown-cmark` | 0.13.6 | MIT |
| `rusqlite` | 0.43.0 | MIT |
| `serde` | 1.0.229 | MIT OR Apache-2.0 |
| `serde_json` | 1.0.154 | MIT OR Apache-2.0 |
| `sha2` | 0.11.3 | MIT OR Apache-2.0 |
| `ureq` | 3.5.2 | MIT OR Apache-2.0 |

Transitive Rust dependencies are pinned in `Cargo.lock`. The complete notice
set for a release is generated from that lockfile during packaging. `hound`
is a test-only dev-dependency and is not distributed.

## Bundled G2P fallback data

The pure-Rust `espeak-ng` 0.2.0 crate and its English data crates
(`espeak-ng-data-dict-en` 0.2.0 and `espeak-ng-data-phonemes` 0.2.0) are
GPL-3.0-or-later, compatible with this project. The English data is embedded in
the binary and extracted at runtime to `<app-data>/espeak-ng-data` on the first
out-of-vocabulary word. Upstream source: <https://github.com/eugenehp/espeak-ng-rs>.

## Bundled fonts

Liberation Serif Regular, Bold, Italic, and Bold Italic are embedded in the
binary for the reading view. They are licensed under the SIL Open Font License
1.1; the license text is in `assets/fonts/LICENSE` and is copied into the
release package as `licenses/LiberationSerif-OFL.txt`.

## Planned bundled assets

These are not bundled yet. Each entry must gain a confirmed license before the
asset ships.

| Asset | Planned license | Confirmed by |
|---|---|---|
| ONNX Runtime CPU binaries | MIT | ticket 24 |
| Kokoro-82M model | Apache-2.0 | ticket 01 |
| Kokoro voice/style assets | Apache-2.0 | ticket 01 |
| G2P lexicons and tagger data (`misaki-rs`) | MIT | ticket 02 |

## PDFium runtime

`scripts/install-pdfium.sh` downloads the prebuilt PDFium 158.0.8125.0 library
from `bblanchon/pdfium-binaries` tag `chromium/8125`. PDFium is
BSD-3-Clause; the release also carries the licenses for its bundled
dependencies. The script verifies the pinned tarball and library SHA-256 before
installing. The library is not committed to this repository; packaging must
ship it with the PDFium license and license bundle (ticket 62).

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

`ort` 2.0.0-rc.15 downloads the ONNX Runtime 1.31.0 CPU binaries at build time
from the `ort` project's pinned release. The static library is linked into the
executable. ONNX Runtime is MIT-licensed.

## Attribution

Bundled assets keep their upstream copyright notices alongside their license
entry. The SHA-256 for every bundled asset is recorded in the asset manifest
described in `.agents/docs/asset-manifest.md`.
