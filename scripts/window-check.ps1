# Проверка окон приложения: видно ли окно с заданным заголовком.
# Запуск: powershell -ExecutionPolicy Bypass -File scripts/window-check.ps1 -Title виджет
param(
    [string]$Process = 'kuro',
    [string]$Title = 'виджет',
    [switch]$All
)
$ErrorActionPreference = 'Stop'
Add-Type -Path (Join-Path $PSScriptRoot 'WinProbe.cs')

$p = Get-Process -Name $Process -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) {
    Write-Host "Процесс $Process не запущен" -ForegroundColor DarkGray
    exit 1
}
if ($All) {
    Write-Host ([WinProbe]::List([uint32]$p.Id))
} else {
    $state = [WinProbe]::State([uint32]$p.Id, $Title)
    Write-Host ("Окно «{0}»: {1}" -f $Title, $state)
}
