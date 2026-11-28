# Чистит кэш сборки — главный потребитель места (после cargo build он разрастается до 10+ ГБ).
# Запуск: npm run clean          — кэш Rust и собранный интерфейс
#         npm run clean -- all   — ещё и node_modules (потребуется npm install)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$all = $args -contains 'all'

function Remove-Path([string]$Path, [string]$Label) {
    if (-not (Test-Path -LiteralPath $Path)) {
        Write-Host ("  {0,-30} нечего удалять" -f $Label) -ForegroundColor DarkGray
        return
    }
    $mb = [math]::Round(((Get-ChildItem -LiteralPath $Path -Recurse -File -Force -ErrorAction SilentlyContinue |
                Measure-Object -Property Length -Sum).Sum) / 1MB, 1)
    Remove-Item -LiteralPath $Path -Recurse -Force
    Write-Host ("  {0,-30} удалено {1} MB" -f $Label, $mb) -ForegroundColor Green
}

Write-Host ''
Write-Host '  Очистка' -ForegroundColor Cyan
Remove-Path (Join-Path $root 'src-tauri\target') 'Кэш сборки Rust'
Remove-Path (Join-Path $root 'dist') 'Собранный интерфейс'
if ($all) {
    Remove-Path (Join-Path $root 'node_modules') 'Зависимости npm'
    Write-Host '  После очистки выполните: npm install' -ForegroundColor Yellow
}
Write-Host ''
