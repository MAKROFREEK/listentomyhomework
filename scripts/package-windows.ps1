# Build the Windows release zip.
# Usage: scripts/package-windows.ps1 [-Output <dir>]
# The release binary must already exist at target/release/listentomyhomework.exe.
param(
    [string]$Output = ""
)

$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
if (-not $Output) { $Output = Join-Path $root "target/package" }

$binary = Join-Path $root "target/release/listentomyhomework.exe"
$versionLine = Select-String -Path (Join-Path $root "Cargo.toml") -Pattern '^version = "([^"]+)"' | Select-Object -First 1
if (-not $versionLine) { throw "cannot read the version from Cargo.toml" }
$version = $versionLine.Matches[0].Groups[1].Value

$name = "listentomyhomework-$version-windows-x86_64"
$stage = Join-Path $Output $name
$archive = Join-Path $Output "$name.zip"

if (-not (Test-Path $binary)) {
    throw "release binary not found: $binary (run cargo build --release first)"
}

Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Path $stage, (Join-Path $stage "licenses") -Force | Out-Null

Copy-Item $binary (Join-Path $stage "listentomyhomework.exe")
Copy-Item (Join-Path $root "LICENSE") $stage
Copy-Item (Join-Path $root "THIRD_PARTY_NOTICES.md") $stage
Copy-Item (Join-Path $root "assets/fonts/LICENSE") (Join-Path $stage "licenses/LiberationSerif-OFL.txt")

if (-not (Test-Path (Join-Path $root "target/pdfium/lib/pdfium.dll"))) {
    & (Join-Path $PSScriptRoot "install-pdfium.ps1") -Destination (Join-Path $Output ".pdfium")
    $pdfiumRuntime = Join-Path $Output ".pdfium"
}
else {
    $pdfiumRuntime = Join-Path $root "target/pdfium"
}

Copy-Item (Join-Path $pdfiumRuntime "lib/pdfium.dll") $stage
$pdfiumLicense = Join-Path $pdfiumRuntime "LICENSE"
if (Test-Path $pdfiumLicense) {
    Copy-Item $pdfiumLicense (Join-Path $stage "licenses/PDFium-LICENSE")
}
$pdfiumLicenses = Join-Path $pdfiumRuntime "licenses"
if (Test-Path $pdfiumLicenses) {
    Copy-Item (Join-Path $pdfiumLicenses "*") (Join-Path $stage "licenses")
}
Remove-Item -Recurse -Force (Join-Path $Output ".pdfium") -ErrorAction SilentlyContinue

# ONNX Runtime is linked statically. Any provider DLLs the build drops beside
# the binary belong in the zip next to the exe.
$releaseDir = Join-Path $root "target/release"
Get-ChildItem -Path $releaseDir -Filter "*.dll" -File | Where-Object {
    $_.Name -ne "pdfium.dll"
} | ForEach-Object {
    Copy-Item $_.FullName $stage
}

$commit = "unknown"
Push-Location $root
try {
    $commit = (git rev-parse --short HEAD 2>$null)
    if (-not $commit) { $commit = "unknown" }
}
finally { Pop-Location }

@"
name: listentomyhomework
version: $version
commit: $commit
platform: windows-x86_64
license: GPL-3.0-or-later
onnxruntime: 1.31.0 (statically linked, directml enabled)
pdfium: 158.0.8125.0
"@ | Set-Content -Path (Join-Path $stage "VERSION") -Encoding utf8

@"
listentomyhomework $version - Windows x86_64

Run:
  listentomyhomework.exe

This build is unsigned, so Windows SmartScreen may warn on first launch.
Choose "More info" then "Run anyway", or verify the SHA-256 checksum first.

PDF support is bundled as pdfium.dll beside the binary. The Kokoro model and
voice packs are downloaded on request from the Model settings tab; nothing is
downloaded automatically.

License: GPL-3.0-or-later. See LICENSE and THIRD_PARTY_NOTICES.md. PDFium is
BSD-3-Clause; its license is in licenses/.
"@ | Set-Content -Path (Join-Path $stage "README.txt") -Encoding utf8

Remove-Item -Force $archive -ErrorAction SilentlyContinue
# Windows PowerShell's zip helpers use backslashes in entry names, which other
# unzip tools treat as literal filename characters. Add entries one by one.
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
# $Output may be relative; entries are cut against the absolute stage path.
$stageRoot = (Resolve-Path $stage).Path
$zip = [System.IO.Compression.ZipFile]::Open($archive, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    Get-ChildItem -Path $stage -Recurse -File | ForEach-Object {
        $relative = $_.FullName.Substring($stageRoot.Length + 1).Replace('\', '/')
        [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $zip, $_.FullName, $relative, [System.IO.Compression.CompressionLevel]::Optimal)
    }
}
finally {
    $zip.Dispose()
}
$checksum = (Get-FileHash -Path $archive -Algorithm SHA256).Hash.ToLowerInvariant()
"$checksum  $name.zip" | Set-Content -Path "$archive.sha256" -Encoding ascii

Remove-Item -Recurse -Force $stage

Write-Host "package: $archive"
Write-Host "checksum: $archive.sha256"
