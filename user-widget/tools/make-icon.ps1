# Generates app.ico (the exe icon): a dark rounded tile with a small pulse line.
# Usage: powershell -File tools\make-icon.ps1 <output.ico>
param([string]$Out = "app.ico")

Add-Type -AssemblyName System.Drawing

function New-Png([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap $size, $size
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $g.Clear([System.Drawing.Color]::Transparent)

    $r = [single]($size * 0.22)
    $d = $r * 2
    $w = [single]($size - 1)
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $path.AddArc(0, 0, $d, $d, 180, 90)
    $path.AddArc($w - $d, 0, $d, $d, 270, 90)
    $path.AddArc($w - $d, $w - $d, $d, $d, 0, 90)
    $path.AddArc(0, $w - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    $g.FillPath((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 28, 28, 30))), $path)

    $pen = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(255, 118, 214, 135)), ([single][Math]::Max(1.5, $size * 0.09))
    $pen.LineJoin = 'Round'; $pen.StartCap = 'Round'; $pen.EndCap = 'Round'
    $s = [single]$size
    $pts = @(
        (New-Object System.Drawing.PointF ($s * 0.14), ($s * 0.56)),
        (New-Object System.Drawing.PointF ($s * 0.34), ($s * 0.56)),
        (New-Object System.Drawing.PointF ($s * 0.44), ($s * 0.28)),
        (New-Object System.Drawing.PointF ($s * 0.56), ($s * 0.76)),
        (New-Object System.Drawing.PointF ($s * 0.66), ($s * 0.48)),
        (New-Object System.Drawing.PointF ($s * 0.86), ($s * 0.48))
    )
    $g.DrawLines($pen, [System.Drawing.PointF[]]$pts)
    $g.Dispose()

    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    return ,$ms.ToArray()
}

$sizes = 16, 20, 24, 32, 48, 64, 256
$images = foreach ($s in $sizes) { ,(New-Png $s) }

$fs = [System.IO.File]::Create((Join-Path (Get-Location) $Out))
$bw = New-Object System.IO.BinaryWriter $fs
$bw.Write([uint16]0); $bw.Write([uint16]1); $bw.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $s = $sizes[$i]; $len = $images[$i].Length
    $bw.Write([byte]($(if ($s -ge 256) { 0 } else { $s })))
    $bw.Write([byte]($(if ($s -ge 256) { 0 } else { $s })))
    $bw.Write([byte]0); $bw.Write([byte]0)
    $bw.Write([uint16]1); $bw.Write([uint16]32)
    $bw.Write([uint32]$len); $bw.Write([uint32]$offset)
    $offset += $len
}
foreach ($img in $images) { $bw.Write([byte[]]$img) }
$bw.Close()
Write-Output "Wrote $Out"
