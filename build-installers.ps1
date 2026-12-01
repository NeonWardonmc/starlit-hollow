# Builds the game and both installers into .\dist:
#   StarlitHollow-<version>.msi        (WiX Toolset 5: dotnet tool install --global wix --version 5.0.2)
#   StarlitHollow-Setup-<version>.exe  (Inno Setup 6: winget install JRSoftware.InnoSetup)
# Usage:  powershell -ExecutionPolicy Bypass -File .\build-installers.ps1
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
Write-Host "Building Starlit Hollow $version"

# A separate target folder, so a running copy of the game doesn't block the build.
cargo build --release --target-dir target/installer
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
$exe = (Resolve-Path "target\installer\release\starlit-hollow.exe").Path
New-Item -ItemType Directory -Force dist | Out-Null
$out = (Resolve-Path dist).Path

# Make the icon once: a glowing star, stored as a PNG inside an .ico.
$icon = Join-Path $PSScriptRoot "installer\icon.ico"
if (-not (Test-Path $icon)) {
    Add-Type -AssemblyName System.Drawing
    $s = 256
    $bmp = New-Object System.Drawing.Bitmap $s, $s
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = "AntiAlias"
    $g.FillEllipse((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 24, 20, 48))), 8, 8, 240, 240)
    for ($r = 110; $r -gt 40; $r -= 10) {
        $a = [int](60 - $r / 2)
        $g.FillEllipse((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb([Math]::Max($a, 8), 255, 220, 120))), 128 - $r, 128 - $r, 2 * $r, 2 * $r)
    }
    $pts = foreach ($i in 0..7) {
        $ang = [Math]::PI / 4 * $i - [Math]::PI / 2
        $len = if ($i % 2 -eq 0) { 100 } else { 30 }
        New-Object System.Drawing.PointF ([float](128 + $len * [Math]::Cos($ang))), ([float](128 + $len * [Math]::Sin($ang)))
    }
    $g.FillPolygon((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 255, 240, 170))), $pts)
    $g.FillEllipse([System.Drawing.Brushes]::White, 116, 116, 24, 24)
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $png = $ms.ToArray()
    $fs = [System.IO.File]::Create($icon)
    $w = New-Object System.IO.BinaryWriter $fs
    $w.Write([UInt16]0); $w.Write([UInt16]1); $w.Write([UInt16]1)            # header: 1 image
    $w.Write([byte]0); $w.Write([byte]0); $w.Write([byte]0); $w.Write([byte]0) # 256x256, no palette
    $w.Write([UInt16]1); $w.Write([UInt16]32); $w.Write([UInt32]$png.Length); $w.Write([UInt32]22)
    $w.Write($png); $w.Close()
    $g.Dispose(); $bmp.Dispose()
    Write-Host "Made installer\icon.ico"
}

# MSI
$wix = Join-Path $env:USERPROFILE ".dotnet\tools\wix.exe"
if (-not (Test-Path $wix)) { $wix = "wix" }
& $wix build installer\StarlitHollow.wxs -arch x64 `
    -d "Version=$version" -d "ExePath=$exe" -d "IconPath=$icon" `
    -o (Join-Path $out "StarlitHollow-$version.msi")
if ($LASTEXITCODE -ne 0) { throw "WiX build failed" }
Remove-Item (Join-Path $out "*.wixpdb") -ErrorAction SilentlyContinue

# Setup .exe
$iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw "Inno Setup (ISCC.exe) not found" }
& $iscc /Q "/DVersion=$version" "/DExePath=$exe" "/DIconPath=$icon" "/DOutDir=$out" installer\StarlitHollow.iss
if ($LASTEXITCODE -ne 0) { throw "Inno Setup build failed" }

Get-ChildItem dist | Format-Table Name, @{ n = "MB"; e = { [Math]::Round($_.Length / 1MB, 1) } }
