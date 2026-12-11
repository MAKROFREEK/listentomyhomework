# Install the pinned prebuilt PDFium runtime on Windows.
# Usage: scripts/install-pdfium.ps1 [-Destination <path>]
# Default destination: target/pdfium
param(
    [string]$Destination = "target/pdfium"
)

$ErrorActionPreference = "Stop"

# Keep version, checksum, and expected layout in step with install-pdfium.sh.
$release = "chromium/8125"
$url = "https://github.com/bblanchon/pdfium-binaries/releases/download/$release/pdfium-win-x64.tgz"
$tarballSha256 = "9a964261760cff52570aabf038ab346d3a5034dd8b30d0d5fe8861235d356b8b"

$work = Join-Path ([System.IO.Path]::GetTempPath()) ("pdfium-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $archive = Join-Path $work "pdfium.tgz"
    Invoke-WebRequest -Uri $url -OutFile $archive -UseBasicParsing

    $actual = (Get-FileHash -Path $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $tarballSha256) {
        throw "PDFium archive checksum mismatch: expected $tarballSha256, got $actual"
    }

    tar -xzf $archive -C $work
    if ($LASTEXITCODE -ne 0) { throw "failed to extract PDFium archive" }

    $library = Join-Path $work "bin/pdfium.dll"
    if (-not (Test-Path $library)) {
        throw "PDFium archive does not contain bin/pdfium.dll"
    }

    $libOut = Join-Path $Destination "lib"
    $licenseOut = Join-Path $Destination "licenses"
    New-Item -ItemType Directory -Path $libOut, $licenseOut -Force | Out-Null

    Copy-Item $library (Join-Path $libOut "pdfium.dll") -Force

    $license = Join-Path $work "LICENSE"
    if (Test-Path $license) {
        Copy-Item $license (Join-Path $Destination "LICENSE") -Force
    }
    $licenses = Join-Path $work "licenses"
    if (Test-Path $licenses) {
        Copy-Item (Join-Path $licenses "*") $licenseOut -Force
    }

    Write-Host "PDFium installed at $(Join-Path $libOut 'pdfium.dll')"
}
finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
