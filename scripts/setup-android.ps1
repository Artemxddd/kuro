# Установка Android-тулчейна для сборки мобильной версии KURO.
#
# Что ставится:
#   - Android SDK (cmdline-tools, platform-tools, platform 35, build-tools 35)
#   - Android NDK 27.1.12297006 (его ждёт Tauri 2)
#   - Rust-цели для Android и cargo-ndk
#
# Запуск: powershell -ExecutionPolicy Bypass -File scripts\setup-android.ps1
$ErrorActionPreference = 'Stop'

$sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk'
$dl = Join-Path $env:TEMP 'android-setup'
$cmdlineZip = Join-Path $dl 'commandlinetools.zip'
$cmdlineUrl = 'https://dl.google.com/android/repository/commandlinetools-win-11076708_latest.zip'

function Say([string]$text) { Write-Host "  $text" -ForegroundColor Cyan }

Write-Host ''
Write-Host '  Android SDK' -ForegroundColor Cyan
New-Item -ItemType Directory -Force -Path $sdk | Out-Null
New-Item -ItemType Directory -Force -Path $dl | Out-Null

$sdkmanager = Join-Path $sdk 'cmdline-tools\latest\bin\sdkmanager.bat'

if (-not (Test-Path $sdkmanager)) {
    if (-not (Test-Path $cmdlineZip)) {
        Say 'Скачиваем cmdline-tools...'
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest -Uri $cmdlineUrl -OutFile $cmdlineZip -UseBasicParsing
    }
    Say 'Распаковываем...'
    $tmp = Join-Path $dl 'cmdline'
    if (Test-Path $tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force }
    Expand-Archive -LiteralPath $cmdlineZip -DestinationPath $tmp -Force
    $target = Join-Path $sdk 'cmdline-tools\latest'
    New-Item -ItemType Directory -Force -Path $target | Out-Null
    Get-ChildItem -Path (Join-Path $tmp 'cmdline-tools') -Force | ForEach-Object {
        Move-Item -LiteralPath $_.FullName -Destination $target -Force
    }
    Remove-Item -LiteralPath $tmp -Recurse -Force
}

# Java пишет свои настройки в stderr — на секунду разрешаем это
$prevPref = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
$javaHome = (java -XshowSettings:properties -version 2>&1 | Select-String 'java.home' | ForEach-Object { ($_ -split '=', 2)[1] }).Trim()
$ErrorActionPreference = $prevPref
if (-not $javaHome) { $javaHome = 'C:\Program Files\Java\jdk-17' }
$env:JAVA_HOME = $javaHome
$env:ANDROID_HOME = $sdk
$env:ANDROID_SDK_ROOT = $sdk
Write-Host "  JAVA_HOME = $env:JAVA_HOME" -ForegroundColor DarkGray

Say 'Принимаем лицензии и ставим пакеты...'
# Лицензии принимаем файлами: sdkmanager в неинтерактивном режиме их не подхватывает
$licenses = Join-Path $sdk 'licenses'
New-Item -ItemType Directory -Force -Path $licenses | Out-Null
$sdkLicense = Join-Path $licenses 'android-sdk-license'
@(
    '24333f8a63b6825ea9c5514f83c2829b004d1fee'
    'd56f5187479451eabf01fb78af6dfcb131a6481e'
    '8933bad161af4178b1185d1a37fbf41ea5269c55'
    'android-sdk-preview-license-placeholder'
) | Set-Content -LiteralPath $sdkLicense -Encoding ASCII
$preview = Join-Path $licenses 'android-sdk-preview-license'
@('84831b9409646a918e30573bab4c9c91346d8abd') | Set-Content -LiteralPath $preview -Encoding ASCII
$ndkLicense = Join-Path $licenses 'android-sdk-license'
'8933bad161af4178b1185d1a37fbf41ea5269c55' | Add-Content -LiteralPath $ndkLicense -Encoding ASCII

& $sdkmanager --sdk_root=$sdk 'platform-tools' 'platforms;android-35' 'build-tools;35.0.0' 'ndk;27.1.12297006'
if ($LASTEXITCODE -ne 0) { throw "sdkmanager вернул $LASTEXITCODE" }

Write-Host ''
Write-Host '  Rust-цели для Android' -ForegroundColor Cyan
& rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
if ($LASTEXITCODE -ne 0) { throw "rustup вернул $LASTEXITCODE" }

Write-Host ''
Write-Host '  cargo-ndk' -ForegroundColor Cyan
& cargo install cargo-ndk --locked
if ($LASTEXITCODE -ne 0) { Say 'cargo-ndk уже установлен или недоступен — проверим позже' }

Write-Host ''
Write-Host '  Готово. ANDROID_HOME =' $sdk -ForegroundColor Green
Write-Host ''
