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
it to the GitHub release for a tag.

The workflow cannot run locally without a GitHub remote. Add the repository
remote and push a tag, or run `workflow_dispatch` from GitHub.

## Clean-machine record

Record the runner image, tarball SHA-256, smoke log first-frame line, and any
missing-library error. Do not mark the ticket resolved from the local smoke test
alone.
