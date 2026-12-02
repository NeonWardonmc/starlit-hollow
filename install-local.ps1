# Builds the Setup .exe from this folder and installs it straight over the
# Starlit Hollow already on this PC: no uninstall needed. It keeps the same
# folder and the same "just for me" / "everyone" choice, closes the game if
# it's running, and starts the new version when it's done. Saves aren't touched.
# Usage:  powershell -ExecutionPolicy Bypass -File .\install-local.ps1
#         add -NoBuild to install the Setup .exe already in .\dist
param([switch]$NoBuild)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
if (-not $NoBuild) {
    & "$PSScriptRoot\build-installers.ps1"
}
$setup = Join-Path $PSScriptRoot "dist\StarlitHollow-Setup-$version.exe"
if (-not (Test-Path $setup)) { throw "Not found: $setup (run without -NoBuild)" }

Write-Host "Installing Starlit Hollow $version over the current install..."
$p = Start-Process -FilePath $setup -ArgumentList "/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS" -PassThru -Wait
if ($p.ExitCode -ne 0) { throw "The installer stopped with code $($p.ExitCode)" }
Write-Host "Done: Starlit Hollow $version is installed."
