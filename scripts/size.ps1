# Показывает, сколько места занимает проект и что именно «съедает» диск.
# Запуск: npm run size
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

function Get-SizeMB([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path)) { return 0 }
    $sum = (Get-ChildItem -LiteralPath $Path -Recurse -File -Force -ErrorAction SilentlyContinue |
            Measure-Object -Property Length -Sum).Sum
    if ($null -eq $sum) { return 0 }
    return [math]::Round($sum / 1MB, 1)
}

Write-Host ''
Write-Host '  Размер проекта' -ForegroundColor Cyan
Write-Host '  ---------------'
$rows = @(
    @{ Name = 'src-tauri\target (кэш сборки Rust)'; Path = Join-Path $root 'src-tauri\target' },
    @{ Name = 'src-tauri (код ядра)';              Path = Join-Path $root 'src-tauri' },
    @{ Name = 'node_modules';                      Path = Join-Path $root 'node_modules' },
    @{ Name = 'dist (собранный интерфейс)';        Path = Join-Path $root 'dist' },
    @{ Name = 'src (интерфейс)';                   Path = Join-Path $root 'src' },
    @{ Name = 'installer (дистрибуция)';           Path = Join-Path $root 'installer' }
)

foreach ($r in $rows) {
    $mb = Get-SizeMB $r.Path
    # В строке «код ядра» не считаем кэш сборки повторно
    if ($r.Name -like 'src-tauri (код ядра)*') { $mb = [math]::Round($mb - (Get-SizeMB (Join-Path $root 'src-tauri\target')), 1) }
    $bar = if ($mb -gt 1024) { ('#' * [math]::Min(40, [math]::Round($mb / 100))) } else { '' }
    Write-Host ('  {0,-38} {1,9} MB  {2}' -f $r.Name, $mb, $bar)
}

$total = 0
Get-ChildItem -LiteralPath $root -Directory -Force | Where-Object { $_.Name -ne '.git' } | ForEach-Object {
    $total += Get-SizeMB $_.FullName
}
Write-Host '  ---------------'
Write-Host ('  {0,-38} {1,9} MB' -f 'ИТОГО (без .git)', $total)

$exe = Join-Path $root 'src-tauri\target\release\kuro.exe'
if (Test-Path -LiteralPath $exe) {
    Write-Host ''
    Write-Host ('  Готовое приложение: {0} MB' -f (Get-SizeMB $exe)) -ForegroundColor Green
}
$nsis = Get-ChildItem -Path (Join-Path $root 'src-tauri\target\release\bundle\nsis') -Filter '*.exe' -ErrorAction SilentlyContinue
foreach ($n in $nsis) {
    Write-Host ('  Инсталлятор: {0} ({1} MB)' -f $n.Name, (Get-SizeMB $n.FullName)) -ForegroundColor Green
}
Write-Host ''
