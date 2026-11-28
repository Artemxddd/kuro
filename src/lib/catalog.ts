import { invoke } from "@tauri-apps/api/core";
import type { Track } from "./types";
import { yandex } from "./providers/registry";
import type { YTrack } from "./providers/yandex.svelte";
import { library } from "./library.svelte";

/** Каталог Яндекс Музыки: поиск, исполнители, альбомы */

export interface CArtist {
  id: string;
  name: string;
  cover: string | null;
  genres: string[];
}

export interface CAlbum {
  id: string;
  title: string;
  artist: string;
  artistId: string | null;
  year: number | null;
  cover: string | null;
  trackCount: number;
  kind: string;
}

export interface CatalogSearch {
  tracks: Track[];
  artists: CArtist[];
  albums: CAlbum[];
  bestType: string | null;
  bestId: string | null;
}

export interface ArtistPage {
  artist: CArtist;
  description: string | null;
  popular: Track[];
  albums: CAlbum[];
  also: CAlbum[];
  similar: CArtist[];
  likes: number | null;
  listeners: number | null;
}

export interface AlbumPage {
  album: CAlbum;
  tracks: Track[];
  genre: string | null;
}

const cache = new Map<string, unknown>();

async function cached<T>(key: string, fn: () => Promise<T>): Promise<T> {
  if (cache.has(key)) return cache.get(key) as T;
  const v = await fn();
  cache.set(key, v);
  if (cache.size > 60) cache.delete(cache.keys().next().value!);
  return v;
}

const conv = (list: YTrack[]) => {
  const t = list.map((x) => yandex.toTrack(x));
  library.remember(t);
  return t;
};

export const catalogReady = () => !!yandex.account;

export function searchCatalog(text: string): Promise<CatalogSearch> {
  return cached(`s:${text.toLowerCase()}`, async () => {
    const r = await invoke<Omit<CatalogSearch, "tracks"> & { tracks: YTrack[] }>("yandex_search", { text });
    return { ...r, tracks: conv(r.tracks) };
  });
}

export function artistPage(id: string): Promise<ArtistPage> {
  return cached(`a:${id}`, async () => {
    const r = await invoke<Omit<ArtistPage, "popular"> & { popular: YTrack[] }>("yandex_artist", { id });
    return { ...r, popular: conv(r.popular) };
  });
}

export function albumPage(id: string): Promise<AlbumPage> {
  return cached(`al:${id}`, async () => {
    const r = await invoke<Omit<AlbumPage, "tracks"> & { tracks: YTrack[] }>("yandex_album", { id });
    return { ...r, tracks: conv(r.tracks) };
  });
}

/** Ищет исполнителя в каталоге по точному имени (для локальных треков) */
export async function findArtistId(name: string): Promise<string | null> {
  const r = await searchCatalog(name);
  const n = name.trim().toLowerCase();
  return r.artists.find((a) => a.name.trim().toLowerCase() === n)?.id ?? null;
}

export function fmtCount(n: number | null | undefined): string {
  if (!n) return "";
  if (n >= 1e6) return `${(n / 1e6).toFixed(1).replace(".0", "")} млн`;
  if (n >= 1e3) return `${Math.round(n / 1e3)} тыс.`;
  return String(n);
}
