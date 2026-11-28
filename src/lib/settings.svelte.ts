import { invoke } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import type { Settings, WidgetAppearance } from "./types";
import { defaultAppearance, FONTS } from "./theme";
import { defaultEq } from "./audio";
import { storeKey } from "./storage";

const KEY = "settings.v1";

export function defaultSettings(): Settings {
  return {
    appearance: defaultAppearance(),
    ui: { collapsed: {} },
    eq: defaultEq(),
    playback: { smoothPause: true, resume: true },
    volume: 0.8,
    widget: {
      enabled: true,
      layout: "classic",
      corner: "bottom-right",
      margin: 16,
      width: 380,
      height: 124,
      style: "glass",
      opacity: 0.94,
      radius: 20,
      showCover: true,
      showVolume: true,
      autoHide: 6,
      showOnTrackChange: true,
      showOnHotkey: true,
      hover: "spot",
      hoverDelay: 450,
      trayHover: true,
      trayClick: "main",
      pinned: false,
      showLyrics: true,
      hoverOnlyWhenPlaying: true,
      hideWhenAppOpen: true,
    },
    hotkeys: {
      "toggle-widget": "ctrl+alt+KeyM",
      "play-pause": "ctrl+alt+Space",
      next: "ctrl+alt+ArrowRight",
      prev: "ctrl+alt+ArrowLeft",
      "volume-up": "ctrl+alt+ArrowUp",
      "volume-down": "ctrl+alt+ArrowDown",
      "toggle-repeat": "",
      "toggle-shuffle": "",
      "toggle-mute": "",
      "toggle-like": "",
    },
    mediaKeys: true,
    spotifyClientId: "",
    folders: [],
    cacheLikes: false,
    speechApiKey: "",
    speechBaseUrl: "https://api.openai.com/v1",
    speechLanguage: "",
  };
}

function load(): Settings {
  const def = defaultSettings();
  try {
    const raw = localStorage.getItem(storeKey(KEY));
    if (!raw) return def;
    const saved = JSON.parse(raw) as Partial<Settings> & { accent?: string };
    const appearance = { ...def.appearance, ...(saved.appearance ?? {}) };
    appearance.background = { ...def.appearance.background, ...(saved.appearance?.background ?? {}) };
    // Старые версии хранили только акцентный цвет
    if (!saved.appearance && saved.accent) appearance.accent = saved.accent;
    delete saved.accent;
    return {
      ...def,
      ...saved,
      appearance,
      ui: { ...def.ui, ...(saved.ui ?? {}) },
      eq: { ...def.eq, ...(saved.eq ?? {}) },
      playback: { ...def.playback, ...(saved.playback ?? {}) },
      widget: { ...def.widget, ...(saved.widget ?? {}) },
      hotkeys: { ...def.hotkeys, ...(saved.hotkeys ?? {}) },
    };
  } catch {
    return def;
  }
}

export const settings = $state<Settings>(load());

/** Перечитывает настройки другого профиля (после входа в аккаунт) */
export function reloadSettings() {
  const fresh = load();
  for (const key of Object.keys(fresh) as (keyof Settings)[]) {
    (settings as unknown as Record<string, unknown>)[key] = fresh[key];
  }
}

/** Ошибки регистрации горячих клавиш (например, сочетание занято) */
export const hotkeyStatus = $state({ errors: [] as string[] });

let saveTimer: ReturnType<typeof setTimeout> | undefined;
export function saveSettings() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    localStorage.setItem(storeKey(KEY), JSON.stringify($state.snapshot(settings)));
  }, 250);
}

export function widgetAppearance(): WidgetAppearance {
  const a = settings.appearance;
  return {
    widget: $state.snapshot(settings.widget),
    accent: a.accent,
    accent2: a.accent2,
    font: FONTS[a.font]?.css ?? FONTS.manrope.css,
    animations: a.animations,
  };
}

/** Передаёт настройки виджета и горячих клавиш в Rust-ядро и в окно виджета */
export async function applyNative() {
  const w = settings.widget;
  await invoke("apply_widget_config", {
    config: {
      corner: w.corner,
      margin: w.margin,
      width: w.width,
      height: w.height,
      hover: w.hover,
      hoverDelay: w.hoverDelay,
      trayHover: w.trayHover,
      trayClick: w.trayClick,
      enabled: w.enabled,
      hoverOnlyWhenPlaying: w.hoverOnlyWhenPlaying,
      hideWhenAppOpen: w.hideWhenAppOpen,
    },
  }).catch(console.error);
  await invoke("set_widget_pinned", { pinned: w.pinned }).catch(console.error);
  await emit("widget-settings", widgetAppearance());
}

export async function applyHotkeys() {
  hotkeyStatus.errors = await invoke<string[]>("apply_hotkeys", {
    config: { bindings: $state.snapshot(settings.hotkeys), mediaKeys: settings.mediaKeys },
  }).catch((e) => [String(e)]);
}
