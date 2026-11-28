param(
    [Parameter(Mandatory = $true)][string]$Process,
    [Parameter(Mandatory = $true)][int]$X,
    [Parameter(Mandatory = $true)][int]$Y,
    [string]$Title = '',
    [string]$Text = '',
    [int]$WaitMs = 1200
)

# Клик мышью по окну приложения: координаты отсчитываются от левого верхнего
# угла окна. Нужно, чтобы осмотреть экраны интерфейса без участия человека.
$ErrorActionPreference = 'Stop'

Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class Click {
    public delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool EnumWindows(EnumProc cb, IntPtr lParam);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetWindowText(IntPtr hwnd, StringBuilder s, int max);

    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hwnd);

    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);

    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);

    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hwnd);

    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hwnd, int cmd);

    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int x, int y);

    [DllImport("user32.dll")]
    public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }

    public static List<IntPtr> WindowsOfProcess(uint target) {
        var found = new List<IntPtr>();
        EnumWindows((h, l) => {
            uint pid;
            GetWindowThreadProcessId(h, out pid);
            if (pid == target && IsWindowVisible(h)) found.Add(h);
            return true;
        }, IntPtr.Zero);
        return found;
    }

    public static string TitleOf(IntPtr hwnd) {
        var sb = new StringBuilder(512);
        GetWindowText(hwnd, sb, sb.Capacity);
        return sb.ToString();
    }
}
'@

$pids = @(Get-Process -Name $Process -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Id)
if ($pids.Count -eq 0) { throw "Процесс «$Process» не запущен" }

$hwnd = [IntPtr]::Zero
foreach ($pid_ in $pids) {
    foreach ($h in [Click]::WindowsOfProcess([uint32]$pid_)) {
        if ($Title -and [Click]::TitleOf($h) -notlike "*$Title*") { continue }
        $hwnd = $h
        break
    }
    if ($hwnd -ne [IntPtr]::Zero) { break }
}
if ($hwnd -eq [IntPtr]::Zero) { throw "Подходящее окно процесса «$Process» не найдено" }

$rect = New-Object Click+RECT
[void][Click]::GetWindowRect($hwnd, [ref]$rect)

[void][Click]::ShowWindow($hwnd, 9)   # SW_RESTORE
[void][Click]::SetForegroundWindow($hwnd)
Start-Sleep -Milliseconds 500

$screenX = $rect.Left + $X
$screenY = $rect.Top + $Y
[void][Click]::SetCursorPos($screenX, $screenY)
Start-Sleep -Milliseconds 150
[Click]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)   # LEFTDOWN
Start-Sleep -Milliseconds 60
[Click]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)   # LEFTUP
Start-Sleep -Milliseconds 250

if ($Text) {
    # Ввод текста в сфокусированный элемент
    Add-Type -AssemblyName System.Windows.Forms
    [System.Windows.Forms.SendKeys]::SendWait($Text)
    Start-Sleep -Milliseconds 300
}

Start-Sleep -Milliseconds $WaitMs

Write-Host "Клик в ($X, $Y) окна «$([Click]::TitleOf($hwnd))» выполнен"
