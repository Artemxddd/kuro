import { convertFileSrc, invoke } from "@tauri-apps/api/core";

export type ThemeId = "midnight" | "aurora" | "neon" | "sunset" | "ocean" | "holo" | "sakura" | "graphite" | "morning";
export type BgAnim = "blobs" | "holo" | "neon" | "waves" | "none";
export type FontId = "manrope" | "onest" | "inter" | "unbounded" | "comfortaa" | "jetbrains" | "system";
/** Рамка по краю окна: нет / тонкая линия / линия с цветом акцента */
export type FrameStyle = "none" | "thin" | "accent";

export interface ThemePreset {
  name: string;
  dark: boolean;
  bg: string;
  text: string;
  muted: string;
  accent: string;
  accent2: string;
  /** Цвета пятен анимированного фона */
  blobs: string[];
  anim: BgAnim;
}

export const THEMES: Record<ThemeId, ThemePreset> = {
  midnight: { name: "Полночь", dark: true, bg: "#0b0b13", text: "#ecebf5", muted: "#8d8ba3", accent: "#7c5cff", accent2: "#22d3ee", blobs: ["#3b2a8a", "#123a5c", "#2a1650"], anim: "blobs" },
  aurora: { name: "Аврора", dark: true, bg: "#05110f", text: "#e8fbf5", muted: "#86a8a0", accent: "#34d399", accent2: "#a78bfa", blobs: ["#0f766e", "#7c3aed", "#10b981", "#0ea5e9"], anim: "blobs" },
  neon: { name: "Неон", dark: true, bg: "#0a0414", text: "#fbeffd", muted: "#a58bb4", accent: "#ff2bd6", accent2: "#00e5ff", blobs: ["#ff2bd6", "#5b21b6", "#00e5ff"], anim: "neon" },
  sunset: { name: "Закат", dark: true, bg: "#140808", text: "#fff1eb", muted: "#bf958a", accent: "#ff7a45", accent2: "#ff3d81", blobs: ["#c2410c", "#be185d", "#7c2d12", "#f59e0b"], anim: "blobs" },
  ocean: { name: "Океан", dark: true, bg: "#03101c", text: "#e6f6ff", muted: "#7f9fb3", accent: "#38bdf8", accent2: "#2dd4bf", blobs: ["#0c4a6e", "#0e7490", "#1e3a8a"], anim: "waves" },
  holo: { name: "Голограмма", dark: true, bg: "#0c0c14", text: "#f5f3ff", muted: "#9b98b5", accent: "#c084fc", accent2: "#5eead4", blobs: ["#f0abfc", "#93c5fd", "#5eead4", "#fde68a"], anim: "holo" },
  sakura: { name: "Сакура", dark: true, bg: "#150a12", text: "#fdf0f6", muted: "#b893a6", accent: "#f472b6", accent2: "#fbbf24", blobs: ["#9d174d", "#6b21a8", "#be123c"], anim: "blobs" },
  graphite: { name: "Графит", dark: true, bg: "#111113", text: "#ededf0", muted: "#8a8a94", accent: "#e4e4e7", accent2: "#a1a1aa", blobs: [], anim: "none" },
  morning: { name: "Утро", dark: false, bg: "#f4f2fb", text: "#1b1830", muted: "#6e6a86", accent: "#6d4aff", accent2: "#ec4899", blobs: ["#c4b5fd", "#a5f3fc", "#fbcfe8"], anim: "blobs" },
};

export const FONTS: Record<FontId, { name: string; css: string }> = {
  manrope: { name: "Manrope", css: "'Manrope Variable', 'Segoe UI', sans-serif" },
  onest: { name: "Onest", css: "'Onest Variable', 'Segoe UI', sans-serif" },
  inter: { name: "Inter", css: "'Inter Variable', 'Segoe UI', sans-serif" },
  unbounded: { name: "Unbounded", css: "'Unbounded Variable', 'Segoe UI', sans-serif" },
  comfortaa: { name: "Comfortaa", css: "'Comfortaa Variable', 'Segoe UI', sans-serif" },
  jetbrains: { name: "JetBrains Mono", css: "'JetBrains Mono Variable', Consolas, monospace" },
  system: { name: "Системный", css: "'Segoe UI Variable', 'Segoe UI', system-ui, sans-serif" },
};

export interface Background {
  kind: "theme" | "color" | "image" | "video";
  color: string;
  path: string;
  /** Затемнение поверх фона, 0..0.9 */
  dim: number;
  /** Размытие фона, px */
  blur: number;
  fit: "cover" | "contain";
}

export interface Appearance {
  theme: ThemeId;
  accent: string;
  accent2: string;
  font: FontId;
  headingFont: FontId;
  fontScale: number;
  radius: number;
  /** Плотность стеклянных панелей, 0..1 */
  panelOpacity: number;
  /** Размытие под панелями, px */
  glassBlur: number;
  borders: boolean;
  /** Рамка по краю окна */
  windowFrame: FrameStyle;
  glow: boolean;
  animations: boolean;
  animSpeed: number;
  density: "compact" | "normal" | "comfy";
  sidebarWidth: number;
  background: Background;
}

export function defaultAppearance(theme: ThemeId = "midnight"): Appearance {
  const t = THEMES[theme];
  return {
    theme,
    accent: t.accent,
    accent2: t.accent2,
    font: "manrope",
    headingFont: "unbounded",
    fontScale: 1,
    radius: 16,
    panelOpacity: 0.55,
    glassBlur: 24,
    borders: false,
    windowFrame: "thin",
    glow: true,
    animations: true,
    animSpeed: 1,
    density: "normal",
    sidebarWidth: 250,
    background: { kind: "theme", color: t.bg, path: "", dim: 0.25, blur: 0, fit: "cover" },
  };
}

function hexToRgb(hex: string): [number, number, number] {
  let h = hex.replace("#", "");
  if (h.length === 3) h = h.split("").map((c) => c + c).join("");
  const n = parseInt(h.slice(0, 6), 16) || 0;
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export function rgba(hex: string, a: number) {
  const [r, g, b] = hexToRgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${a})`;
}

export function mediaSrc(path: string) {
  if (!path) return "";
  try {
    return convertFileSrc(path);
  } catch {
    return path;
  }
}

/** Подгоняет цвет фона webview под тему: по краям окна не остаётся белой полосы */
export function syncWindowBackground(a: Appearance) {
  const t = THEMES[a.theme] ?? THEMES.midnight;
  const [r, g, b] = hexToRgb(t.bg);
  invoke("set_window_bg", { r, g, b }).catch(() => {});
}

/** Переносит настройки оформления в CSS-переменные корня документа */
export function applyAppearance(a: Appearance, root: HTMLElement = document.documentElement) {
  const t = THEMES[a.theme] ?? THEMES.midnight;
  const fg = t.dark ? "255, 255, 255" : "20, 16, 40";
  const s = root.style;
  s.setProperty("--bg", t.bg);
  s.setProperty("--bg-rgb", hexToRgb(t.bg).join(", "));
  s.setProperty("--text", t.text);
  s.setProperty("--muted", t.muted);
  s.setProperty("--accent", a.accent);
  s.setProperty("--accent2", a.accent2);
  s.setProperty("--glass", rgba(t.bg, a.panelOpacity));
  s.setProperty("--glass-strong", rgba(t.bg, Math.min(1, a.panelOpacity + 0.25)));
  s.setProperty("--panel", `rgba(${fg}, ${t.dark ? 0.05 : 0.05})`);
  s.setProperty("--panel-2", `rgba(${fg}, ${t.dark ? 0.09 : 0.08})`);
  s.setProperty("--panel-3", `rgba(${fg}, ${t.dark ? 0.14 : 0.12})`);
  s.setProperty("--line", a.borders ? `rgba(${fg}, ${t.dark ? 0.1 : 0.12})` : "transparent");
  s.setProperty("--line-soft", `rgba(${fg}, ${t.dark ? 0.06 : 0.08})`);

  // Рамка по краю окна: тонкая линия, линия цветом акцента или совсем без неё
  const frame = a.windowFrame ?? "thin";
  if (frame === "none") {
    s.setProperty("--frame-width", "0px");
    s.setProperty("--frame-color", "transparent");
    s.setProperty("--frame-glow", "transparent");
  } else if (frame === "accent") {
    s.setProperty("--frame-width", "1px");
    s.setProperty("--frame-color", `color-mix(in srgb, ${a.accent} 60%, transparent)`);
    s.setProperty("--frame-glow", `color-mix(in srgb, ${a.accent} 22%, transparent)`);
  } else {
    s.setProperty("--frame-width", "1px");
    s.setProperty("--frame-color", `rgba(${fg}, ${t.dark ? 0.13 : 0.12})`);
    s.setProperty("--frame-glow", "transparent");
  }
  s.setProperty("--blur", `${a.glassBlur}px`);
  s.setProperty("--radius", `${a.radius}px`);
  s.setProperty("--radius-sm", `${Math.max(4, a.radius * 0.6)}px`);
  s.setProperty("--font", FONTS[a.font]?.css ?? FONTS.manrope.css);
  s.setProperty("--font-head", FONTS[a.headingFont]?.css ?? FONTS.unbounded.css);
  s.setProperty("--fs", `${14 * a.fontScale}px`);
  s.setProperty("--anim", `${1 / Math.max(0.1, a.animSpeed)}`);
  s.setProperty("--sidebar", `${a.sidebarWidth}px`);
  s.setProperty("--row-pad", a.density === "compact" ? "3px" : a.density === "comfy" ? "10px" : "6px");
  s.setProperty("--glow", a.glow ? "1" : "0");
  root.dataset.theme = a.theme;
  root.classList.toggle("light", !t.dark);
  root.classList.toggle("no-anim", !a.animations);
  root.style.colorScheme = t.dark ? "dark" : "light";
}
