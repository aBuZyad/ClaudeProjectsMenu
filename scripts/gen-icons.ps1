#requires -Version 7.0
<#
.SYNOPSIS
    Generates the ICO files consumed by the shell extension at runtime.

.DESCRIPTION
    Creates two classes of icons under `<root>/icons`:
      1. Branded glyphs:
         - claude-main.ico        — the "Claude Projects" cascade header
         - settings.ico           — gear
         - update.ico             — "a newer version is available"
         - tools.ico              — "Tools"
         - projects.ico           — folder, for "Other projects"
      2. Palette colored circles (one per palette color, under `icons/.cache/`):
         - color_<HEX>_<size>.ico — filled circle with thin outline

    All ICOs are written as proper ICO containers with a PNG payload inside
    (Windows 11 high-DPI compatible — unlike Icon.FromHandle().Save() which
    produces BMP-based ICOs that alias badly at small sizes).
#>

[CmdletBinding()]
param(
    [string]$Root     = (Resolve-Path (Join-Path $PSScriptRoot '..')),
    [int]   $IconSize = 32
)

$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Drawing

$iconsDir = Join-Path $Root 'icons'
# "cache" without leading dot — makeappx skips dot-prefixed folders when packing.
$cacheDir = Join-Path $iconsDir 'cache'
if (-not (Test-Path $iconsDir)) { New-Item -ItemType Directory -Path $iconsDir -Force | Out-Null }
if (-not (Test-Path $cacheDir)) { New-Item -ItemType Directory -Path $cacheDir -Force | Out-Null }

function Write-IcoWithPng {
    # Wraps PNG bytes into an ICO container and writes it to disk.
    param(
        [byte[]]$PngBytes,
        [int]   $Size,
        [string]$OutPath
    )
    $ico = New-Object System.IO.MemoryStream
    $bw  = New-Object System.IO.BinaryWriter($ico)

    # ICONDIR (6 bytes): reserved, type=1 (ICO), image count=1
    $bw.Write([UInt16]0)
    $bw.Write([UInt16]1)
    $bw.Write([UInt16]1)

    # ICONDIRENTRY (16 bytes)
    $wByte = if ($Size -ge 256) { 0 } else { [Byte]$Size }
    $bw.Write([Byte]$wByte)               # width  (0 means 256)
    $bw.Write([Byte]$wByte)               # height (0 means 256)
    $bw.Write([Byte]0)                    # color palette count
    $bw.Write([Byte]0)                    # reserved
    $bw.Write([UInt16]1)                  # planes
    $bw.Write([UInt16]32)                 # bits per pixel
    $bw.Write([UInt32]$PngBytes.Length)   # payload size
    $bw.Write([UInt32]22)                 # offset to payload (6 + 16)

    # Payload: the PNG bytes
    $bw.Write($PngBytes)

    [System.IO.File]::WriteAllBytes($OutPath, $ico.ToArray())
    $bw.Dispose(); $ico.Dispose()
}

function New-CircleIco {
    # Solid colored circle with a thin outline, size x size, written as ICO.
    param(
        [string]$HexColor,
        [string]$OutPath,
        [int]   $Size
    )
    $bitmap   = New-Object System.Drawing.Bitmap($Size, $Size)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.Clear([System.Drawing.Color]::Transparent)

    $color = [System.Drawing.ColorTranslator]::FromHtml($HexColor)
    $brush = New-Object System.Drawing.SolidBrush($color)
    $graphics.FillEllipse($brush, 1, 1, $Size - 2, $Size - 2)

    # Thin dark outline for contrast on light backgrounds.
    $outline = [System.Drawing.Color]::FromArgb(120, 0, 0, 0)
    $pen = New-Object System.Drawing.Pen($outline, 1)
    $graphics.DrawEllipse($pen, 1, 1, $Size - 2, $Size - 2)

    $ms = New-Object System.IO.MemoryStream
    $bitmap.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    Write-IcoWithPng -PngBytes $ms.ToArray() -Size $Size -OutPath $OutPath

    $ms.Dispose(); $pen.Dispose(); $brush.Dispose()
    $graphics.Dispose(); $bitmap.Dispose()
}

function New-LetterIco {
    # Colored circle background with a white letter centered on top. Used for the
    # main "Claude Projects" cascade header icon.
    param(
        [string]$Letter,
        [string]$BgHex,
        [string]$OutPath,
        [int]   $Size,
        [string]$FgHex = '#FFFFFF'
    )
    $bitmap   = New-Object System.Drawing.Bitmap($Size, $Size)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode     = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAlias
    $graphics.Clear([System.Drawing.Color]::Transparent)

    $bg = [System.Drawing.ColorTranslator]::FromHtml($BgHex)
    $fg = [System.Drawing.ColorTranslator]::FromHtml($FgHex)
    $bgBrush = New-Object System.Drawing.SolidBrush($bg)
    $fgBrush = New-Object System.Drawing.SolidBrush($fg)

    $graphics.FillEllipse($bgBrush, 0, 0, $Size, $Size)

    $fontSize = [Math]::Round($Size * 0.6)
    $font = New-Object System.Drawing.Font('Segoe UI', $fontSize, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
    $fmt = New-Object System.Drawing.StringFormat
    $fmt.Alignment     = [System.Drawing.StringAlignment]::Center
    $fmt.LineAlignment = [System.Drawing.StringAlignment]::Center
    $rect = New-Object System.Drawing.RectangleF(0, 0, $Size, $Size)
    $graphics.DrawString($Letter, $font, $fgBrush, $rect, $fmt)

    $ms = New-Object System.IO.MemoryStream
    $bitmap.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    Write-IcoWithPng -PngBytes $ms.ToArray() -Size $Size -OutPath $OutPath

    $ms.Dispose(); $font.Dispose(); $fmt.Dispose()
    $bgBrush.Dispose(); $fgBrush.Dispose()
    $graphics.Dispose(); $bitmap.Dispose()
}

function New-GearIco {
    # Minimal gear glyph for the Settings item.
    param([string]$OutPath, [int]$Size, [string]$HexColor = '#9aa0a6')
    $bitmap   = New-Object System.Drawing.Bitmap($Size, $Size)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.Clear([System.Drawing.Color]::Transparent)

    $color = [System.Drawing.ColorTranslator]::FromHtml($HexColor)
    $brush = New-Object System.Drawing.SolidBrush($color)

    # Outer gear ring (simple stylization: large circle minus a hole).
    $graphics.FillEllipse($brush, 2, 2, $Size - 4, $Size - 4)

    # Inner hole via transparency
    $hole = [Math]::Round($Size * 0.38)
    $cx = [Math]::Round(($Size - $hole) / 2)
    $holeBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::Transparent)
    # Draw a transparent center ellipse using CompositingMode = SourceCopy.
    $graphics.CompositingMode = [System.Drawing.Drawing2D.CompositingMode]::SourceCopy
    $graphics.FillEllipse($holeBrush, $cx, $cx, $hole, $hole)

    $ms = New-Object System.IO.MemoryStream
    $bitmap.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    Write-IcoWithPng -PngBytes $ms.ToArray() -Size $Size -OutPath $OutPath

    $ms.Dispose(); $brush.Dispose(); $holeBrush.Dispose()
    $graphics.Dispose(); $bitmap.Dispose()
}

function New-FolderIco {
    param([string]$OutPath, [int]$Size, [string]$HexColor = '#E0A83B')
    $bitmap   = New-Object System.Drawing.Bitmap($Size, $Size)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.Clear([System.Drawing.Color]::Transparent)
    $brush = New-Object System.Drawing.SolidBrush([System.Drawing.ColorTranslator]::FromHtml($HexColor))

    # The tab, then the body below it.
    $u = $Size / 16.0
    $graphics.FillRectangle($brush, [float](1.5 * $u), [float](2.5 * $u), [float](6 * $u), [float](3 * $u))
    $graphics.FillRectangle($brush, [float](1.5 * $u), [float](4.5 * $u), [float](13 * $u), [float](9 * $u))

    $ms = New-Object System.IO.MemoryStream
    $bitmap.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    Write-IcoWithPng -PngBytes $ms.ToArray() -Size $Size -OutPath $OutPath
    $ms.Dispose(); $brush.Dispose(); $graphics.Dispose(); $bitmap.Dispose()
}

# --- Read palette from config.json ------------------------------------------

$configPath = Join-Path $Root 'config.json'
$palette = @('#E74C3C','#27AE60','#00BFFF','#7CFC00','#FF8C00','#9B59B6',
             '#F1C40F','#1ABC9C','#E67E22','#3498DB','#E91E63','#795548',
             '#00CED1','#FF6347','#4169E1','#32CD32')
if (Test-Path $configPath) {
    $cfg = Get-Content $configPath -Raw | ConvertFrom-Json
    if ($cfg.coloring.palette) { $palette = $cfg.coloring.palette }
    if ($cfg.coloring.iconSize) { $IconSize = [int]$cfg.coloring.iconSize }
}

# --- Generate glyphs --------------------------------------------------------

$mainIco     = Join-Path $iconsDir 'claude-main.ico'
$settingsIco = Join-Path $iconsDir 'settings.ico'
$updateIco   = Join-Path $iconsDir 'update.ico'
$toolsIco    = Join-Path $iconsDir 'tools.ico'
$projectsIco = Join-Path $iconsDir 'projects.ico'

if (-not (Test-Path $mainIco)) {
    New-LetterIco -Letter 'C' -BgHex '#D97757' -OutPath $mainIco -Size $IconSize
}
if (-not (Test-Path $settingsIco)) {
    New-GearIco -OutPath $settingsIco -Size $IconSize
}
if (-not (Test-Path $updateIco)) {
    New-LetterIco -Letter ([string][char]0x2191) -BgHex '#2563EB' -OutPath $updateIco -Size $IconSize
}
if (-not (Test-Path $toolsIco)) {
    New-LetterIco -Letter '>' -BgHex '#475569' -OutPath $toolsIco -Size $IconSize
}
if (-not (Test-Path $projectsIco)) {
    New-FolderIco -OutPath $projectsIco -Size $IconSize
}

# --- Generate palette circles ----------------------------------------------

$count = 0
foreach ($hex in $palette) {
    $safe = ($hex.TrimStart('#')).ToUpper()
    $out  = Join-Path $cacheDir ("color_{0}_{1}.ico" -f $safe, $IconSize)
    if (-not (Test-Path $out)) {
        New-CircleIco -HexColor $hex -OutPath $out -Size $IconSize
        $count++
    }
}

Write-Host "Icons generated in: $iconsDir" -ForegroundColor Green
Write-Host "  main:     claude-main.ico"
Write-Host "  settings: settings.ico"
Write-Host "  palette:  $count new color .ico files in .cache\ (out of $($palette.Count) total)"
