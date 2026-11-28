import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import type { Track } from "./types";

/** Запись оффлайн-кэша: трек, сохранённый на диск */
export interface CacheItem {
  id: string;
  providerId: string;
  trackId: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
  cover?: string | null;
  /** Абсолютный путь к файлу */
  file: string;
  /** Размер в байтах */
  size: number;
  addedAt: number;
}

/** Итог пакетного сохранения */
export interface CacheBatchResult {
  added: number;
  skipped: number;
  failed: string[];
}

/** Сводка по кэшу */
export interface CacheStats {
  count: number;
  bytes: number;
  path: string;
}

/** Ключ записи: сервис + id трека */
export function cacheId(providerId: string, trackId: string) {
  return `${providerId}:${trackId}`;
}

/** Всё, что нужно, чтобы опознать трек: сервис и id */
export interface TrackRef {
  providerId: string;
  id: string;
}

/**
 * Оффлайн-кэш: треки скачиваются на диск, и их можно слушать без интернета.
 * Кэш живёт в папке приложения, список — в ядре (src-tauri/src/cache.rs).
 */
class Cache {
  items = $state<CacheItem[]>([]);
  ready = $state(false);
  busy = $state(false);
  error = $state<string | null>(null);
  /** Ход пакетного сохранения: сделано из скольких */
  progress = $state<{ done: number; total: number } | null>(null);

  async init() {
    await this.refresh();
    this.ready = true;
  }

  async refresh() {
    try {
      this.items = await invoke<CacheItem[]>("cache_list");
    } catch (e) {
      this.error = String(e);
    }
  }

  /** Есть ли трек в кэше */
  has(track: TrackRef) {
    return this.items.some((i) => i.providerId === track.providerId && i.trackId === track.id);
  }

  /** Запись кэша для трека */
  get(track: TrackRef) {
    return this.items.find((i) => i.providerId === track.providerId && i.trackId === track.id);
  }

  /** Путь к сохранённому файлу — если трек лежит в кэше */
  pathFor(track: TrackRef): string | null {
    return this.get(track)?.file ?? null;
  }

  /** Ссылка на локальный файл через протокол ядра (нужен для эквалайзера) */
  urlFor(track: TrackRef): string | null {
    const path = this.pathFor(track);
    return path ? convertFileSrc(`f:${path}`, "stream") : null;
  }

  private request(track: Track) {
    return {
      providerId: track.providerId,
      trackId: track.id,
      title: track.title,
      artist: track.artist,
      album: track.album,
      duration: track.duration,
      cover: track.cover ?? null,
    };
  }

  /** Сохранить один трек */
  async add(track: Track): Promise<boolean> {
    this.busy = true;
    this.error = null;
    try {
      await invoke("cache_add", { req: this.request(track) });
      await this.refresh();
      return true;
    } catch (e) {
      this.error = String(e);
      return false;
    } finally {
      this.busy = false;
    }
  }

  /** Сохранить много треков (плейлист) */
  async addMany(tracks: Track[]): Promise<CacheBatchResult> {
    this.busy = true;
    this.error = null;
    this.progress = { done: 0, total: tracks.length };
    try {
      const result = await invoke<CacheBatchResult>("cache_add_many", { reqs: tracks.map((t) => this.request(t)) });
      await this.refresh();
      if (result.failed.length) this.error = `Не удалось сохранить: ${result.failed.slice(0, 3).join("; ")}`;
      return result;
    } catch (e) {
      this.error = String(e);
      return { added: 0, skipped: 0, failed: [String(e)] };
    } finally {
      this.busy = false;
      this.progress = null;
    }
  }

  /** Убрать трек из кэша */
  async remove(track: TrackRef): Promise<boolean> {
    this.busy = true;
    this.error = null;
    try {
      await invoke("cache_remove", { id: cacheId(track.providerId, track.id) });
      await this.refresh();
      return true;
    } catch (e) {
      this.error = String(e);
      return false;
    } finally {
      this.busy = false;
    }
  }

  /** Очистить кэш целиком */
  async clear(): Promise<boolean> {
    this.busy = true;
    this.error = null;
    try {
      const message = await invoke<string>("cache_clear");
      if (message && !message.startsWith("Кэш очищен.")) this.error = message;
      await this.refresh();
      return true;
    } catch (e) {
      this.error = String(e);
      return false;
    } finally {
      this.busy = false;
    }
  }

  async stats(): Promise<CacheStats> {
    try {
      return await invoke<CacheStats>("cache_stats");
    } catch {
      return { count: this.items.length, bytes: 0, path: "" };
    }
  }

  /** Красиво: «12 треков · 48 МБ» */
  summary() {
    const bytes = this.items.reduce((s, i) => s + (i.size || 0), 0);
    const mb = bytes / (1024 * 1024);
    const size = mb >= 1024 ? `${(mb / 1024).toFixed(1)} ГБ` : `${mb.toFixed(1)} МБ`;
    const word = (n: number, one: string, few: string, many: string) => {
      const m10 = n % 10;
      const m100 = n % 100;
      if (m10 === 1 && m100 !== 11) return one;
      if (m10 >= 2 && m10 <= 4 && (m100 < 12 || m100 > 14)) return few;
      return many;
    };
    return `${this.items.length} ${word(this.items.length, "трек", "трека", "треков")} · ${size}`;
  }
}

export const cache = new Cache();
