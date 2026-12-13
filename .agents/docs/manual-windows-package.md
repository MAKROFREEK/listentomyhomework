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
scripts/package-windows.ps1 -Output target\package
```

Outputs:

- `target/package/listentomyhomework-<version>-windows-x86_64.zip`
- `target/package/listentomyhomework-<version>-windows-x86_64.zip.sha256`

## Automated smoke

```powershell
scripts/smoke-windows-package.ps1 -Archive (Get-ChildItem target\package\*.zip).FullName
```

The script extracts the zip, checks the executable, `pdfium.dll`, licence,
notices, and version file, verifies with `dumpbin /DEPENDENTS` that no import is
missing, then launches the binary with `LISTENTOMYHOMEWORK_STARTUP_TRACE=1`.

Pass criteria:

- Every required file is present.
- Every imported DLL is packaged or part of Windows.
- The process keeps running and the log contains `startup first-frame:`.

If `dumpbin` is not on `PATH`, the script looks for it through `vswhere` and
skips the import check with a warning when it cannot find it. Run it from a
Developer PowerShell to get the check.

A process that exits on its own before showing a window fails the smoke test.

## Startup crash: illegal instruction

Symptom: a console window flashes and closes, nothing is printed, and the
Windows event log records `0xC000001D` (`STATUS_ILLEGAL_INSTRUCTION`) against
`listentomyhomework.exe`.

Cause: the prebuilt ONNX Runtime is compiled with AVX. CPUs without AVX — many
QEMU/KVM virtual machines with a default CPU model — cannot run the binary.
The faulting instruction is a VEX-encoded `vpxor`.

Check the CPU model before blaming the build:

```powershell
Get-CimInstance Win32_Processor | ForEach-Object { $_.Name }
Get-WinEvent -FilterHashtable @{LogName='Application'; Level=2} -MaxEvents 5 |
    Where-Object ProviderName -eq 'Application Error' |
    Select-Object -ExpandProperty Message
```

This is a hardware requirement, not a packaging defect. It cannot be fixed by
changing the zip contents.

## Manual install check

1. Extract the zip into a fresh directory.
2. Confirm `VERSION` names the release, commit, GPL license, ONNX Runtime, and
   PDFium.
3. Confirm `LICENSE`, `THIRD_PARTY_NOTICES.md`, and `licenses/` are present.
4. Run `listentomyhomework.exe`, pass through the SmartScreen prompt, and open
   a document.

## Verification record

The build links and the zip is produced and inspected on a Windows x86_64
virtual machine. That machine's CPU has no AVX, so the packaged app could not be
launched there.

Runtime verification on real hardware, including the first frame and document
loading, is still outstanding. Treat the artifact as untested until a machine
with AVX reports back.
