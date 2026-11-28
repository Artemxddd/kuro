# Проверка виджета при наведении: вылезает ли он, пока открыто окно плеера.
#
# Запуск:
#   powershell -ExecutionPolicy Bypass -File scripts\hover-check.ps1
#
# Скрипт ставит курсор в угол экрана, ждёт и смотрит, появился ли виджет.
# Потом прячет основное окно (оно уходит в трей) и проверяет ещё раз:
# виджет должен появиться только когда окна приложения не видно.
param(
    [string]$Process = 'kuro',
    [string]$WidgetTitle = 'виджет',
    [int]$WaitMs = 2500
)
$ErrorActionPreference = 'Stop'
Add-Type -Path (Join-Path $PSScriptRoot 'WinProbe.cs')

$p = Get-Process -Name $Process -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) {
    Write-Host "Процесс $Process не запущен" -ForegroundColor DarkGray
    exit 1
}

# Главное окно приложения: ищем по заголовку, виджет — по подстроке
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;

public class WinFind {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc cb, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder s, int max);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr w, IntPtr l);

    public static IntPtr Find(uint processId, string titlePart, bool visibleOnly) {
        IntPtr found = IntPtr.Zero;
        EnumWindows(delegate(IntPtr h, IntPtr l) {
            uint pid;
            GetWindowThreadProcessId(h, out pid);
            if (pid != processId) return true;
            var sb = new StringBuilder(512);
            GetWindowText(h, sb, 512);
            if (sb.ToString().IndexOf(titlePart, StringComparison.OrdinalIgnoreCase) >= 0
                && (!visibleOnly || IsWindowVisible(h))) {
                found = h;
                return false;
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }
}
'@

$main = [WinFind]::Find([uint32]$p.Id, 'KURO', $true)
if ($main -eq [IntPtr]::Zero) { Write-Host "Главное окно не найдено" -ForegroundColor DarkGray; exit 1 }

$work = [WinProbe]::WorkArea($main)
$w = $work[2] - $work[0]
$h = $work[3] - $work[1]

function Widget-State {
    [WinProbe]::State([uint32]$p.Id, $WidgetTitle)
}

# Угол, где живёт виджет: правый нижний, с отступом
$x = $work[2] - 30
$y = $work[3] - 30

Write-Host "Окно приложения открыто. Курсор в правый нижний угол ($x, $y)..."
[WinProbe]::MoveMouse($x, $y)
Start-Sleep -Milliseconds $WaitMs
$state = Widget-State
Write-Host ("Виджет при открытом приложении: {0}" -f $state)

# Прячем основное окно (крестик — окно уходит в трей)
[void][WinFind]::PostMessage($main, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)  # WM_CLOSE
Start-Sleep -Milliseconds 1200
Write-Host "Окно приложения скрыто (ушло в трей). Ждём виджет..."
[WinProbe]::MoveMouse($x + 2, $y + 2)
Start-Sleep -Milliseconds $WaitMs
$state2 = Widget-State
Write-Host ("Виджет при скрытом приложении: {0}" -f $state2)

# Возвращаем окно на место
[WinProbe]::MoveMouse($x, $y)
Start-Sleep -Milliseconds 500
