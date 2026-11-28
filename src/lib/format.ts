export function fmtTime(sec: number): string {
  if (!isFinite(sec) || sec < 0) sec = 0;
  const s = Math.floor(sec % 60);
  const m = Math.floor(sec / 60) % 60;
  const h = Math.floor(sec / 3600);
  const ss = s.toString().padStart(2, "0");
  return h ? `${h}:${m.toString().padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

const NAMES: Record<string, string> = {
  control: "Ctrl", ctrl: "Ctrl", alt: "Alt", shift: "Shift", super: "Win",
  Space: "Пробел", ArrowRight: "→", ArrowLeft: "←", ArrowUp: "↑", ArrowDown: "↓",
};

/** "ctrl+alt+KeyM" → "Ctrl + Alt + M" */
export function prettyHotkey(accel: string): string {
  if (!accel) return "";
  return accel
    .split("+")
    .map((p) => NAMES[p] ?? p.replace(/^Key/, "").replace(/^Digit/, ""))
    .join(" + ");
}
