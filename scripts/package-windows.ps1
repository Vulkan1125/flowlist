# Stage both Windows executables and build one installer for x64 and ARM64.
#
# Usage:
#   scripts/package-windows.ps1 -X64 <path> -Arm64 <path>
#
# Inno Setup 6.3+ must be installed. Set -Iscc to override the default path.
# The result is dist\Flowlist-<version>-windows-setup.exe.

param(
    [Parameter(Mandatory = $true)][string]$X64,
    [Parameter(Mandatory = $true)][string]$Arm64,
    [string]$Iscc = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$stage = Join-Path $root "dist\windows\stage"

if (-not $Iscc) {
    $Iscc = Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"
}
if (-not (Test-Path $Iscc)) {
    throw "Inno Setup 6 was not found at $Iscc. Install it from https://jrsoftware.org/isinfo.php or pass -Iscc."
}

$versionLine = Select-String -Path (Join-Path $root "Cargo.toml") -Pattern '^version = "(.*)"' |
    Select-Object -First 1
if (-not $versionLine) {
    throw "Could not read the workspace version from Cargo.toml."
}
$version = $versionLine.Matches[0].Groups[1].Value

New-Item -ItemType Directory -Force (Join-Path $stage "x64"), (Join-Path $stage "arm64") | Out-Null
Copy-Item (Resolve-Path $X64) (Join-Path $stage "x64\flowlist.exe") -Force
Copy-Item (Resolve-Path $Arm64) (Join-Path $stage "arm64\flowlist.exe") -Force

& $Iscc "/DVersion=$version" (Join-Path $root "packaging\windows\flowlist.iss")
if ($LASTEXITCODE -ne 0) {
    throw "Inno Setup failed with exit code $LASTEXITCODE."
}

Write-Host "wrote $(Join-Path $root "dist\Flowlist-$version-windows-setup.exe")"
