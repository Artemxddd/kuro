import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Playlist, Track } from "../types";
import type { MusicProvider, StreamRef } from "./provider";
import { LocalPlaylists, readJson, writeJson } from "./store";

export interface ScTrack {
  id: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
  cover: string | null;
  permalink: string;
  playable: boolean;
}

/** Аккаунт SoundCloud */
export interface ScAccount {
  connected: boolean;
  id: string;
  username: string;
  permalink: string;
  avatar: string | null;
}

/** Плейлист аккаунта SoundCloud */
export interface ScPlaylist {
  id: string;
  title: string;
  count: number;
  cover: string | null;
}

interface ScStream {
  kind: "direct" | "hls";
  url: string;
}

const LIBRARY_KEY = "soundcloud.library";
const K = {
  account: "soundcloud.account",
  likes: "soundcloud.likes",
  playlists: "soundcloud.accountPlaylists",
  syncedAt: "soundcloud.syncedAt",
};

/** Служебный id плейлиста «Мне нравится» аккаунта */
const LIKED_ID = "sc-liked";

/** Кодирование адреса для прокси stream:// (совпадает с base64url без padding в Rust) */
function b64url(s: string): string {
  const bytes = new TextEncoder().encode(s);
  let bin = "";
  for (const b of bytes) bin += String.fromCharCode(b);
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function toTrack(t: ScTrack): Track {
  return {
    id: t.id,
    providerId: "soundcloud",
    title: t.title,
    artist: t.artist,
    album: t.album,
    duration: t.duration,
    cover: t.cover ?? undefined,
  };
}

/** Поиск в каталоге SoundCloud */
export async function searchSoundCloud(query: string, limit = 30): Promise<Track[]> {
  const r = await invoke<ScTrack[]>("sc_search", { query, limit });
  return r.map(toTrack);
}

/**
 * SoundCloud: каталог и воспроизведение без подписки.
 * Звук приходит потоком HLS — его играет hls.js, а адреса сегментов
 * проходят через прокси stream:// (у CDN нет CORS-заголовков).
 * С подключённым аккаунтом доступны «Мне нравится» и плейлисты аккаунта.
 */
export class SoundCloudProvider implements MusicProvider {
  readonly id = "soundcloud";
  readonly name = "SoundCloud";
  readonly description = "Поиск по каталогу SoundCloud. Подписка не нужна.";

  /** Подключённый аккаунт */
  account = $state<ScAccount | null>(readJson<ScAccount | null>(K.account, null));
  /** id треков из «Мне нравится» */
  likes = $state<string[]>(readJson<string[]>(K.likes, []));
  /** Плейлисты аккаунта */
  accountPlaylists = $state<Playlist[]>(readJson<Playlist[]>(K.playlists, []));
  /** Когда последний раз забирали данные из аккаунта */
  syncedAt = $state<number>(readJson(K.syncedAt, 0));
  /** Идёт вход */
  busy = $state(false);
  /** Текст ошибки */
  error = $state<string>("");

  private playlists = new LocalPlaylists(this.id);
  private listening = false;

  isConnected() {
    return true;
  }

  /** Подключён ли аккаунт SoundCloud */
  hasAccount() {
    return !!this.account?.connected;
  }

  /** Читает аккаунт, подключённый ранее, и слушает события ядра */
  async load() {
    if (!this.listening) {
      this.listening = true;
      listen<ScAccount>("sc-account", (e) => {
        this.account = e.payload?.connected ? e.payload : null;
      }).catch(() => {});
      listen<string>("sc-login-error", (e) => {
        this.error = String(e.payload);
      }).catch(() => {});
    }
    try {
      const a = await invoke<ScAccount | null>("sc_account");
      this.account = a && a.connected ? a : null;
    } catch {
      this.account = null;
    }
  }

  /** Открывает окно входа и ждёт, пока пользователь войдёт */
  async connect(): Promise<void> {
    this.error = "";
    this.busy = true;
    try {
      await new Promise<void>((resolve, reject) => {
        let done = false;
        const finish = (fn: () => void) => {
          if (done) return;
          done = true;
          fn();
        };
        const off = listen<ScAccount>("sc-account", (e) => {
          if (e.payload?.connected) {
            this.account = e.payload;
            finish(resolve);
          }
        });
        const offErr = listen<string>("sc-login-error", (e) => {
          this.error = String(e.payload);
          finish(() => reject(new Error(this.error)));
        });
        off.then((un) => {
          offErr.then((un2) => {
            void invoke("sc_login").catch((err) => {
              un();
              un2();
              finish(() => reject(err));
            });
            // Окно могли закрыть, не войдя: ждать бессмысленно
            setTimeout(() => {
              un();
              un2();
              finish(() => reject(new Error("Время входа истекло")));
            }, 15 * 60 * 1000);
          });
        });
      });
    } catch (e) {
      this.error = String(e);
      this.account = null;
      throw e;
    } finally {
      this.busy = false;
    }
  }

  /** Отключает аккаунт */
  async disconnect(): Promise<void> {
    await invoke("sc_logout").catch(() => {});
    this.account = null;
    this.likes = [];
    this.accountPlaylists = [];
    writeJson(K.likes, []);
    writeJson(K.playlists, []);
  }

  /** id треков из «Мне нравится» */
  likedIds(): string[] {
    return this.likes;
  }

  /** Поставить или снять лайк; отправляется в аккаунт */
  async setLiked(track: Track, like: boolean) {
    await invoke("sc_like", { id: track.id, like });
    this.likes = like
      ? [track.id, ...this.likes.filter((x) => x !== track.id)]
      : this.likes.filter((x) => x !== track.id);
    writeJson(K.likes, this.likes);
  }

  async getLibrary(): Promise<Track[]> {
    return readJson<Track[]>(LIBRARY_KEY, []);
  }

  async refreshLibrary(): Promise<Track[]> {
    // Без аккаунта синхронизировать нечего: отдаём то, что уже нашли
    if (!this.hasAccount()) return this.getLibrary();

    const liked = await invoke<ScTrack[]>("sc_liked", { limit: 300 });
    const lists = await invoke<ScPlaylist[]>("sc_playlists");

    const byId = new Map<string, Track>();
    const add = (list: ScTrack[]) => {
      for (const t of list) {
        const track = toTrack(t);
        if (!byId.has(track.id)) byId.set(track.id, track);
      }
    };
    add(liked);

    const playlists: Playlist[] = [
      {
        id: LIKED_ID,
        providerId: this.id,
        name: "Мне нравится",
        trackIds: liked.map((t) => t.id),
        updatedAt: Date.now(),
      },
    ];
    for (const pl of lists) {
      playlists.push({
        id: pl.id,
        providerId: this.id,
        name: pl.title,
        trackIds: [],
        updatedAt: Date.now(),
      });
    }

    const tracks = [...byId.values()];
    writeJson(LIBRARY_KEY, tracks);
    writeJson(K.likes, liked.map((t) => t.id));
    writeJson(K.playlists, playlists);
    this.likes = liked.map((t) => t.id);
    this.accountPlaylists = playlists;
    this.syncedAt = Date.now();
    writeJson(K.syncedAt, this.syncedAt);
    return tracks;
  }

  /** Запоминаем найденные треки, чтобы они появились в библиотеке */
  async remember(tracks: Track[]) {
    const list = await this.getLibrary();
    const byId = new Map(list.map((t) => [t.id, t]));
    for (const t of tracks) byId.set(t.id, t);
    writeJson(LIBRARY_KEY, [...byId.values()].slice(-500));
  }

  async getStream(track: Track): Promise<StreamRef> {
    const r = await invoke<ScStream>("sc_resolve", { id: track.id });
    if (r.kind === "hls") {
      return { url: convertFileSrc(`h:${b64url(r.url)}`, "stream"), kind: "hls" };
    }
    return { url: convertFileSrc(`u:${r.url}`, "stream"), kind: "direct" };
  }

  async getCover(track: Track): Promise<string | null> {
    return track.cover ?? null;
  }

  async listPlaylists(): Promise<Playlist[]> {
    const local = (await this.playlists.list()).filter((p) => !this.accountPlaylists.some((a) => a.id === p.id));
    return [...this.accountPlaylists, ...local];
  }

  async createPlaylist(name: string): Promise<Playlist> {
    return this.playlists.create(name);
  }

  async renamePlaylist(id: string, name: string) {
    await this.playlists.rename(id, name);
  }

  async deletePlaylist(id: string) {
    await this.playlists.remove(id);
  }

  async setPlaylistTracks(id: string, trackIds: string[]) {
    await this.playlists.setTracks(id, trackIds);
  }
}
