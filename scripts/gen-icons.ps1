#requires -Version 7.0
<#
.SYNOPSIS
    Draws the .ico files in "icons": the glyphs of the menu and one circle per palette color.

.DESCRIPTION
    Each file holds one image per menu icon size, so Windows never has to shrink a larger
    one. Every image is drawn for its size on a 16 x 16 grid. The files are committed; run
    this again after changing a drawing or the palette. src/logic/icon.rs draws the same
    circles for the user's own colors.
#>
[CmdletBinding()]
param([string]$Root = (Resolve-Path (Join-Path $PSScriptRoot '..')))

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

# 100, 125, 150, 175, 200, 250, 300 and 400% scaling; the same list as in src/logic/icon.rs.
$sizes = 16, 20, 24, 28, 32, 40, 48, 64
$icons = Join-Path $Root 'icons'
# "cache" without a leading dot: makeappx skips folders that start with one.
$cache = Join-Path $icons 'cache'
New-Item -ItemType Directory -Path $cache -Force | Out-Null

function New-Brush([string]$Hex) { [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml($Hex)) }

# Runs $Draw once per size with ($graphics, $unit), where 16 units are the full width.
function Write-Icon {
    param([string]$Path, [scriptblock]$Draw, [int[]]$Sizes = $script:sizes)
    $images = foreach ($size in $Sizes) {
        $bitmap = [Drawing.Bitmap]::new($size, $size)
        $g = [Drawing.Graphics]::FromImage($bitmap)
        $g.SmoothingMode = 'AntiAlias'
        $g.PixelOffsetMode = 'Half'      # whole coordinates are pixel edges
        & $Draw $g ([float]($size / 16))
        $png = [IO.MemoryStream]::new()
        $bitmap.Save($png, [Drawing.Imaging.ImageFormat]::Png)
        $g.Dispose(); $bitmap.Dispose()
        , $png.ToArray()
    }
    $file = [IO.MemoryStream]::new()
    $w = [IO.BinaryWriter]::new($file)
    foreach ($v in 0, 1, $Sizes.Count) { $w.Write([uint16]$v) }
    $offset = 6 + 16 * $Sizes.Count
    for ($i = 0; $i -lt $Sizes.Count; $i++) {
        $side = [byte]($Sizes[$i] % 256)      # 256 is stored as 0
        foreach ($v in $side, $side, 0, 0) { $w.Write([byte]$v) }
        foreach ($v in 1, 32) { $w.Write([uint16]$v) }
        foreach ($v in $images[$i].Length, $offset) { $w.Write([uint32]$v) }
        $offset += $images[$i].Length
    }
    foreach ($image in $images) { $w.Write([byte[]]$image) }
    [IO.File]::WriteAllBytes($Path, $file.ToArray())
}

function Add-RoundedBox($G, [float]$U, [string]$Hex, [float]$X, [float]$Y, [float]$Width, [float]$Height, [float]$Radius) {
    $d = 2 * $Radius * $U
    $l = $X * $U; $t = $Y * $U; $r = ($X + $Width) * $U - $d; $b = ($Y + $Height) * $U - $d
    $path = [Drawing.Drawing2D.GraphicsPath]::new()
    $path.AddArc($l, $t, $d, $d, 180, 90); $path.AddArc($r, $t, $d, $d, 270, 90)
    $path.AddArc($r, $b, $d, $d, 0, 90); $path.AddArc($l, $b, $d, $d, 90, 90)
    $path.CloseFigure()
    $G.FillPath((New-Brush $Hex), $path)
}

function New-Points([float]$U, [float[]]$Values) {
    , [Drawing.PointF[]]@(for ($i = 0; $i -lt $Values.Count; $i += 2) { [Drawing.PointF]::new($Values[$i] * $U, $Values[$i + 1] * $U) })
}

# The icon of the program files; 256 is for large views in File Explorer.
Write-Icon (Join-Path $icons 'claude-main.ico') -Sizes ($sizes + 256) {
    param($g, $u)
    $g.FillEllipse((New-Brush '#D97757'), 0, 0, 16 * $u, 16 * $u)
    # The letter C, drawn as an arc: text is blurry at 16 pixels.
    $pen = [Drawing.Pen]::new([Drawing.Color]::White, 2 * $u)
    $g.DrawArc($pen, [float](4.5 * $u), 4 * $u, 8 * $u, 8 * $u, 48, 264)
}

# A gear: eight teeth on a ring.
Write-Icon (Join-Path $icons 'settings.ico') {
    param($g, $u)
    $points = foreach ($tooth in 0..7) {
        $a = $tooth * [Math]::PI / 4
        foreach ($p in @(-0.25, 5.5), @(-0.17, 7.2), @(0.17, 7.2), @(0.25, 5.5), @(0.39, 5.5)) {
            8 + $p[1] * [Math]::Cos($a + $p[0]); 8 + $p[1] * [Math]::Sin($a + $p[0])
        }
    }
    $path = [Drawing.Drawing2D.GraphicsPath]::new('Alternate')
    $path.AddPolygon((New-Points $u $points))
    $path.AddEllipse([float](5.6 * $u), [float](5.6 * $u), [float](4.8 * $u), [float](4.8 * $u))
    $g.FillPath((New-Brush '#9AA0A6'), $path)
}

# "A newer version is available": an arrow up.
Write-Icon (Join-Path $icons 'update.ico') {
    param($g, $u)
    $g.FillEllipse((New-Brush '#2563EB'), $u, $u, 14 * $u, 14 * $u)
    $g.FillPolygon([Drawing.Brushes]::White, (New-Points $u @(8, 3.6, 12, 8, 9, 8, 9, 12, 7, 12, 7, 8, 4, 8)))
}

# Tools: a terminal window with a prompt.
Write-Icon (Join-Path $icons 'tools.ico') {
    param($g, $u)
    Add-RoundedBox $g $u '#475569' 1 2 14 12 2
    $pen = [Drawing.Pen]::new([Drawing.Color]::White, [float](1.6 * $u))
    $g.DrawLines($pen, (New-Points $u @(4, 5, 7, 8, 4, 11)))
    $g.FillRectangle([Drawing.Brushes]::White, 8 * $u, 10 * $u, 4 * $u, [float](1.5 * $u))
}

# Other projects: a folder.
Write-Icon (Join-Path $icons 'projects.ico') {
    param($g, $u)
    Add-RoundedBox $g $u '#C98F1F' 1 2 7 7 1.2
    Add-RoundedBox $g $u '#C98F1F' 1 3.5 14 6.5 1.2
    Add-RoundedBox $g $u '#F2BC4B' 1 5 14 9 1.2
}

$palette = (Get-Content (Join-Path $Root 'config.json') -Raw | ConvertFrom-Json).coloring.palette
foreach ($hex in $palette) {
    Write-Icon (Join-Path $cache "color_$($hex.TrimStart('#').ToUpper()).ico") {
        param($g, $u)
        $g.FillEllipse((New-Brush $hex), [float](1.5 * $u), [float](1.5 * $u), 13 * $u, 13 * $u)
    }
}
Write-Host "Icons drawn in ${icons}: 5 glyphs, $($palette.Count) circles" -ForegroundColor Green
