# Складывает готовый релиз в папку installer\release\ — всё, что нужно
# загрузить в GitHub Releases одним движением.
#
# Что внутри:
#   KURO_<версия>_x64-setup.exe     установщик для Windows
#   KURO-<версия>-portable.zip      портативный архив
#   KURO-Mobile-<версия>*.apk       приложение для Android (если собрано)
#   SHA256SUMS.txt                  контрольные суммы
#   release-notes.md                примечания из CHANGELOG.md
#
# Запуск: powershell -ExecutionPolicy Bypass -File scripts\make-release.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

$conf = Get-Content (Join-Path $root 'src-tauri\tauri.conf.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$version = $conf.version
$product = $conf.productName

$out = Join-Path $root 'installer\release'
if (Test-Path $out) { Remove-Item -LiteralPath $out -Recurse -Force }
New-Item -ItemType Directory -Force -Path $out | Out-Null

Write-Host ''
Write-Host "  Релиз $product $version" -ForegroundColor Cyan

# --- Установщик ---
$nsis = Join-Path $root "src-tauri\target\release\bundle\nsis"
$setup = Get-ChildItem -Path $nsis -Filter '*.exe' -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
if ($setup) {
    Copy-Item -LiteralPath $setup.FullName -Destination $out -Force
    Write-Host ("  + {0}" -f $setup.Name) -ForegroundColor Green
} else {
    Write-Warning "Инсталлятор не найден в $nsis — сначала выполните: npm run release"
}

# --- Портативный архив ---
$portable = Join-Path $root 'installer\portable'
$zip = Get-ChildItem -Path $portable -Filter '*.zip' -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
if ($zip) {
    Copy-Item -LiteralPath $zip.FullName -Destination $out -Force
    Write-Host ("  + {0}" -f $zip.Name) -ForegroundColor Green
} else {
    Write-Warning 'Портативный архив не найден — выполните: npm run package'
}

# --- APK ---
$apkDir = Join-Path $root 'apk\release'
Get-ChildItem -Path $apkDir -Filter '*.apk' -ErrorAction SilentlyContinue | ForEach-Object {
    Copy-Item -LiteralPath $_.FullName -Destination $out -Force
    Write-Host ("  + {0}" -f $_.Name) -ForegroundColor Green
}

# --- Примечания из CHANGELOG ---
Push-Location $root
try {
    & node (Join-Path $PSScriptRoot 'release-notes.mjs') $version (Join-Path $out 'release-notes.md') | Out-Null
    if ($LASTEXITCODE -eq 0) { Write-Host '  + release-notes.md' -ForegroundColor Green }
    else { Write-Warning "Раздел для версии $version в CHANGELOG.md не найден" }
} finally { Pop-Location }

# --- Контрольные суммы ---
$files = Get-ChildItem -Path $out -File | Where-Object { $_.Name -ne 'SHA256SUMS.txt' }
$lines = foreach ($f in $files) {
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $f.FullName).Hash.ToLower()
    "$hash  $($f.Name)"
}
$lines | Set-Content -LiteralPath (Join-Path $out 'SHA256SUMS.txt') -Encoding UTF8

Write-Host ''
Write-Host '  Содержимое релиза:' -ForegroundColor Cyan
Get-ChildItem -Path $out -File | Sort-Object Name | ForEach-Object {
    Write-Host ("    {0,-44} {1,8:N2} МБ" -f $_.Name, ($_.Length / 1MB))
}
Write-Host ''
Write-Host "  Папка: installer\release" -ForegroundColor Green
Write-Host '  Загрузить всё содержимое в GitHub Releases этого репозитория.' -ForegroundColor Green
Write-Host ''
