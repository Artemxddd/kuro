// Помощник для проверки окон приложения: видимость окна по заголовку.
// Используется в scripts/window-check.ps1
using System;
using System.Text;
using System.Runtime.InteropServices;

public class WinProbe
{
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool EnumWindows(EnumWindowsProc cb, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern int GetWindowText(IntPtr hWnd, StringBuilder text, int count);

    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);

    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int x, int y);

    [DllImport("user32.dll")]
    public static extern bool GetCursorPos(out POINT point);

    [DllImport("user32.dll")]
    public static extern IntPtr MonitorFromWindow(IntPtr hWnd, uint flags);

    [DllImport("user32.dll")]
    public static extern bool GetMonitorInfo(IntPtr monitor, ref MONITORINFO info);

    [StructLayout(LayoutKind.Sequential)]
    public struct POINT { public int X; public int Y; }

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT2 { public int Left, Top, Right, Bottom; }

    [StructLayout(LayoutKind.Sequential)]
    public struct MONITORINFO
    {
        public int cbSize;
        public RECT2 rcMonitor;
        public RECT2 rcWork;
        public uint dwFlags;
    }

    /// Рабочая область экрана, на котором лежит окно (без панели задач)
    public static int[] WorkArea(IntPtr hWnd)
    {
        IntPtr monitor = MonitorFromWindow(hWnd, 2); // MONITOR_DEFAULTTONEAREST
        var info = new MONITORINFO();
        info.cbSize = Marshal.SizeOf(typeof(MONITORINFO));
        GetMonitorInfo(monitor, ref info);
        return new int[] { info.rcWork.Left, info.rcWork.Top, info.rcWork.Right, info.rcWork.Bottom };
    }

    /// Перевести курсор в точку экрана
    public static void MoveMouse(int x, int y)
    {
        SetCursorPos(x, y);
    }

    /// Текущее положение курсора
    public static int[] Cursor()
    {
        POINT p;
        GetCursorPos(out p);
        return new int[] { p.X, p.Y };
    }

    /// Возвращает "видимо" или "скрыто" для окон с подстрокой в заголовке
    public static string State(uint processId, string titlePart)
    {
        string result = "нет окна";
        EnumWindows(delegate(IntPtr hWnd, IntPtr lParam)
        {
            uint pid;
            GetWindowThreadProcessId(hWnd, out pid);
            if (pid != processId) return true;
            var sb = new StringBuilder(512);
            GetWindowText(hWnd, sb, 512);
            var title = sb.ToString();
            if (title.IndexOf(titlePart, StringComparison.OrdinalIgnoreCase) >= 0)
            {
                result = IsWindowVisible(hWnd) ? "видимо" : "скрыто";
            }
            return true;
        }, IntPtr.Zero);
        return result;
    }

    /// Все окна процесса: заголовок и видимость
    public static string List(uint processId)
    {
        var sb = new StringBuilder();
        EnumWindows(delegate(IntPtr hWnd, IntPtr lParam)
        {
            uint pid;
            GetWindowThreadProcessId(hWnd, out pid);
            if (pid != processId) return true;
            var t = new StringBuilder(512);
            GetWindowText(hWnd, t, 512);
            if (t.Length > 0)
            {
                sb.Append("[" + (IsWindowVisible(hWnd) ? "видимо" : "скрыто") + "] ");
                sb.Append(t.ToString());
                sb.Append("; ");
            }
            return true;
        }, IntPtr.Zero);
        return sb.ToString();
    }
}
