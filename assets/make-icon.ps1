# Draws Byte's app logo from its Sculta 3D render (assets\body.png) and packs every
# Windows icon size into icon.ico (+ icon-256.png for the window icon).
#   powershell -ExecutionPolicy Bypass -File D:\rustiii\desktop-pet\assets\make-icon.ps1
Add-Type -AssemblyName System.Drawing
$ErrorActionPreference = 'Stop'
$dir = $PSScriptRoot
$bodySprite = [System.Drawing.Bitmap]::FromFile((Join-Path $dir 'body.png'))

# Byte's calm green, slightly lifted (same as the app's sprite tint).
$Mood = @{ R = 87; G = 209; B = 159 }
function C([int]$a, [int]$r, [int]$g, [int]$b) { [System.Drawing.Color]::FromArgb($a, $r, $g, $b) }

function New-RoundedRect([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath; $d = $r * 2
    $p.AddArc($x, $y, $d, $d, 180, 90); $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90); $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $p.CloseFigure(); return $p
}
function Pen([System.Drawing.Color]$c, [float]$w) { $p = New-Object System.Drawing.Pen($c, $w); $p.StartCap = 'Round'; $p.EndCap = 'Round'; $p.LineJoin = 'Round'; $p }
function Hash([int]$i) { $x = [math]::Sin($i * 12.9898 + 78.233) * 43758.547; $x - [math]::Floor($x) }

function Render-Icon([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'; $g.InterpolationMode = 'HighQualityBicubic'
    $g.Clear([System.Drawing.Color]::Transparent)
    $s = $size / 256.0; $small = $size -le 32

    # Tile: deep night-blue rounded square.
    $pad = if ($small) { 0.5 } else { 8 * $s }
    $tile = New-RoundedRect $pad $pad ($size - 2 * $pad) ($size - 2 * $pad) (54 * $s)
    $bg = New-Object System.Drawing.Drawing2D.LinearGradientBrush((New-Object System.Drawing.PointF(0, 0)), (New-Object System.Drawing.PointF(0, $size)), (C 255 52 58 110), (C 255 26 29 54))
    $g.FillPath($bg, $tile)
    $g.SetClip($tile)

    $cx = 128 * $s; $cy = 150 * $s; $r = 82 * $s

    # Shadow.
    $g.FillEllipse((New-Object System.Drawing.SolidBrush((C 90 0 0 0))), $cx - $r * 0.85, $cy + $r * 0.86, $r * 1.7, $r * 0.28)

    $root = C 255 ([int]($Mood.R * 0.62)) ([int]($Mood.G * 0.62)) ([int]($Mood.B * 0.62))
    $tip = C 255 ([int]($Mood.R + (255 - $Mood.R) * 0.12)) ([int]($Mood.G + (255 - $Mood.G) * 0.12)) ([int]($Mood.B + (255 - $Mood.B) * 0.12))

    # Antenna (behind the body).
    $ant = Pen $root ([math]::Max(1.2, 7 * $s))
    $g.DrawBezier($ant, ($cx + 10 * $s), ($cy - $r + 8 * $s), ($cx + 4 * $s), ($cy - $r - 20 * $s), ($cx + 20 * $s), ($cy - $r - 30 * $s), ($cx + 32 * $s), ($cy - $r - 38 * $s))
    $bx = $cx + 32 * $s; $by = $cy - $r - 38 * $s; $br = [math]::Max(1.5, 12 * $s)
    if (-not $small) { $g.FillEllipse((New-Object System.Drawing.SolidBrush((C 90 120 255 195))), $bx - $br * 2, $by - $br * 2, $br * 4, $br * 4) }
    $g.FillEllipse((New-Object System.Drawing.SolidBrush((C 255 140 255 205))), $bx - $br, $by - $br, $br * 2, $br * 2)

    # Fur ring behind the body.
    if (-not $small) {
        for ($i = 0; $i -lt 90; $i++) {
            $a = ($i + (Hash $i) * 0.6) / 90 * 2 * [math]::PI
            $nx = [math]::Cos($a); $ny = [math]::Sin($a)
            $len = (10 + (Hash ($i + 300)) * 12) * $s
            $x0 = $cx + $nx * $r * 0.9; $y0 = $cy + $ny * $r * 0.9
            $g.DrawLine((Pen $root ((4.6 - (Hash ($i + 500)) * 1.6) * $s)), $x0, $y0, $x0 + $nx * $len * 0.6, $y0 + $ny * $len * 0.6)
            $g.DrawLine((Pen $tip (3 * $s)), $x0 + $nx * $len * 0.55, $y0 + $ny * $len * 0.55, $x0 + $nx * $len, $y0 + $ny * $len)
        }
    }

    # Body: the Sculta 3D render tinted green (multiply), or a shaded circle at tiny sizes.
    $bodyRect = New-Object System.Drawing.RectangleF(($cx - $r * 1.03), ($cy - $r * 1.03 * $bodySprite.Height / $bodySprite.Width), ($r * 2.06), ($r * 2.06 * $bodySprite.Height / $bodySprite.Width))
    if ($size -ge 40) {
        $cm = New-Object System.Drawing.Imaging.ColorMatrix
        $cm.Matrix00 = $Mood.R / 255.0; $cm.Matrix11 = $Mood.G / 255.0; $cm.Matrix22 = $Mood.B / 255.0; $cm.Matrix33 = 1; $cm.Matrix44 = 1
        $ia = New-Object System.Drawing.Imaging.ImageAttributes; $ia.SetColorMatrix($cm)
        $dest = [System.Drawing.Rectangle]::Round($bodyRect)
        $g.DrawImage($bodySprite, $dest, 0, 0, $bodySprite.Width, $bodySprite.Height, [System.Drawing.GraphicsUnit]::Pixel, $ia)
    } else {
        $path = New-Object System.Drawing.Drawing2D.GraphicsPath; $path.AddEllipse($bodyRect)
        $pgb = New-Object System.Drawing.Drawing2D.PathGradientBrush($path)
        $pgb.CenterPoint = New-Object System.Drawing.PointF(($cx - $r * 0.3), ($cy - $r * 0.4))
        $pgb.CenterColor = C 255 150 240 200; $pgb.SurroundColors = @((C 255 40 140 100))
        $g.FillEllipse($pgb, $bodyRect)
    }

    # Head tuft.
    if (-not $small) {
        for ($k = 0; $k -lt 6; $k++) {
            $sp = ($k - 2.5) * 0.28
            $x0 = $cx - 14 * $s + $sp * 22 * $s; $y0 = $cy - $r * 0.9
            $dx = [math]::Sin($sp) * 30 * $s; $dy = -[math]::Cos($sp) * 30 * $s
            $curl = if ($k % 2 -eq 0) { 6 * $s } else { -6 * $s }
            $g.DrawBezier((Pen $root (5 * $s)), $x0, $y0, ($x0 + $dx * 0.4 + $curl), ($y0 + $dy * 0.4), ($x0 + $dx * 0.8 + $curl), ($y0 + $dy * 0.8), ($x0 + $dx), ($y0 + $dy))
        }
    }

    # Soft belly glow and shine.
    if (-not $small) {
        for ($i = 0; $i -lt 6; $i++) {
            $k = 1 - $i / 6.0
            $g.FillEllipse((New-Object System.Drawing.SolidBrush((C 7 255 255 255))), ($cx - $r * 0.55 * $k), ($cy + $r * 0.36 - $r * 0.4 * $k), ($r * 1.1 * $k), ($r * 0.8 * $k))
        }
    }

    # Face: big eyes looking up-right, glints, smile, cheeks.
    $ink = C 255 34 30 48
    foreach ($side in -1, 1) {
        $ex = $cx + $side * $r * 0.36; $ey = $cy - $r * 0.12
        $ew = $r * 0.21; $eh = $r * 0.25
        $g.FillEllipse([System.Drawing.Brushes]::White, $ex - $ew, $ey - $eh, $ew * 2, $eh * 2)
        $g.DrawEllipse((Pen $ink ([math]::Max(0.8, 2.6 * $s))), $ex - $ew, $ey - $eh, $ew * 2, $eh * 2)
        $pr = $r * 0.11; $px = $ex + $r * 0.035; $py = $ey - $r * 0.03
        $g.FillEllipse((New-Object System.Drawing.SolidBrush($ink)), $px - $pr, $py - $pr, $pr * 2, $pr * 2)
        if ($size -ge 24) { $gr = $pr * 0.4; $g.FillEllipse([System.Drawing.Brushes]::White, $px - $pr * 0.35 - $gr, $py - $pr * 0.4 - $gr, $gr * 2, $gr * 2) }
        if (-not $small) { $g.FillEllipse((New-Object System.Drawing.SolidBrush((C 120 255 120 150))), ($cx + $side * $r * 0.6 - $r * 0.14), ($cy + $r * 0.18 - $r * 0.085), ($r * 0.28), ($r * 0.17)) }
    }
    $mw = $r * 0.22
    $g.DrawArc((Pen $ink ([math]::Max(1.1, 5 * $s))), ($cx - $mw), ($cy + $r * 0.33 - $mw - $r * 0.12), ($mw * 2), ($mw * 2), 25, 130)

    $g.ResetClip(); $g.Dispose()
    if ($size -eq 256) { $bmp.Save((Join-Path $dir 'icon-256.png'), [System.Drawing.Imaging.ImageFormat]::Png) }
    $bytes = if ($size -ge 256) { ConvertTo-Png $bmp } else { ConvertTo-Dib $bmp }
    $bmp.Dispose()
    return , $bytes
}

function ConvertTo-Png($bmp) { $ms = New-Object System.IO.MemoryStream; $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png); return , $ms.ToArray() }

# Classic icon entry (BITMAPINFOHEADER + bottom-up BGRA + empty AND mask): readable by every Windows API.
function ConvertTo-Dib($bmp) {
    $n = $bmp.Width
    $data = $bmp.LockBits((New-Object System.Drawing.Rectangle(0, 0, $n, $n)), 'ReadOnly', [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $stride = $data.Stride; $raw = New-Object byte[] ($stride * $n)
    [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $raw, 0, $raw.Length); $bmp.UnlockBits($data)
    $maskRow = [int]([math]::Ceiling($n / 32.0) * 4); $xor = $n * $n * 4; $and = $maskRow * $n
    $ms = New-Object System.IO.MemoryStream; $w = New-Object System.IO.BinaryWriter($ms)
    $w.Write([uint32]40); $w.Write([int32]$n); $w.Write([int32]($n * 2)); $w.Write([uint16]1); $w.Write([uint16]32)
    $w.Write([uint32]0); $w.Write([uint32]($xor + $and)); $w.Write([int32]0); $w.Write([int32]0); $w.Write([uint32]0); $w.Write([uint32]0)
    for ($y = $n - 1; $y -ge 0; $y--) { $w.Write($raw, $y * $stride, $n * 4) }
    $w.Write((New-Object byte[] $and)); $w.Flush(); return , $ms.ToArray()
}

$sizes = 16, 20, 24, 32, 40, 48, 64, 96, 128, 256
$images = foreach ($sz in $sizes) { , (Render-Icon $sz) }
$fs = [System.IO.File]::Create((Join-Path $dir 'icon.ico')); $w = New-Object System.IO.BinaryWriter($fs)
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $sz = $sizes[$i]; $d = $images[$i]; $dim = if ($sz -ge 256) { 0 } else { $sz }
    $w.Write([byte]$dim); $w.Write([byte]$dim); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$d.Length); $w.Write([uint32]$offset); $offset += $d.Length
}
foreach ($d in $images) { $w.Write($d) }
$w.Close(); $bodySprite.Dispose()
"Wrote icon.ico ($($sizes -join ', ') px) and icon-256.png"
