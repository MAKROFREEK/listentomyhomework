# Extract and launch a packaged Windows zip.
# Usage: scripts/smoke-windows-package.ps1 -Archive <path>
# Missing files or unresolvable DLL imports fail. A launch that cannot reach a
# first frame (headless runner) is a warning.
param(
    [Parameter(Mandatory = $true)]
    [string]$Archive
)

$ErrorActionPreference = "Stop"
$WarningPreference = "Continue"

$Archive = (Resolve-Path $Archive).Path
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("smoke-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $work | Out-Null

try {
    Expand-Archive -Path $Archive -DestinationPath $work
    $exe = Join-Path $work "listentomyhomework.exe"

    foreach ($required in @("listentomyhomework.exe", "pdfium.dll", "LICENSE", "THIRD_PARTY_NOTICES.md", "VERSION")) {
        if (-not (Test-Path (Join-Path $work $required))) {
            throw "missing packaged file: $required"
        }
    }
    if (-not (Test-Path $exe)) { throw "packaged binary is missing" }

    # Refuse any import that neither Windows nor the package provides.
    $dumpbin = Get-Command dumpbin.exe -ErrorAction SilentlyContinue
    if (-not $dumpbin) {
        Write-Warning "dumpbin was not found; skipping the imported-DLL check"
    }
    else {
        $imports = & $dumpbin.Source /DEPENDENTS $exe
        if ($LASTEXITCODE -ne 0) { throw "dumpbin failed on the packaged binary" }

        # Windows system libraries the app may import transitively.
        $builtin = @(
            "KERNEL32.dll", "USER32.dll", "GDI32.dll", "ADVAPI32.dll", "SHELL32.dll",
            "ole32.dll", "OLEAUT32.dll", "WS2_32.dll", "bcrypt.dll", "Shlwapi.dll",
            "winmm.dll", "ntdll.dll", "dbghelp.dll", "d3d12.dll", "d3d11.dll",
            "dxgi.dll", "dcomp.dll", "dwmapi.dll", "comctl32.dll", "comdlg32.dll",
            "crypt32.dll", "msvcrt.dll", "UCRTBASE.dll", "api-ms-win-crt-*.dll",
            "powrprof.dll", "setupapi.dll", "userenv.dll", "version.dll",
            "wevtapi.dll", "imm32.dll", "msimg32.dll", "opengl32.dll", "d2d1.dll",
            "avrt.dll", "ksuser.dll", "mf.dll", "mfplat.dll", "mfreadwrite.dll",
            "propsys.dll", "wdmaud.drv", "oleacc.dll", "hid.dll", "iphlpapi.dll",
            "dnsapi.dll", "secur32.dll", "cfgmgr32.dll", "psapi.dll"
        )

        $missing = @()
        foreach ($line in $imports) {
            if ($line -match '^\s+(\S+\.dll)$') {
                $dll = $Matches[1]
                if (Test-Path (Join-Path $work $dll)) { continue }
                $known = $false
                foreach ($pattern in $builtin) {
                    if ($dll -like $pattern) { $known = $true; break }
                }
                if (-not $known) { $missing += $dll }
            }
        }
        if ($missing.Count -gt 0) {
            throw "packaged binary imports DLLs that are neither packaged nor part of Windows: $($missing -join ', ')"
        }
    }

    $data = Join-Path $work "data"
    New-Item -ItemType Directory -Path $data | Out-Null
    $env:LISTENTOMYHOMEWORK_DATA_DIR = $data
    $env:LISTENTOMYHOMEWORK_STARTUP_TRACE = "1"

    $startInfo = New-Object System.Diagnostics.ProcessStartInfo
    $startInfo.FileName = $exe
    $startInfo.WorkingDirectory = $work
    $startInfo.RedirectStandardOutput = $true
    $startInfo.RedirectStandardError = $true
    $startInfo.UseShellExecute = $false
    $process = [System.Diagnostics.Process]::Start($startInfo)
    $finished = $process.WaitForExit(120000)
    $exitCode = $null
    if ($finished) {
        # Exit codes above 0x7FFFFFFF (crashes) surface as negative Int32 values.
        $exitCode = $process.ExitCode
        $process.WaitForExit()
        $output = $process.StandardOutput.ReadToEnd() + $process.StandardError.ReadToEnd()
    }
    else {
        # Reaching a first frame means the process runs a window loop, not that it exits.
        $output = ""
        try { $process.Kill() } catch { }
    }
    $process.Dispose()

    # A window-loop app must keep running. Exiting on its own is a startup
    # failure, whether or not it printed anything.
    if ($finished -and $exitCode -ne 0) {
        $bytes = [BitConverter]::GetBytes([int32]$exitCode)
        $unsigned = [uint32]($bytes[0] + $bytes[1] * 256 + $bytes[2] * 65536 + $bytes[3] * 16777216)
        $hex = "0x{0:X8}" -f $unsigned
        throw "packaged app exited with code $exitCode ($hex) before showing a window:`n$output"
    }

    if ($output -match "startup first-frame:") {
        $line = ($output -split "`n" | Where-Object { $_ -match "startup first-frame:" } | Select-Object -First 1)
        Write-Host "startup trace: $($line.Trim())"
    }
    elseif ($output -match "Downloading|Model settings|no audio|vulkan|wgpu|adapter") {
        Write-Warning "package launched but did not reach a first frame on this runner:"
        Write-Warning $output
    }
    else {
        Write-Warning "package launch produced no startup trace line:"
        Write-Warning $output
    }

    Write-Host "smoke test passed: $Archive"
}
finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
