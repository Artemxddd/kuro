param(
    [Parameter(Mandatory = $true)][string]$Source,
    [Parameter(Mandatory = $true)][string]$Dest
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$src = [System.Drawing.Image]::FromFile($Source)
try {
    $w = $src.Width
    $h = $src.Height
    $bmp = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.DrawImage($src, 0, 0, $w, $h)
    $g.Dispose()

    # Ищем границы насыщенной (цветной) области — водяной знак серый, его не считаем
    $minX = $w; $minY = $h; $maxX = -1; $maxY = -1
    for ($y = 0; $y -lt $h; $y += 2) {
        for ($x = 0; $x -lt $w; $x += 2) {
            $c = $bmp.GetPixel($x, $y)
            $mx = [Math]::Max($c.R, [Math]::Max($c.G, $c.B))
            $mn = [Math]::Min($c.R, [Math]::Min($c.G, $c.B))
            if (($mx - $mn) -gt 40) {
                if ($x -lt $minX) { $minX = $x }
                if ($x -gt $maxX) { $maxX = $x }
                if ($y -lt $minY) { $minY = $y }
                if ($y -gt $maxY) { $maxY = $y }
            }
        }
    }
    if ($maxX -lt 0) { throw 'Цветная область не найдена' }

    Write-Host "Границы иконки: x=$minX..$maxX y=$minY..$maxY (из $w x $h)"

    # Квадратный кроп по найденным границам с небольшим отступом
    $side = [Math]::Max($maxX - $minX, $maxY - $minY) + 8
    $cx = [int](($minX + $maxX) / 2)
    $cy = [int](($minY + $maxY) / 2)
    $sx = [Math]::Max(0, $cx - [int]($side / 2))
    $sy = [Math]::Max(0, $cy - [int]($side / 2))
    $sw = [Math]::Min($side, $w - $sx)
    $sh = [Math]::Min($side, $h - $sy)

    # Обрезаем и убираем белый фон (прозрачность по яркости)
    $out = New-Object System.Drawing.Bitmap $sw, $sh, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $og = [System.Drawing.Graphics]::FromImage($out)
    $og.DrawImage($bmp, (New-Object System.Drawing.Rectangle 0, 0, $sw, $sh),
                        (New-Object System.Drawing.Rectangle $sx, $sy, $sw, $sh),
                        [System.Drawing.GraphicsUnit]::Pixel)
    $og.Dispose()

    for ($y = 0; $y -lt $sh; $y++) {
        for ($x = 0; $x -lt $sw; $x++) {
            $c = $out.GetPixel($x, $y)
            $lum = 0.299 * $c.R + 0.587 * $c.G + 0.114 * $c.B
            if ($lum -gt 238) {
                # белый -> прозрачный (с плавным краем)
                $a = [int](255 - (($lum - 238) / 17 * 255))
                if ($a -lt 0) { $a = 0 }
                $out.SetPixel($x, $y, [System.Drawing.Color]::FromArgb($a, $c.R, $c.G, $c.B))
            }
        }
    }

    # Масштабируем до 1024x1024 с хорошим качеством
    $final = New-Object System.Drawing.Bitmap 1024, 1024, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $fg = [System.Drawing.Graphics]::FromImage($final)
    $fg.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $fg.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $fg.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $fg.DrawImage($out, 0, 0, 1024, 1024)
    $fg.Dispose()

    $dir = Split-Path -Parent $Dest
    if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    $final.Save($Dest, [System.Drawing.Imaging.ImageFormat]::Png)
    $final.Dispose()
    $out.Dispose()
    $bmp.Dispose()
    Write-Host "Готово: $Dest"
}
finally {
    $src.Dispose()
}
