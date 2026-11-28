# Сборка APK мобильной версии KURO.
#
# Зачем отдельный скрипт: обычная команда `tauri android build` кладёт
# собранную библиотеку в проект Android через символическую ссылку, а Windows
# без включённого режима разработчика такие ссылки создавать не умеет.
# Здесь вместо ссылки используется копия файла, поэтому скрипт работает
# на обычной Windows без дополнительных настроек.
#
# Запуск:
#   powershell -ExecutionPolicy Bypass -File apk\scripts\build-apk.ps1
#   powershell -ExecutionPolicy Bypass -File apk\scripts\build-apk.ps1 -Abi armeabi-v7a
param(
  # arm64-v8a — современные телефоны, armeabi-v7a — старые, x86_64 — эмуляторы,
  # universal — все четыре сразу в одном APK (универсальный, ~30 МБ)
  [string]$Abi = 'arm64-v8a',
  # Подписывать ли собранный APK (нужно для установки на телефон)
  [switch]$SkipSign
)

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$apk = Join-Path $root 'apk'
$manifest = Join-Path $apk 'src-tauri\Cargo.toml'
$android = Join-Path $apk 'src-tauri\gen\android'

# ---------- Где лежит Android SDK и JDK ----------
$sdk = $env:ANDROID_HOME
if (-not $sdk) {
  $sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk'
}
if (-not (Test-Path $sdk)) {
  throw "Android SDK не найден: $sdk. Поставьте его скриптом scripts\setup-android.ps1"
}

$javaHome = $env:JAVA_HOME
if (-not $javaHome) {
  $javaHome = 'C:\Program Files\Java\jdk-17.0.3'
}
if (-not (Test-Path (Join-Path $javaHome 'bin\java.exe'))) {
  throw "JDK 17 не найден: $javaHome"
}

# ---------- Пути без кириллицы ----------
# Сборка Android идёт через Kotlin, а JVM на Windows работает с путями в
# системной кодировке (у русской Windows это Cp1251). Путь с кириллицей в
# имени пользователя превращается в мусор, и компилятор не находит исходники.
# Поэтому для cargo, gradle и SDK делаются короткие латинские ссылки
# (junction) — это обычные папки для всех программ.
function New-AsciiLink([string]$link, [string]$target) {
  if (-not (Test-Path $target)) { return $null }
  if (Test-Path $link) {
    $item = Get-Item $link -ErrorAction SilentlyContinue
    if ($item -and $item.LinkType -eq 'Junction') { return $link }
    return $link
  }
  try {
    New-Item -ItemType Junction -Path $link -Target $target -ErrorAction Stop | Out-Null
    Write-Host "Создана ссылка $link -> $target" -ForegroundColor DarkGray
    return $link
  } catch {
    Write-Host "Не удалось создать ссылку ${link}: $($_.Exception.Message)" -ForegroundColor Yellow
    return $null
  }
}

$asciiRoot = 'C:\kuro'
$env:CARGO_HOME = New-AsciiLink "$asciiRoot-cargo" (Join-Path $env:USERPROFILE '.cargo')
$env:GRADLE_USER_HOME = New-AsciiLink "$asciiRoot-gradle" (Join-Path $env:USERPROFILE '.gradle')
$env:ANDROID_HOME = New-AsciiLink "$asciiRoot-sdk" $sdk
$env:ANDROID_SDK_ROOT = $env:ANDROID_HOME
if (-not $env:ANDROID_HOME) { $env:ANDROID_HOME = $sdk }
$env:JAVA_HOME = $javaHome
$env:PATH = "$($env:ANDROID_HOME)\platform-tools;$javaHome\bin;$env:PATH"

Write-Host "CARGO_HOME = $env:CARGO_HOME" -ForegroundColor DarkGray
Write-Host "ANDROID_HOME = $env:ANDROID_HOME" -ForegroundColor DarkGray

# ---------- Путь к модулям Tauri в проекте Android ----------
# В файле tauri.settings.gradle модули :tauri-android и :tauri-plugin-opener
# указывают на папку в cargo-реестре. Там путь с кириллицей в имени
# пользователя — для Kotlin это нечитаемый путь. Заменяем его на латинскую
# ссылку, созданную выше.
$settings = Join-Path $android 'tauri.settings.gradle'
if (Test-Path $settings) {
  $text = [System.IO.File]::ReadAllText($settings, [System.Text.Encoding]::UTF8)
  $cargo = $env:CARGO_HOME
  if ($cargo -and $cargo -ne (Join-Path $env:USERPROFILE '.cargo')) {
    $escaped = [regex]::Escape((Join-Path $env:USERPROFILE '.cargo'))
    $text = [regex]::Replace($text, $escaped, $cargo.Replace('\', '\\'))
    [System.IO.File]::WriteAllText($settings, $text, (New-Object System.Text.UTF8Encoding($false)))
    Write-Host 'Путь к модулям Tauri заменён на латинский' -ForegroundColor DarkGray
  }
}

# ---------- Отключаем инкрементальный кэш Kotlin ----------
# Он не работает, когда часть исходников лежит на одном диске, а проект — на
# другом: считает относительный путь между ними и падает. Файл генерируется
# заново при `tauri android init`, поэтому правило добавляется каждый раз.
$props = Join-Path $android 'gradle.properties'
if (Test-Path $props) {
  $text = [System.IO.File]::ReadAllText($props, [System.Text.Encoding]::UTF8)
  if ($text -notmatch '(?m)^kotlin\.incremental=') {
    $text = $text.TrimEnd() + "`r`n`r`n# Инкрементальный кэш Kotlin не работает на разных дисках`r`nkotlin.incremental=false`r`n"
    [System.IO.File]::WriteAllText($props, $text, (New-Object System.Text.UTF8Encoding($false)))
    Write-Host 'Инкрементальный кэш Kotlin отключён' -ForegroundColor DarkGray
  }
}

# ---------- Сборка интерфейса ----------
# Интерфейс вшивается в библиотеку при сборке ядра, поэтому он должен быть
# свежим. Папка apk/dist заодно очищается: всё, что там лежит, попадает
# внутрь приложения.
Write-Host 'Собираю интерфейс…' -ForegroundColor Cyan
$webDist = Join-Path $apk 'dist'
if (Test-Path $webDist) {
  Get-ChildItem $webDist -File | Remove-Item -Force
  $assets = Join-Path $webDist 'assets'
  if (Test-Path $assets) { Remove-Item $assets -Recurse -Force }
}
Push-Location $apk
try {
  & npm run build
  if ($LASTEXITCODE -ne 0) { throw 'Сборка интерфейса не удалась' }
} finally {
  Pop-Location
}

# ---------- Сборка ядра под нужную архитектуру ----------
# universal — одна сборка со всеми архитектурами: подходит любому телефону,
# даже если не известно, 32- или 64-битный он.
$triples = @{
  'arm64-v8a'   = 'aarch64-linux-android'
  'armeabi-v7a' = 'armv7-linux-androideabi'
  'x86_64'      = 'x86_64-linux-android'
  'x86'         = 'i686-linux-android'
}
if ($Abi -eq 'universal') {
  $abis = @('arm64-v8a', 'armeabi-v7a', 'x86_64', 'x86')
} elseif ($triples.ContainsKey($Abi)) {
  $abis = @($Abi)
} else {
  throw "Неизвестная архитектура: $Abi"
}

Write-Host 'Собираю ядро под Android…' -ForegroundColor Cyan
# cargo-ndk сначала спрашивает у cargo метаданные, поэтому заходим в папку
# креста: иначе cargo ищет Cargo.toml в текущем каталоге.
Push-Location (Split-Path $manifest)
try {
  # Аргументы -t передаются массивом: если склеить их в строку, cargo-ndk
  # получит один аргумент вместо нескольких и не распознает -t.
  $targetArgs = @()
  foreach ($a in $abis) { $targetArgs += @('-t', $a) }
  & cargo ndk @targetArgs build --release --package kuro-mobile --features 'tauri/custom-protocol' --lib
  if ($LASTEXITCODE -ne 0) { throw 'Сборка ядра не удалась' }
} finally {
  Pop-Location
}

# ---------- Копия библиотек в проект Android ----------
foreach ($a in $abis) {
  $triple = $triples[$a]
  $lib = Join-Path $apk "src-tauri\target\$triple\release\libkuro_mobile_lib.so"
  if (-not (Test-Path $lib)) { throw "Библиотека не найдена: $lib" }

  $jni = Join-Path $android "app\src\main\jniLibs\$a"
  if (-not (Test-Path $jni)) { New-Item -ItemType Directory -Path $jni -Force | Out-Null }
  Copy-Item -Path $lib -Destination (Join-Path $jni 'libkuro_mobile_lib.so') -Force
  Write-Host "Библиотека скопирована в $jni" -ForegroundColor Cyan
}

# ---------- Сборка APK через Gradle ----------
# Задачи rustBuild* исключаются: библиотека уже собрана и скопирована.
$flavor = @{
  'arm64-v8a'   = 'Arm64'
  'armeabi-v7a' = 'Arm'
  'x86_64'      = 'X86_64'
  'x86'         = 'X86'
  'universal'   = 'Universal'
}[$Abi]

Write-Host 'Собираю APK…' -ForegroundColor Cyan
Push-Location $android
try {
  # Задачи rustBuild* исключаются: библиотека уже собрана и скопирована.
  # Инкрементальный кэш Kotlin выключен в gradle.properties: он не работает,
  # когда исходники лежат на одном диске, а проект — на другом.
  & .\gradlew.bat "assemble${flavor}Release" `
    -x "rustBuild${flavor}Release" `
    -x 'rustBuildUniversalRelease' `
    --no-daemon
  if ($LASTEXITCODE -ne 0) { throw 'Gradle не смог собрать APK' }
} finally {
  Pop-Location
}

# ---------- Где лежит готовый APK ----------
# Ищем строго в папке нужного флейвора: иначе может попасться старый APK
# от другой архитектуры, собранный раньше.
$flavorDir = @{
  'Arm64'    = 'arm64'
  'Arm'      = 'arm'
  'X86_64'   = 'x86_64'
  'X86'      = 'x86'
  'Universal' = 'universal'
}[$flavor]
$out = Get-ChildItem -Path (Join-Path $android "app\build\outputs\apk\$flavorDir\release") -Filter '*.apk' -ErrorAction SilentlyContinue |
  Sort-Object LastWriteTime -Descending |
  Select-Object -First 1
if (-not $out) { throw "APK не найден после сборки (флейвор $flavor)" }

# Готовый APK кладём в отдельную папку: apk/dist занимает сборка интерфейса
$dist = Join-Path $apk 'release'
if (-not (Test-Path $dist)) { New-Item -ItemType Directory -Path $dist -Force | Out-Null }
$ver = (Get-Content (Join-Path $apk 'package.json') -Raw -Encoding UTF8 | ConvertFrom-Json).version
# Короткое имя архитектуры: arm64 вместо arm64-v8a — так понятнее пользователю
$short = @{ 'arm64-v8a' = 'arm64'; 'armeabi-v7a' = 'armv7'; 'x86_64' = 'x64'; 'x86' = 'x86'; 'universal' = 'universal' }[$Abi]
$name = "KURO-Mobile-$ver-$short.apk"
$final = Join-Path $dist $name

if (-not $SkipSign) {
  # ---------- Подпись: без неё телефон файл не поставит ----------
  $buildTools = Get-ChildItem (Join-Path $sdk 'build-tools') -Directory |
    Sort-Object { [version]$_.Name } -Descending |
    Select-Object -First 1
  if (-not $buildTools) { throw 'build-tools не найдены в Android SDK' }

  $ks = Join-Path $apk 'keystore\kuro-release.jks'
  if (-not (Test-Path $ks)) { throw "Нет ключа подписи: $ks" }

  # Пароль от ключа не хранится в коде и не попадает в репозиторий.
  # Источники по очереди: переменная окружения, затем файл рядом с ключом.
  $pass = $env:KURO_KEYSTORE_PASS
  if (-not $pass) {
    $passFile = Join-Path $apk 'keystore\password.txt'
    if (Test-Path $passFile) { $pass = (Get-Content -LiteralPath $passFile -Raw).Trim() }
  }
  if (-not $pass) {
    throw 'Не задан пароль от ключа подписи. Создайте переменную KURO_KEYSTORE_PASS или файл apk\keystore\password.txt'
  }

  $aligned = Join-Path $env:TEMP 'kuro-aligned.apk'
  $zipalign = Join-Path $buildTools.FullName 'zipalign.exe'
  $apksigner = Join-Path $buildTools.FullName 'apksigner.bat'

  & $zipalign -p -f 4 $out.FullName $aligned
  if ($LASTEXITCODE -ne 0) { throw 'zipalign не сработал' }

  & $apksigner sign --ks $ks --ks-key-alias kuro --ks-pass "pass:$pass" --key-pass "pass:$pass" --v4-signing-enabled false --out $final $aligned
  if ($LASTEXITCODE -ne 0) { throw 'подпись не удалась' }
} else {
  Copy-Item -Path $out.FullName -Destination $final -Force
}

$size = [math]::Round((Get-Item $final).Length / 1MB, 1)
Write-Host "Готово: $final ($size МБ)" -ForegroundColor Green
