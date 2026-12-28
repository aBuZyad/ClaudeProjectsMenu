# gen-assets.ps1 — generates MSIX asset PNGs.
#
# Creates the square PNG files of the MSIX spec:
#   Square44x44Logo.png, Square150x150Logo.png, StoreLogo.png (50x50)
# and the 44x44 logo once more per icon size ("targetsize"), with and without a backplate.
# Windows shows it beside "Claude Projects" in the menu, and shrinks the 44x44 one badly.
# build.ps1 runs makepri, which lets Windows find these variants.
#
# The design is a filled circle in Claude's brand orange (#D97757) with a white
# letter "C" centered. It's a placeholder — replace with a real logo if desired.

[CmdletBinding()]
param(
    [string]$OutDir = (Join-Path $PSScriptRoot '..\package\Assets')
)

$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Drawing

if (-not (Test-Path $OutDir)) {
    New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
}

function New-CircleLetterPng {
    param(
        [int]   $Size,
        [string]$OutPath,
        [string]$BgHex  = '#D97757',
        [string]$FgHex  = '#FFFFFF'
    )

    $bitmap   = New-Object System.Drawing.Bitmap($Size, $Size)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode     = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.PixelOffsetMode   = [System.Drawing.Drawing2D.PixelOffsetMode]::Half

    # Transparent background.
    $graphics.Clear([System.Drawing.Color]::Transparent)

    # Parse hex colors.
    $bg = [System.Drawing.ColorTranslator]::FromHtml($BgHex)
    $fg = [System.Drawing.ColorTranslator]::FromHtml($FgHex)
    $bgBrush = New-Object System.Drawing.SolidBrush($bg)

    # Filled circle covering the bitmap.
    $graphics.FillEllipse($bgBrush, 0, 0, $Size, $Size)

    # The letter C, drawn as an arc: text is blurry at 16 pixels.
    $u = $Size / 16
    $pen = New-Object System.Drawing.Pen($fg, [float](2 * $u))
    $graphics.DrawArc($pen, [float](4.5 * $u), [float](4 * $u), [float](8 * $u), [float](8 * $u), 48, 264)

    $bitmap.Save($OutPath, [System.Drawing.Imaging.ImageFormat]::Png)

    $pen.Dispose(); $bgBrush.Dispose()
    $graphics.Dispose(); $bitmap.Dispose()
}

# MSIX asset sizes (per Microsoft docs).
New-CircleLetterPng -Size 44  -OutPath (Join-Path $OutDir 'Square44x44Logo.png')
New-CircleLetterPng -Size 150 -OutPath (Join-Path $OutDir 'Square150x150Logo.png')
New-CircleLetterPng -Size 50  -OutPath (Join-Path $OutDir 'StoreLogo.png')

foreach ($size in 16, 20, 24, 28, 32, 40, 48, 64, 256) {
    foreach ($form in '', '_altform-unplated', '_altform-lightunplated') {
        New-CircleLetterPng -Size $size -OutPath (Join-Path $OutDir "Square44x44Logo.targetsize-$size$form.png")
    }
}

Write-Host "Generated the asset PNGs in: $OutDir" -ForegroundColor Green
Get-ChildItem $OutDir -Filter '*.png' | ForEach-Object {
    Write-Host ("  {0,-56} {1,6} bytes" -f $_.Name, $_.Length)
}
