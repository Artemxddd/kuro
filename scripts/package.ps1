param(
    [switch]$KeepBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

# Версия и название берём из конфига Tauri, чтобы не рассинхронизироваться
$conf = Get-Content (Join-Path $root 'src-tauri\tauri.conf.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$version = $conf.version
$product = $conf.productName

$exe = Join-Path $root "src-tauri\target\release\kuro.exe"
if (-not (Test-Path $exe)) {
    throw "Не найден $exe. Сначала выполните: npm run release"
}

$outDir = Join-Path $root 'installer'
$portable = Join-Path $outDir 'portable'
$stage = Join-Path $portable "$product $version"

Write-Host ''
Write-Host "  Подготовка портативной сборки $product $version" -ForegroundColor Cyan

if (Test-Path $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stage | Out-Null

Copy-Item -LiteralPath $exe -Destination (Join-Path $stage "$product.exe") -Force

# Короткая инструкция рядом с exe
$readme = @"
$product $version — портативная версия
=====================================

Запуск
------
Дважды щёлкните по файлу "$product.exe". Установка не требуется.

Требования
----------
Windows 10/11 x64 и Microsoft Edge WebView2 Runtime (входит в состав
современных Windows; если программа не запускается — скачайте веб-данные
с https://developer.microsoft.com/microsoft-edge/webview2/).

Где хранятся данные
-------------------
%APPDATA%\com.kuro.app
Здесь лежат аккаунты, настройки, плейлисты и токены сервисов.
Папку можно удалить, чтобы сбросить программу полностью.

При первом запуске
------------------
1. Создайте аккаунт (имя и пароль) или войдите в существующий.
2. Добавьте папку с музыкой: "Библиотека" -> "Выбрать папку".
3. Подключите сервисы в разделе "Сервисы": Яндекс Музыка, SoundCloud,
   YouTube Music, Spotify.

Удаление
--------
Просто удалите папку с программой. Свои данные программа удаляет сама.
"@
[IO.File]::WriteAllText((Join-Path $stage 'ЧИТАЙТЕ.txt'), $readme, [Text.UTF8Encoding]::new($true))

# Полная инструкция, если она есть
$guide = Join-Path $root 'docs\ИНСТРУКЦИЯ.md'
if (Test-Path $guide) {
    Copy-Item -LiteralPath $guide -Destination (Join-Path $stage 'ИНСТРУКЦИЯ.md') -Force
}

# Иконка рядом с exe, чтобы визуально отличать папку
$icon = Join-Path $root 'src-tauri\icons\128x128.png'
if (Test-Path $icon) {
    Copy-Item -LiteralPath $icon -Destination (Join-Path $stage "$product.png") -Force
}

# Архив
$zip = Join-Path $portable "$product-$version-portable.zip"
if (Test-Path $zip) { Remove-Item -LiteralPath $zip -Force }
Compress-Archive -Path $stage -DestinationPath $zip -CompressionLevel Optimal
Write-Host ("  Архив: installer\portable\{0}" -f (Split-Path -Leaf $zip)) -ForegroundColor Green

# Распакованная папка — временная, в дистрибуции остаётся только архив
if (Test-Path $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }

# Сводка по содержимому installer\
Write-Host ''
Write-Host '  Содержимое папки installer\:' -ForegroundColor Cyan
Get-ChildItem -Path $outDir -File | ForEach-Object {
    Write-Host ("    {0}  ({1} МБ)" -f $_.Name, [math]::Round($_.Length / 1MB, 2))
}
Get-ChildItem -Path $portable -File | ForEach-Object {
    Write-Host ("    portable\{0}  ({1} МБ)" -f $_.Name, [math]::Round($_.Length / 1MB, 2))
}

if (-not $KeepBuild) {
    Write-Host ''
    Write-Host '  Чистка кэша сборки' -ForegroundColor Cyan
    & (Join-Path $PSScriptRoot 'clean.ps1')
}

Write-Host ''
Write-Host '  Готово' -ForegroundColor Green
Write-Host ''
