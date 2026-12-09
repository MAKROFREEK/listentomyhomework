# Manual: Linux package and CI

Ticket 62 builds a Linux x86_64 tarball from GitHub Actions and checks that the
extracted package launches on a clean runner. ONNX Runtime is statically linked;
PDFium is bundled beside the binary.

## Local build

```sh
cargo build --release
scripts/package-linux.sh dist
```

Outputs:

- `dist/listentomyhomework-<version>-linux-x86_64.tar.gz`
- `dist/listentomyhomework-<version>-linux-x86_64.tar.gz.sha256`

## Automated smoke

```sh
DISPLAY= WAYLAND_DISPLAY= scripts/smoke-linux-package.sh dist/*.tar.gz
```

The script extracts the tarball, checks the binary, PDFium, license, notices,
and version file, verifies `ldd` has no missing libraries, then launches the
packaged binary under `xvfb` with `LISTENTOMYHOMEWORK_STARTUP_TRACE=1`.

Pass criteria:

- The log contains `startup first-frame:`.
- `model loaded: false` on first launch.
- The exit status is 0.

## Manual install check

1. Extract the tarball into a fresh directory.
2. Confirm `VERSION` names the release, commit, GPL license, ONNX Runtime, and
   PDFium.
3. Confirm `LICENSE`, `THIRD_PARTY_NOTICES.md`, and `licenses/` are present.
4. Run `./listentomyhomework` from that directory.
5. Open `tests/fixtures/manual-reading.txt` and a PDF fixture. PDF support uses
   the bundled `libpdfium.so`; no install step is required.
6. Confirm the About window shows the same version as `VERSION`.

## CI

`.github/workflows/linux-package.yml` runs on `v*` tags and
`workflow_dispatch`. It installs the Linux build dependencies, builds release,
packages the tarball, runs the smoke script, uploads the artifact, and attaches
it to the GitHub release for a tag. Trigger a run from any branch with:

```sh
gh workflow run linux-package.yml --ref <branch>
```

Use `ubuntu-24.04` or newer. The prebuilt static ONNX Runtime needs glibc 2.38
and GCC 12 symbols, so `ubuntu-22.04` fails to link with undefined
`__isoc23_strtol` and `_M_replace_cold`.

The runner also needs `libxkbcommon-x11-0` at runtime; the X11 keyboard backend
loads it through `xkbcommon-dl` after the window starts.

## Clean-machine record

Run [48216187741](https://github.com/MAKROFREEK/listentomyhomework/actions/runs/48216187741)
on 2026-12-09, GitHub-hosted `ubuntu-24.04` (tag `v0.1.0`, commit `1867fbe`):

- Release: https://github.com/MAKROFREEK/listentomyhomework/releases/tag/v0.1.0
- Tarball: `listentomyhomework-0.1.0-linux-x86_64.tar.gz` (35,867,846 bytes)
- SHA-256: `c93df7d3cff994fa2bfa975fbfde3be4367bb2c20bef86ecc580e80e2620e244`
- Smoke log: `startup first-frame: 5077.9 ms; model loaded: false`
- `ldd`: no missing shared libraries; smoke script passed.
- Downloaded release asset passes `sha256sum -c`.

The package needs glibc 2.39 (Ubuntu 24.04) or newer and libstdc++ from GCC 12
or newer. `objdump -T` on the CI binary reports `GLIBC_2.39` as its highest
symbol version.
