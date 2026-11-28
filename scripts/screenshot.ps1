param(
    [string]$Process = 'kuro',
    [string]$Title = '',
    [string]$Out = "$env:TEMP\kuro-shot.png",
    # screen — снимок области экрана (видит всё, включая WebView2),
    # window — снимок окна через PrintWindow (не всегда работает с WebView2)
    [ValidateSet('screen', 'window')][string]$Mode = 'screen'
)

# Снимок окна приложения без участия человека: окно находится перебором всех
# окон системы и сверяется с процессом, картинка снимается напрямую из окна
# (PrintWindow), даже если оно перекрыто другими окнами.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class Win {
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
    public static extern bool PrintWindow(IntPtr hwnd, IntPtr hdc, uint flags);

    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hwnd);

    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hwnd, int cmd);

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
$bestArea = 0
foreach ($pid_ in $pids) {
    foreach ($h in [Win]::WindowsOfProcess([uint32]$pid_)) {
        $t = [Win]::TitleOf($h)
        if ($Title -and $t -notlike "*$Title*") { continue }
        # Из подходящих окон берём самое большое: у процесса бывают служебные
        # окна размером 16×16, а снимать нужно главное
        $r0 = New-Object Win+RECT
        if (-not [Win]::GetWindowRect($h, [ref]$r0)) { continue }
        $area = ($r0.Right - $r0.Left) * ($r0.Bottom - $r0.Top)
        if ($area -gt $bestArea) {
            $bestArea = $area
            $hwnd = $h
        }
    }
}
if ($hwnd -eq [IntPtr]::Zero) { throw "Подходящее окно процесса «$Process» не найдено" }

[void][Win]::ShowWindow($hwnd, 9)   # SW_RESTORE
[void][Win]::SetForegroundWindow($hwnd)
Start-Sleep -Milliseconds 900

$rect = New-Object Win+RECT
if (-not [Win]::GetWindowRect($hwnd, [ref]$rect)) { throw "Не удалось узнать размеры окна" }
$w = $rect.Right - $rect.Left
$h = $rect.Bottom - $rect.Top
if ($w -le 0 -or $h -le 0) { throw "Окно нулевого размера" }

$bmp = New-Object System.Drawing.Bitmap $w, $h
$g = [System.Drawing.Graphics]::FromImage($bmp)
if ($Mode -eq 'screen') {
    # Копируем область экрана: так видно содержимое WebView2
    $g.CopyFromScreen($rect.Left, $rect.Top, 0, 0, (New-Object System.Drawing.Size $w, $h))
} else {
    $hdc = $g.GetHdc()
    # 2 = PW_RENDERFULLCONTENT: снимает и содержимое веб-интерфейса
    [void][Win]::PrintWindow($hwnd, $hdc, 2)
    $g.ReleaseHdc($hdc)
}
$g.Dispose()

$dir = Split-Path -Parent $Out
if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
Write-Host "Снимок окна «$([Win]::TitleOf($hwnd))» ($w x $h) сохранён: $Out"
