# Manual: macOS package and CI

Ticket #27 builds an Apple Silicon zip from GitHub Actions. The build is
best-effort: ad-hoc signed, arm64-only, and not a release gate.

ONNX Runtime is linked statically. The prebuilt distributions publish only
`coreml` and `coreml,webgpu` for `aarch64-apple-darwin`, and nothing at all for
`x86_64-apple-darwin`, so `Cargo.toml` enables `coreml` on macOS and Intel Macs
are unsupported.

PDFium is bundled as `libpdfium.dylib` inside `ListenToMyHomework.app`, beside
the executable. The app looks for the platform library name in its own
executable directory.

## Local build

```sh
scripts/install-pdfium.sh
cargo build --release
scripts/package-macos.sh target/package
```

Outputs:

- `target/package/listentomyhomework-<version>-macos-arm64.zip`
- `target/package/listentomyhomework-<version>-macos-arm64.zip.sha256`

## Automated smoke

```sh
scripts/smoke-macos-package.sh target/package/*.zip
```

The script unzips the package, checks the bundle, `Info.plist`, binary, PDFium,
licence, notices, and version file, verifies the code signature with
`codesign --verify --deep --strict`, checks that `otool -L` reports no missing
libraries, then runs the inner binary with
`LISTENTOMYHOMEWORK_STARTUP_TRACE=1`.

Pass criteria:

- Every required file is present.
- The signature verifies.
- No linked library is missing.
- The log contains `startup first-frame:`.

A launch that cannot open a window on a headless runner is a warning, not a
failure.

## Manual install check

1. Unzip into a fresh directory.
2. `xattr -dr com.apple.quarantine ListenToMyHomework.app`.
3. Confirm `VERSION` names the release, commit, GPL license, ONNX Runtime, and
   PDFium.
4. Open the app and open a document.

## Verification record

The build, packaging, and smoke steps run on `macos-14` in CI. Runtime
verification on real Apple Silicon hardware — first frame, document open, model
download, audio — is still outstanding. Treat the artifact as untested until a
machine reports back.
