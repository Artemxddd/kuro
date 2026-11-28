import { fade, fly, scale } from "svelte/transition";
import { cubicOut } from "svelte/easing";
import { settings } from "./settings.svelte";

/**
 * Общие переходы интерфейса. Длительность берётся из настроек: если анимации
 * выключены, переходы мгновенные, а скорость берётся из «Скорость анимаций».
 */
export function dur(ms: number): number {
  const a = settings.appearance;
  if (!a.animations) return 0;
  return Math.round(ms / Math.max(0.1, a.animSpeed));
}

/** Правая панель выезжает из-за края */
export const panelIn = (node: Element) =>
  fly(node, { duration: dur(300), x: 30, opacity: 0, easing: cubicOut });
export const panelOut = (node: Element) =>
  fly(node, { duration: dur(200), x: 30, opacity: 0, easing: cubicOut });

/** Прозрачное появление и исчезновение */
export const fadeIn = (node: Element) => fade(node, { duration: dur(260) });
export const fadeOut = (node: Element) => fade(node, { duration: dur(200) });

/** Лёгкое увеличение — для карточек и всплывающих элементов */
export const popIn = (node: Element) => scale(node, { duration: dur(240), start: 0.94, easing: cubicOut });
export const popOut = (node: Element) => scale(node, { duration: dur(160), start: 0.96, easing: cubicOut });

/** Меню выпадает сверху */
export const dropIn = (node: Element) => fly(node, { duration: dur(180), y: -8, opacity: 0, easing: cubicOut });
