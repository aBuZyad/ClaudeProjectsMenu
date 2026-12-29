# gen-assets.ps1 — generates MSIX asset PNGs.
#
# Creates the square PNG files of the MSIX spec:
#   Square44x44Logo.png, Square150x150Logo.png, StoreLogo.png (50x50)
# and the 44x44 logo once more per icon size ("targetsize"), with and without a backplate.
# Windows shows it beside "Clickzy" in the menu, and shrinks the 44x44 one badly.
# build.ps1 runs makepri, which lets Windows find these variants.
#
# The drawing is in logo.ps1.

[CmdletBinding()]
param(
    [string]$OutDir = (Join-Path $PSScriptRoot '..\package\Assets')
)

$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Drawing

if (-not (Test-Path $OutDir)) {
    New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
}

. (Join-Path $PSScriptRoot 'logo.ps1')

function New-LogoPng([int]$Size, [string]$OutPath) {
    $bitmap = New-Object System.Drawing.Bitmap($Size, $Size)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode   = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half
    Add-Logo $graphics $Size
    $bitmap.Save($OutPath, [System.Drawing.Imaging.ImageFormat]::Png)
    $graphics.Dispose(); $bitmap.Dispose()
}

# MSIX asset sizes (per Microsoft docs).
New-LogoPng -Size 44  -OutPath (Join-Path $OutDir 'Square44x44Logo.png')
New-LogoPng -Size 150 -OutPath (Join-Path $OutDir 'Square150x150Logo.png')
New-LogoPng -Size 50  -OutPath (Join-Path $OutDir 'StoreLogo.png')

foreach ($size in 16, 20, 24, 28, 32, 40, 48, 64, 256) {
    foreach ($form in '', '_altform-unplated', '_altform-lightunplated') {
        New-LogoPng -Size $size -OutPath (Join-Path $OutDir "Square44x44Logo.targetsize-$size$form.png")
    }
}

Write-Host "Generated the asset PNGs in: $OutDir" -ForegroundColor Green
Get-ChildItem $OutDir -Filter '*.png' | ForEach-Object {
    Write-Host ("  {0,-56} {1,6} bytes" -f $_.Name, $_.Length)
}
