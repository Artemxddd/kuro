# Полная сборка приложения: инсталлятор NSIS + автоочистка кэша.
# Запуск: npm run release            — собрать инсталлятор и вычистить кэш Rust
#         npm run release -- -KeepBuild — оставить кэш (удобно для повторной сборки)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$keep = $args -contains '-KeepBuild'

# npm пишет предупреждения в stderr, и PowerShell 5.1 превращает их в
# ErrorRecord. Выводим всё как есть, а возвращаем только код возврата.
function Invoke-Npm([string[]]$NpmArgs) {
    $prev = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & npm @NpmArgs 2>&1 | ForEach-Object { Write-Host $_ }
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prev
    }
    return $code
}

Write-Host ''
Write-Host '  Сборка интерфейса' -ForegroundColor Cyan
Push-Location $root
try {
    if ((Invoke-Npm @('run', 'build')) -ne 0) { throw 'Сборка интерфейса не удалась' }
} finally { Pop-Location }

Write-Host '  Сборка ядра и инсталлятора (это надолго)' -ForegroundColor Cyan
Push-Location $root
try {
    if ((Invoke-Npm @('run', 'tauri', '--', 'build', '--bundles', 'nsis')) -ne 0) { throw 'Сборка инсталлятора не удалась' }
} finally { Pop-Location }

$bundle = Join-Path $root 'src-tauri\target\release\bundle\nsis'
$out = Join-Path $root 'installer'
New-Item -ItemType Directory -Force -Path $out | Out-Null
Get-ChildItem -Path $bundle -Filter '*.exe' -ErrorAction SilentlyContinue | ForEach-Object {
    Copy-Item -LiteralPath $_.FullName -Destination $out -Force
    Write-Host ("  Инсталлятор скопирован: installer\{0}" -f $_.Name) -ForegroundColor Green
}

if (-not $keep) {
    Write-Host '  Чистка кэша сборки' -ForegroundColor Cyan
    & (Join-Path $PSScriptRoot 'clean.ps1')
}

Write-Host ''
Write-Host '  Готово' -ForegroundColor Green
Write-Host '  Инсталлятор лежит в папке installer\' -ForegroundColor Green
Write-Host ''
