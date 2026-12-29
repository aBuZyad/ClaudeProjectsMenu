# The logo of Clickzy: a mouse with its right button lit, on a violet tile. Used by
# gen-assets.ps1 and gen-icons.ps1. Every edge is placed on whole pixels of the given
# size, so the logo stays sharp in the menu, where it is only 16 pixels wide.

function Add-Logo($G, [int]$Size) {
    $violet = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#4338E0'))
    $yellow = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#FFC629'))
    $white  = [Drawing.Brushes]::White

    $d = [float](0.46 * $Size); $e = $Size - $d
    $tile = [Drawing.Drawing2D.GraphicsPath]::new()
    $tile.AddArc(0, 0, $d, $d, 180, 90);   $tile.AddArc($e, 0, $d, $d, 270, 90)
    $tile.AddArc($e, $e, $d, $d, 0, 90);   $tile.AddArc(0, $e, $d, $d, 90, 90)
    $tile.CloseFigure()
    $G.FillPath($violet, $tile)

    $left   = [int][Math]::Round(0.21 * $Size);  $right  = $Size - $left
    $top    = [int][Math]::Round(0.13 * $Size);  $bottom = $Size - $top
    $middle = $Size / 2
    $split  = [int][Math]::Round(0.45 * $Size)                       # lower edge of the buttons
    $half   = [Math]::Max(1, [int][Math]::Floor($Size / 32))         # half the gap between them
    $body   = $split + [Math]::Max(1, [int][Math]::Round($Size / 16))
    $width  = $right - $left

    # The buttons: an arc from the outer side to the gap, then straight down.
    $rx = $width / 2; $ry = [Math]::Min($rx, $split - $top)
    $sweep = [float](90 - [Math]::Asin($half / $rx) * 180 / [Math]::PI)
    foreach ($button in @(180, $left, ($middle - $half), $white), @((360 - $sweep), $right, ($middle + $half), $yellow)) {
        $start, $outer, $inner, $brush = $button
        $path = [Drawing.Drawing2D.GraphicsPath]::new()
        $path.AddArc([float]$left, [float]$top, [float]$width, [float](2 * $ry), [float]$start, $sweep)
        if ($outer -eq $left) {
            $path.AddLine([float]$inner, [float]$split, [float]$outer, [float]$split)
        } else {
            $path.AddLine([float]$outer, [float]$split, [float]$inner, [float]$split)
        }
        $path.CloseFigure()
        $G.FillPath($brush, $path)
    }

    $ry = [Math]::Min($rx, $bottom - $body)
    $path = [Drawing.Drawing2D.GraphicsPath]::new()
    $path.AddLine([float]$left, [float]$body, [float]$right, [float]$body)
    $path.AddArc([float]$left, [float]($bottom - 2 * $ry), [float]$width, [float](2 * $ry), 0, 180)
    $path.CloseFigure()
    $G.FillPath($white, $path)
}
