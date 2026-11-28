/**
 * Текст песни для мобильной версии.
 *
 * Ядро ищет текст по цепочке источников и отдаёт LRC с метками времени.
 * Здесь он разбирается на строки, а подсветка идёт по словам.
 */
import { getLyrics } from "./api";
import { alignLines, parseLrc } from "./align";
import { player } from "./player.svelte";
import type { LyricsLine, Track } from "./types";

export const lyrics = $state({
  /** Строки с метками времени */
  lines: [] as LyricsLine[],
  /** Обычный текст — если меток времени нет */
  plain: "",
  /** Откуда взят текст */
  source: "",
  /** Идёт ли загрузка */
  loading: false,
  /** Что не получилось */
  error: "",
  /** Какой трек загружен — чтобы не качать одно и то же дважды */
  trackKey: "",
});

function reset() {
  lyrics.lines = [];
  lyrics.plain = "";
  lyrics.source = "";
  lyrics.error = "";
  lyrics.trackKey = "";
}

/** Загружает текст для трека. Пустой трек — очищает экран. */
export async function loadLyrics(track: Track | null) {
  if (!track) {
    reset();
    return;
  }
  const key = `${track.providerId}:${track.id}`;
  if (key === lyrics.trackKey) return;
  lyrics.trackKey = key;
  lyrics.loading = true;
  lyrics.error = "";
  lyrics.lines = [];
  lyrics.plain = "";
  lyrics.source = "";

  try {
    const r = await getLyrics({
      providerId: track.providerId,
      id: track.id,
      title: track.title,
      artist: track.artist,
      album: track.album ?? "",
      duration: track.duration ?? 0,
    });
    if (r?.synced) {
      lyrics.lines = alignLines(parseLrc(r.synced));
      lyrics.source = r.source ?? "";
    } else if (r?.plain) {
      lyrics.plain = r.plain;
      lyrics.source = r.source ?? "";
    } else {
      const tried = r?.tried?.length ? ` Проверили: ${r.tried.join(", ")}.` : "";
      lyrics.error = `Текст песни не нашёлся.${tried}`;
    }
  } catch (e) {
    lyrics.error = e instanceof Error ? e.message : String(e);
  } finally {
    lyrics.loading = false;
  }
}

/**
 * Номер строки, которая звучит сейчас: последняя, чьё время уже прошло.
 */
export function activeLine(): number {
  const t = player.position;
  let idx = -1;
  for (let i = 0; i < lyrics.lines.length; i++) {
    if (lyrics.lines[i].t <= t + 0.25) idx = i;
    else break;
  }
  return idx;
}
