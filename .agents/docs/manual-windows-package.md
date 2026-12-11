# Manual: Windows package and CI

Ticket #28 builds a Windows x86_64 zip from GitHub Actions and checks that the
extracted package contains what it needs. The build is best-effort: unsigned,
x86_64-only, and not a release gate.

ONNX Runtime is linked statically. The prebuilt ONNX Runtime distributions have
no plain CPU build for `x86_64-pc-windows-msvc`, so `Cargo.toml` adds a
Windows-only `directml` feature. There is no `onnxruntime.dll` in the zip.
PDFium is bundled as `pdfium.dll` beside the executable.

## Local build

```powershell
scripts/install-pdfium.ps1
cargo build --release
scripts/package-windows.ps1 -Output dist
```

Outputs:

- `dist/listentomyhomework-<version>-windows-x86_64.zip`
- `dist/listentomyhomework-<version>-windows-x86_64.zip.sha256`

## Automated smoke

```powershell
scripts/smoke-windows-package.ps1 -Archive (Get-ChildItem dist/*.zip).FullName
```

The script extracts the zip, checks the executable, `pdfium.dll`, licence,
notices, and version file, verifies with `dumpbin /DEPENDENTS` that no import is
missing, then launches the binary with `LISTENTOMYHOMEWORK_STARTUP_TRACE=1`.

Pass criteria:

- Every required file is present.
- Every imported DLL is packaged or part of Windows.
- The log contains `startup first-frame:`.

A launch that cannot reach a first frame on a headless runner is a warning, not
a failure.

## Manual install check

1. Extract the zip into a fresh directory.
2. Confirm `VERSION` names the release, commit, GPL license, ONNX Runtime, and
   PDFium.
3. Confirm `LICENSE`, `THIRD_PARTY_NOTICES.md`, and `licenses/` are present.
4. Run `listentomyhomework.exe`, pass through the SmartScreen prompt, and open
   a document.

## Verification record

The release build was verified manually on a Windows x86_64 virtual machine and
a physical machine. Hardware beyond those two is untested.
