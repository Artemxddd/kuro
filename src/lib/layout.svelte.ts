/**
 * Раскладка интерфейса: где стоят панели, какие из них видны и какого размера зоны.
 *
 * Три зоны-«дока»: слева, справа и снизу. Центр занят содержимым (страницей)
 * и не перемещается. Панели можно таскать между зонами и внутри зоны, прятать
 * и показывать, а размеры зон тянуть мышью. Всё это работает в отдельном
 * режиме редактирования — как в OBS Studio или Premiere Pro.
 *
 * Раскладка хранится отдельно от настроек, в ключе layout.v1.
 */
import { readJson, writeJson } from "./storage";

export type PanelId = "nav" | "player" | "queue" | "lyrics" | "eq";
export type ZoneId = "left" | "right" | "bottom";

export interface PanelLayout {
  id: PanelId;
  /** Зона, где стоит панель */
  zone: ZoneId;
  /** Панель показывается */
  visible: boolean;
}

export interface LayoutData {
  panels: PanelLayout[];
  /** Ширина левой зоны, px */
  leftWidth: number;
  /** Ширина правой зоны, px */
  rightWidth: number;
  /** Высота нижней зоны, px */
  bottomHeight: number;
}

export const PANEL_TITLES: Record<PanelId, string> = {
  nav: "Навигация",
  player: "Плеер",
  queue: "Очередь",
  lyrics: "Текст песни",
  eq: "Эквалайзер",
};

export const ZONE_TITLES: Record<ZoneId, string> = {
  left: "Слева",
  right: "Справа",
  bottom: "Снизу",
};

/** Границы, внутри которых размер зоны не выходит */
export const LIMITS = {
  leftWidth: { min: 180, max: 560 },
  rightWidth: { min: 240, max: 720 },
  bottomHeight: { min: 64, max: 460 },
};

const KEY = "layout.v1";

export function defaultLayout(): LayoutData {
  return {
    panels: [
      { id: "nav", zone: "left", visible: true },
      { id: "player", zone: "bottom", visible: true },
      { id: "queue", zone: "right", visible: false },
      { id: "lyrics", zone: "right", visible: false },
      { id: "eq", zone: "right", visible: false },
    ],
    leftWidth: 250,
    rightWidth: 340,
    bottomHeight: 104,
  };
}

function clamp(v: number, min: number, max: number) {
  return Math.min(max, Math.max(min, v));
}

function load(): LayoutData {
  const def = defaultLayout();
  const saved = readJson<Partial<LayoutData> | null>(KEY, null);
  if (!saved || !Array.isArray(saved.panels)) return def;
  const list = saved.panels;
  // Неизвестные и потерянные панели возвращаем к значению по умолчанию
  const panels = def.panels.map((p) => {
    const s = list.find((x) => x.id === p.id);
    if (!s) return p;
    return {
      id: p.id,
      zone: (s.zone ?? p.zone) in ZONE_TITLES ? (s.zone as ZoneId) : p.zone,
      visible: typeof s.visible === "boolean" ? s.visible : p.visible,
    };
  });
  return {
    panels,
    leftWidth: clamp(saved.leftWidth ?? def.leftWidth, LIMITS.leftWidth.min, LIMITS.leftWidth.max),
    rightWidth: clamp(saved.rightWidth ?? def.rightWidth, LIMITS.rightWidth.min, LIMITS.rightWidth.max),
    bottomHeight: clamp(saved.bottomHeight ?? def.bottomHeight, LIMITS.bottomHeight.min, LIMITS.bottomHeight.max),
  };
}

/** Текущая раскладка */
export const layout = $state<LayoutData>(load());

/** Включён ли режим редактирования интерфейса */
let editingOn = $state(false);

/** Текущее перетаскивание панели */
export const drag = $state<{
  id: PanelId | null;
  zone: ZoneId | null;
  index: number;
  x: number;
  y: number;
}>({ id: null, zone: null, index: 0, x: 0, y: 0 });

let saveTimer: ReturnType<typeof setTimeout> | undefined;

/** Сохраняет раскладку (с задержкой, чтобы не писать в хранилище на каждый кадр) */
export function saveLayout() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => writeJson(KEY, $state.snapshot(layout)), 200);
}

/** Панель по идентификатору */
export function panel(id: PanelId): PanelLayout | undefined {
  return layout.panels.find((p) => p.id === id);
}

/** Показывается ли панель */
export function isVisible(id: PanelId): boolean {
  return !!panel(id)?.visible;
}

/** Панели зоны в том порядке, в котором они стоят */
export function panelsIn(zone: ZoneId): PanelLayout[] {
  return layout.panels.filter((p) => p.zone === zone && p.visible);
}

/** Прячет или показывает панель */
export function setVisible(id: PanelId, visible: boolean) {
  const p = panel(id);
  if (!p || p.visible === visible) return;
  p.visible = visible;
  saveLayout();
}

/** Переключает видимость панели */
export function togglePanel(id: PanelId) {
  const p = panel(id);
  if (!p) return;
  p.visible = !p.visible;
  saveLayout();
}

/**
 * Переносит панель в зону на указанное место. Порядок панелей внутри зоны
 * задаётся порядком элементов в layout.panels.
 */
export function movePanel(id: PanelId, zone: ZoneId, index: number) {
  const p = panel(id);
  if (!p) return;
  p.zone = zone;
  p.visible = true;
  const target = layout.panels.filter((x) => x.zone === zone && x.id !== id);
  const at = clamp(index, 0, target.length);
  target.splice(at, 0, p);
  const others = layout.panels.filter((x) => x.zone !== zone && x.id !== id);
  layout.panels = [...others, ...target];
  saveLayout();
}

/** Меняет размер зоны */
export function setZoneSize(zone: ZoneId, value: number) {
  if (zone === "left") {
    const l = LIMITS.leftWidth;
    layout.leftWidth = clamp(value, l.min, l.max);
  } else if (zone === "right") {
    const l = LIMITS.rightWidth;
    layout.rightWidth = clamp(value, l.min, l.max);
  } else {
    const l = LIMITS.bottomHeight;
    layout.bottomHeight = clamp(value, l.min, l.max);
  }
  saveLayout();
}

/** Возвращает заводскую раскладку */
export function resetLayout() {
  Object.assign(layout, defaultLayout());
  saveLayout();
}

/** Включает или выключает режим редактирования */
export function isEditing(): boolean {
  return editingOn;
}

export function setEditing(on: boolean) {
  editingOn = on;
  if (!on) {
    drag.id = null;
    drag.zone = null;
  }
}
