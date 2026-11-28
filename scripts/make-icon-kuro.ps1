param(
    [string]$Dest = "src-tauri\icons\icon.png",
    [string]$Logo = "src\assets\logo.png",
    [int]$Size = 1024,
    [int]$LogoSize = 256
)

# Иконка KURO: чёрный квадрат со скруглением и тонким белым знаком «K».
# Ничего лишнего: одна форма, один цвет, максимум воздуха.

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

function New-KuroGlyph([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap $size, $size, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.Clear([System.Drawing.Color]::Transparent)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality

    $s = $size / 1024.0

    # Чёрный квадрат со скруглением
    $radius = 190 * $s
    $rect = New-Object System.Drawing.RectangleF 0, 0, $size, $size
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = $radius * 2
    $path.AddArc($rect.X, $rect.Y, $d, $d, 180, 90)
    $path.AddArc($rect.Right - $d, $rect.Y, $d, $d, 270, 90)
    $path.AddArc($rect.Right - $d, $rect.Bottom - $d, $d, $d, 0, 90)
    $path.AddArc($rect.X, $rect.Bottom - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    $g.FillPath((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 0, 0, 0))), $path)

    # Тонкий белый знак «K»
    $pen = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(255, 245, 245, 247)), (66 * $s)
    $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round

    $stemX = 364 * $s
    $top = 266 * $s
    $bottom = 758 * $s
    $mid = 512 * $s
    $armX = 664 * $s
    $jointX = 416 * $s

    $g.DrawLine($pen, $stemX, $top, $stemX, $bottom)
    $g.DrawLine($pen, $jointX, $mid, $armX, $top)
    $g.DrawLine($pen, $jointX, $mid, $armX, $bottom)

    $g.Dispose()
    $pen.Dispose()
    return $bmp
}

$root = Split-Path -Parent $PSScriptRoot
$destPath = Join-Path $root $Dest
$logoPath = Join-Path $root $Logo
foreach ($p in @($destPath, $logoPath)) {
    $dir = Split-Path -Parent $p
    if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
}

$glyph = New-KuroGlyph $Size
$glyph.Save($destPath, [System.Drawing.Imaging.ImageFormat]::Png)
$glyph.Dispose()

$small = New-KuroGlyph $LogoSize
$small.Save($logoPath, [System.Drawing.Imaging.ImageFormat]::Png)
$small.Dispose()

Write-Host "Иконка: $destPath ($Size x $Size)"
Write-Host "Логотип: $logoPath ($LogoSize x $LogoSize)"
