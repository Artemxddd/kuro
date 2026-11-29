# Готовит секреты репозитория для сборки релизов в GitHub Actions.
#
# Что делает:
#   1. Кодирует ключ подписи Android в base64 — так его можно положить
#      в секрет репозитория ANDROID_KEY_BASE64.
#   2. Печатает готовые команды для добавления секретов.
#
# Запуск:
#   powershell -ExecutionPolicy Bypass -File scripts\release-secrets.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\release-secrets.ps1 -Upload
#
# С ключом -Upload секреты загружаются прямо в репозиторий через API GitHub.
# Токен берётся из того же помощника, которым авторизуется git push
# (Git Credential Manager), — gh при этом устанавливать не нужно.
param(
    [string]$Repository = 'Artemxddd/kuro',
    # Загрузить секреты в репозиторий через API GitHub
    [switch]$Upload
)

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

if ($Upload) {
    # GitHub принимает значение секрета только зашифрованным ключом репозитория
    # (libsodium sealed box), поэтому загрузку делает python-скрипт.
    $uploader = Join-Path $PSScriptRoot 'upload-android-secrets.py'
    if (-not (Test-Path $uploader)) { throw "Нет скрипта загрузки: $uploader" }
    & python $uploader $Repository
    if ($LASTEXITCODE -ne 0) { throw 'Секреты не загружены' }
    exit 0
}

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
Write-Host '  Либо одной командой: scripts\release-secrets.ps1 -Upload' -ForegroundColor Gray
Write-Host '  (токен берётся из git, gh не нужен)' -ForegroundColor DarkGray
Write-Host ''
Write-Host '  Через веб-интерфейс: Settings -> Secrets and variables -> Actions' -ForegroundColor Gray
Write-Host '  Создать три секрета репозитория:' -ForegroundColor Gray
Write-Host '    ANDROID_KEY_BASE64   — одна строка base64 (выше)' -ForegroundColor DarkGray
Write-Host '    ANDROID_KEY_PASSWORD — пароль от ключа' -ForegroundColor DarkGray
Write-Host '    ANDROID_KEY_ALIAS    — kuro' -ForegroundColor DarkGray
Write-Host ''
Write-Host '  Без этих секретов сборка Windows пройдёт, а APK — пропустится.' -ForegroundColor Yellow
Write-Host ''
