# gen-assets.ps1 — generates MSIX asset PNGs.
#
# Creates three square PNG files sized per the MSIX spec:
#   Square44x44Logo.png, Square150x150Logo.png, StoreLogo.png (50x50)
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
        [string]$Letter = 'C',
        [string]$BgHex  = '#D97757',
        [string]$FgHex  = '#FFFFFF'
    )

    $bitmap   = New-Object System.Drawing.Bitmap($Size, $Size)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode     = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAlias

    # Transparent background.
    $graphics.Clear([System.Drawing.Color]::Transparent)

    # Parse hex colors.
    $bg = [System.Drawing.ColorTranslator]::FromHtml($BgHex)
    $fg = [System.Drawing.ColorTranslator]::FromHtml($FgHex)
    $bgBrush = New-Object System.Drawing.SolidBrush($bg)
    $fgBrush = New-Object System.Drawing.SolidBrush($fg)

    # Filled circle covering the bitmap.
    $graphics.FillEllipse($bgBrush, 0, 0, $Size, $Size)

    # Centered letter at ~60% of the canvas.
    $fontSize = [Math]::Round($Size * 0.6)
    $font = New-Object System.Drawing.Font('Segoe UI', $fontSize, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)

    $format = New-Object System.Drawing.StringFormat
    $format.Alignment     = [System.Drawing.StringAlignment]::Center
    $format.LineAlignment = [System.Drawing.StringAlignment]::Center

    $rect = New-Object System.Drawing.RectangleF(0, 0, $Size, $Size)
    $graphics.DrawString($Letter, $font, $fgBrush, $rect, $format)

    $bitmap.Save($OutPath, [System.Drawing.Imaging.ImageFormat]::Png)

    $font.Dispose(); $format.Dispose()
    $bgBrush.Dispose(); $fgBrush.Dispose()
    $graphics.Dispose(); $bitmap.Dispose()
}

# MSIX asset sizes (per Microsoft docs).
New-CircleLetterPng -Size 44  -OutPath (Join-Path $OutDir 'Square44x44Logo.png')
New-CircleLetterPng -Size 150 -OutPath (Join-Path $OutDir 'Square150x150Logo.png')
New-CircleLetterPng -Size 50  -OutPath (Join-Path $OutDir 'StoreLogo.png')

Write-Host "Generated 3 asset PNGs in: $OutDir" -ForegroundColor Green
Get-ChildItem $OutDir -Filter '*.png' | ForEach-Object {
    Write-Host ("  {0,-28} {1,6} bytes" -f $_.Name, $_.Length)
}
