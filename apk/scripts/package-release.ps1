# Упаковка готового APK в ZIP вместе с инструкцией и контрольной суммой.
#
# Зачем ZIP: при переносе файла на телефон (мессенджер, кабель, облако) сам APK
# иногда повреждается — и установщик пишет «невозможно обработать пакет».
# Внутри ZIP контрольные суммы CRC, поэтому повреждение обнаружится сразу, а
# сам файл не пострадает.
#
# Запуск:
#   powershell -ExecutionPolicy Bypass -File apk\scripts\package-release.ps1
param(
  # Имя APK без расширения. Если не указано — берётся самый свежий из release.
  [string]$Name = ''
)

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$apkDir = Join-Path $root 'apk'
$release = Join-Path $apkDir 'release'

if (-not (Test-Path $release)) { throw "Нет папки $release" }

if ($Name) {
  $apkFile = Join-Path $release "$Name.apk"
  if (-not (Test-Path $apkFile)) { throw "APK не найден: $apkFile" }
} else {
  $apkFile = (Get-ChildItem $release -Filter '*.apk' |
      Sort-Object LastWriteTime -Descending |
      Select-Object -First 1).FullName
  if (-not $apkFile) { throw "В $release нет ни одного APK" }
}

$hash = (Get-FileHash $apkFile -Algorithm SHA256).Hash
$sizeMb = [math]::Round((Get-Item $apkFile).Length / 1MB, 1)
$apkName = Split-Path $apkFile -Leaf

Write-Host "Упаковываю $apkName ($sizeMb МБ)" -ForegroundColor Cyan

# ---------- Текстовая инструкция рядом с APK ----------
# Имя с названием APK: инструкций может быть несколько — по одной на сборку.
$stem = [System.IO.Path]::GetFileNameWithoutExtension($apkFile)
$readme = Join-Path $release "КАК-УСТАНОВИТЬ-$stem.txt"
$lines = @(
  'KURO Mobile — установка на Android'
  ''
  "Файл: $apkName"
  "Размер: $sizeMb МБ"
  "SHA-256: $hash"
  ''
  'КАК УСТАНОВИТЬ'
  '1. Скопируйте файл KURO-Mobile-*.apk на телефон (кабель, мессенджер, облако).'
  '2. На телефоне откройте «Файлы» -> «Загрузки» (Downloads) -> нажмите на .apk.'
  '3. Если появится запрос — разрешите установку из этого приложения:'
  '   «Настройки» -> «Приложения» -> «Особые права» -> «Установка неизвестных приложений»'
  '   (или «Безопасность» -> «Установка из неизвестных источников») -> включите для того приложения,'
  '   из которого открываете файл («Файлы» / «Проводник» / «Браузер»).'
  '4. Вернитесь и нажмите «Установить».'
  ''
  'ЕСЛИ ПИШЕТ «НЕВОЗМОЖНО ОБРАБОТАТЬ ПАКЕТ»'
  'а) Проверьте размер файла на телефоне: он должен совпадать с указанным выше.'
  '   Если меньше — файл повредился при переносе, перекачайте заново.'
  'b) Телефон не смог разобрать файл: удалите старые копии и оставьте одну,'
  '   с расширением .apk (не .apk.txt, не .apk.zip).'
  'c) Если на телефоне уже было установлено приложение KURO, удалите его'
  '   (Настройки -> Приложения -> KURO -> Удалить), иначе подпись не совпадёт.'
  'd) Нужен Android 7.0 или новее.'
  'e) Самая надёжная проверка — через компьютер с USB-отладкой:'
  '   adb install -r "путь\к\файлу.apk"'
  '   Текст ошибки оттуда точно скажет причину.'
  ''
  'ЕСЛИ УСТАНОВИЛОСЬ, НО ПРИЛОЖЕНИЕ СРАЗУ ЗАКРЫВАЕТСЯ'
  'Скорее всего, не подошла архитектура. Поставьте universal-версию:'
  'в ней сразу все четыре (arm64, armv7, x86_64, x86).'
)
[System.IO.File]::WriteAllText($readme, ($lines -join "`r`n"), (New-Object System.Text.UTF8Encoding($true)))

# ---------- ZIP ----------
$zip = Join-Path $release ([System.IO.Path]::GetFileNameWithoutExtension($apkFile) + '.zip')
if (Test-Path $zip) { [System.IO.File]::Delete($zip) }

Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::Open($zip, 'Create')
try {
  foreach ($item in @($apkFile, $readme)) {
    [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
      $archive, $item, (Split-Path $item -Leaf), [System.IO.Compression.CompressionLevel]::Optimal) | Out-Null
  }
} finally {
  $archive.Dispose()
}

$zipHash = (Get-FileHash $zip -Algorithm SHA256).Hash
Write-Host "Готово: $zip" -ForegroundColor Green
Write-Host "SHA-256 APK: $hash" -ForegroundColor Green
Write-Host "SHA-256 ZIP: $zipHash" -ForegroundColor Green
