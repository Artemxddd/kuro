# Готовит секреты репозитория для сборки релизов в GitHub Actions.
#
# Что делает:
#   1. Кодирует ключ подписи Android в base64 — так его можно положить
#      в секрет репозитория ANDROID_KEY_BASE64.
#   2. Печатает готовые команды для добавления секретов.
#
# Запуск: powershell -ExecutionPolicy Bypass -File scripts\release-secrets.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$keystore = Join-Path $root 'apk\keystore\kuro-release.jks'
$passFile = Join-Path $root 'apk\keystore\password.txt'

if (-not (Test-Path $keystore)) {
    throw "Ключ не найден: $keystore"
}

$pass = $env:KURO_KEYSTORE_PASS
if (-not $pass -and (Test-Path $passFile)) {
    $pass = (Get-Content -LiteralPath $passFile -Raw).Trim()
}
if (-not $pass) {
    throw 'Не задан пароль: переменная KURO_KEYSTORE_PASS или файл apk\keystore\password.txt'
}

$base64 = [Convert]::ToBase64String([IO.File]::ReadAllBytes($keystore))

Write-Host ''
Write-Host '  Секреты для GitHub' -ForegroundColor Cyan
Write-Host ''
Write-Host '  Скопируйте и выполните эти команды (gh должен быть установлен):' -ForegroundColor Gray
Write-Host ''
Write-Host '    gh secret set ANDROID_KEY_BASE64 --body "' -NoNewline
Write-Host $base64 -ForegroundColor DarkGray
Write-Host '    gh secret set ANDROID_KEY_PASSWORD --body "' -NoNewline
Write-Host $pass -ForegroundColor DarkGray
Write-Host '    gh secret set ANDROID_KEY_ALIAS --body "kuro"' -ForegroundColor DarkGray
Write-Host ''
Write-Host '  Либо через веб-интерфейс: Settings -> Secrets and variables -> Actions' -ForegroundColor Gray
Write-Host '  Создать три секрета репозитория:' -ForegroundColor Gray
Write-Host '    ANDROID_KEY_BASE64   — одна строка base64 (выше)' -ForegroundColor DarkGray
Write-Host '    ANDROID_KEY_PASSWORD — пароль от ключа' -ForegroundColor DarkGray
Write-Host '    ANDROID_KEY_ALIAS    — kuro' -ForegroundColor DarkGray
Write-Host ''
Write-Host '  Без этих секретов сборка Windows пройдёт, а APK — пропустится.' -ForegroundColor Yellow
Write-Host ''
