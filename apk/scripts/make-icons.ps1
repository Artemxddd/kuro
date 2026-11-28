# Своя иконка мобильной версии KURO.
#
# В отличие от версии для компьютера (белая «K» на белом фоне) здесь
# тёмная «K» на мятно-небесном градиенте — под оформление телефона.
# Скрипт создаёт обычные иконки и набор для Android (adaptive icon).
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Join-Path $PSScriptRoot '..\src-tauri\icons'
if (-not (Test-Path $root)) { New-Item -ItemType Directory -Path $root -Force | Out-Null }

$accent1 = [System.Drawing.Color]::FromArgb(255, 94, 231, 196)   # #5ee7c4
$accent2 = [System.Drawing.Color]::FromArgb(255, 56, 189, 248)   # #38bdf8
$ink = [System.Drawing.Color]::FromArgb(255, 6, 16, 20)           # почти чёрный

function New-Brush($g, $x, $y, $w, $h) {
    $b = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
        (New-Object System.Drawing.Point([int]$x, [int]$y)),
        (New-Object System.Drawing.Point([int]($x + $w), [int]($y + $h))),
        $accent1, $accent2)
    return $b
}

# Рисует букву «K» по центру квадрата со стороной $size
function Draw-K($g, $size, $scale, $centerX, $centerY, $color) {
    $pen = New-Object System.Drawing.Pen($color, [float]($size * 0.085 * $scale))
    $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round

    $w = $size * $scale
    $x0 = $centerX - $w * 0.34
    $x1 = $centerX + $w * 0.34
    $yTop = $centerY - $w * 0.35
    $yBot = $centerY + $w * 0.35
    $mid = $centerY

    $g.DrawLine($pen, $x0, $yTop, $x0, $yBot)
    $g.DrawLine($pen, $x0, $mid, $x1, $yTop)
    $g.DrawLine($pen, $x0, $mid, $x1, $yBot)
    $pen.Dispose()
}

# Обычная иконка: скруглённый квадрат с градиентом и буквой
function New-Icon($file, $size) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.Clear([System.Drawing.Color]::Transparent)

    $r = [float]($size * 0.22)
    $gp = New-Object System.Drawing.Drawing2D.GraphicsPath
    $gp.AddArc(0, 0, $r, $r, 180, 90)
    $gp.AddArc($size - $r, 0, $r, $r, 270, 90)
    $gp.AddArc($size - $r, $size - $r, $r, $r, 0, 90)
    $gp.AddArc(0, $size - $r, $r, $r, 90, 90)
    $gp.CloseFigure()

    $brush = New-Brush $g 0 0 $size $size
    $g.FillPath($brush, $gp)
    $brush.Dispose()

    Draw-K $g $size 1.0 ($size / 2) ($size / 2) $ink

    $g.Dispose()
    $gp.Dispose()
    $bmp.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

# Передний слой adaptive icon: прозрачный холст, буква в безопасной зоне
function New-Foreground($path, $size) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.Clear([System.Drawing.Color]::Transparent)
    # Буква занимает центральные 60% — остальное обрезается маской лаунчера
    Draw-K $g $size 0.6 ($size / 2) ($size / 2) $ink
    $g.Dispose()
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

# Круглая иконка для старых лаунчеров
function New-Round($path, $size) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.Clear([System.Drawing.Color]::Transparent)
    $brush = New-Brush $g 0 0 $size $size
    $g.FillEllipse($brush, 0, 0, $size, $size)
    $brush.Dispose()
    Draw-K $g $size 0.82 ($size / 2) ($size / 2) $ink
    $g.Dispose()
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

# Обычные иконки
New-Icon (Join-Path $root 'icon.png') 512
New-Icon (Join-Path $root '512x512.png') 512
New-Icon (Join-Path $root '128x128.png') 128
New-Icon (Join-Path $root '128x128@2x.png') 256
New-Icon (Join-Path $root '64x64.png') 64
New-Icon (Join-Path $root '32x32.png') 32

# Набор для Android
$android = Join-Path $root 'android'
$sizes = @{
    'mipmap-mdpi' = @{ icon = 48; fg = 108 }
    'mipmap-hdpi' = @{ icon = 72; fg = 162 }
    'mipmap-xhdpi' = @{ icon = 96; fg = 216 }
    'mipmap-xxhdpi' = @{ icon = 144; fg = 324 }
    'mipmap-xxxhdpi' = @{ icon = 192; fg = 432 }
}
foreach ($key in $sizes.Keys) {
    $dir = Join-Path $android $key
    if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    $s = $sizes[$key]
    New-Icon (Join-Path $dir 'ic_launcher.png') $s.icon
    New-Round (Join-Path $dir 'ic_launcher_round.png') $s.icon
    New-Foreground (Join-Path $dir 'ic_launcher_foreground.png') $s.fg
}

$anydpi = Join-Path $android 'mipmap-anydpi-v26'
if (-not (Test-Path $anydpi)) { New-Item -ItemType Directory -Path $anydpi -Force | Out-Null }
@'
<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
  <foreground android:drawable="@mipmap/ic_launcher_foreground"/>
  <background android:drawable="@color/ic_launcher_background"/>
</adaptive-icon>
'@ | Set-Content -Path (Join-Path $anydpi 'ic_launcher.xml') -Encoding UTF8

$values = Join-Path $android 'values'
if (-not (Test-Path $values)) { New-Item -ItemType Directory -Path $values -Force | Out-Null }
@'
<?xml version="1.0" encoding="utf-8"?>
<resources>
  <color name="ic_launcher_background">#0E1A1E</color>
</resources>
'@ | Set-Content -Path (Join-Path $values 'ic_launcher_background.xml') -Encoding UTF8

Write-Host 'Иконки мобильной версии готовы:' $root
