import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { readJson, writeJson } from "../storage";
import type { Playlist, Track } from "../types";
import type { MusicProvider, StreamRef } from "./provider";
import { LocalPlaylists } from "./store";

export interface YtTrack {
  id: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
  cover: string | null;
  permalink: string;
}

/** Плейлист аккаунта YouTube Music */
export interface YtPlaylist {
  id: string;
  title: string;
  count: number;
}

/** Аккаунт YouTube Music */
export interface YtAccount {
  /** Подключён ли аккаунт */
  connected: boolean;
  /** Имя аккаунта: почта или имя */
  name: string;
  /** Аватар */
  avatar: string | null;
}

const K = {
  library: "ytmusic.library",
  likes: "ytmusic.likes",
  playlists: "ytmusic.accountPlaylists",
  syncedAt: "ytmusic.syncedAt",
};

/** Служебный id плейлиста «Мне нравится» аккаунта */
const LIKED_ID = "ytm-liked";

/** Экземпляр провайдера: его данные нужно чистить при выходе из аккаунта */
export const ytProviderRef: { current: YtMusicProvider | null } = { current: null };

function toTrack(t: YtTrack): Track {
  return {
    id: t.id,
    providerId: "ytmusic",
    title: t.title,
    artist: t.artist,
    album: t.album,
    duration: t.duration,
    cover: t.cover ?? undefined,
  };
}

/** Поиск по каталогу YouTube Music */
export async function searchYtMusic(query: string, limit = 25): Promise<Track[]> {
  const r = await invoke<YtTrack[]>("yt_search", { query, limit });
  return r.map(toTrack);
}

/** Треки публичного плейлиста по ссылке вида music.youtube.com/playlist?list=… */
export async function loadYtPlaylist(link: string): Promise<Track[]> {
  const id = link.match(/list=([\w-]+)/)?.[1] ?? link.trim();
  const r = await invoke<YtTrack[]>("yt_playlist", { listId: id });
  return r.map(toTrack);
}

/**
 * Аккаунт YouTube Music
 *
 * Вход открывается отдельным окном со страницей YouTube Music: пользователь
 * входит в Google, а приложение забирает cookie сессии. С ними запросы идут
 * от имени пользователя — и YouTube перестаёт требовать подтверждение
 * «я не робот», а в плеере появляется «Мне нравится» из аккаунта.
 */
export const ytAccount = $state({
  /** Подключённый аккаунт */
  account: null as YtAccount | null,
  /** Идёт вход */
  busy: false,
  /** Текст ошибки */
  error: "",
  /** Слушаем ли события аккаунта */
  listening: false,

  /** Читает аккаунт, подключённый ранее */
  async load() {
    // Сессия может восстановиться при запуске — слушаем событие ядра
    if (!this.listening) {
      this.listening = true;
      listen<YtAccount>("ytmusic-account", (e) => {
        this.account = e.payload?.connected ? e.payload : null;
      }).catch(() => {});
    }
    try {
      const a = await invoke<YtAccount | null>("ytmusic_account");
      this.account = a && a.connected ? a : null;
    } catch {
      this.account = null;
    }
  },

  /** Открывает окно входа и ждёт, пока пользователь войдёт */
  async connect(): Promise<void> {
    this.error = "";
    this.busy = true;
    try {
      await new Promise<void>((resolve, reject) => {
        let done = false;
        listen<YtAccount>("ytmusic-account", (e) => {
          done = true;
          this.account = e.payload?.connected ? e.payload : null;
          if (!this.account) reject(new Error("Вход не завершён: аккаунт не определён"));
          else resolve();
        }).then((unlisten) => {
          invoke("ytmusic_login").catch((err) => {
            unlisten();
            reject(err);
          });
          // Окно могли закрыть, не войдя: через 15 минут ждать бессмысленно
          setTimeout(() => {
            unlisten();
            if (!done) reject(new Error("Время входа истекло"));
          }, 15 * 60 * 1000);
        });
      });
    } catch (e) {
      this.error = String(e);
      this.account = null;
    } finally {
      this.busy = false;
    }
  },

  /** Отключает аккаунт */
  async disconnect(): Promise<void> {
    await invoke("ytmusic_logout").catch(() => {});
    this.account = null;
    ytProviderRef.current?.resetAccountData();
  },
});

/**
 * YouTube Music: поиск и воспроизведение без подписки.
 * Плейлисты хранятся локально, а публичный плейлист можно добавить по ссылке.
 * С подключённым аккаунтом доступны «Мне нравится» и плейлисты аккаунта.
 */
export class YtMusicProvider implements MusicProvider {
  readonly id = "ytmusic";
  readonly name = "YouTube Music";
  readonly description = "Поиск по каталогу YouTube Music. Подписка не нужна.";

  /** id треков из «Мне нравится», в порядке аккаунта */
  likes = $state<string[]>(readJson<string[]>(K.likes, []));
  /** Плейлисты аккаунта */
  accountPlaylists = $state<Playlist[]>(readJson<Playlist[]>(K.playlists, []));
  /** Когда последний раз забирали данные из аккаунта */
  syncedAt = $state<number>(readJson(K.syncedAt, 0));

  private playlists = new LocalPlaylists(this.id);

  /** Забыть данные аккаунта: пользователь вышел из аккаунта */
  resetAccountData() {
    this.likes = [];
    this.accountPlaylists = [];
    writeJson(K.library, []);
    writeJson(K.likes, []);
    writeJson(K.playlists, []);
    writeJson(K.syncedAt, 0);
    this.syncedAt = 0;
  }

  isConnected() {
    return true;
  }

  /** Подключён ли аккаунт YouTube Music */
  hasAccount() {
    return !!ytAccount.account;
  }

  /** id треков из «Мне нравится» */
  likedIds(): string[] {
    return this.likes;
  }

  /** Поставить или снять лайк; отправляется в аккаунт */
  async setLiked(track: Track, like: boolean) {
    await invoke("ytmusic_like", { videoId: track.id, like });
    this.likes = like
      ? [track.id, ...this.likes.filter((x) => x !== track.id)]
      : this.likes.filter((x) => x !== track.id);
    writeJson(K.likes, this.likes);
  }

  async getLibrary(): Promise<Track[]> {
    return readJson<Track[]>(K.library, []);
  }

  async refreshLibrary(): Promise<Track[]> {
    // Без аккаунта синхронизировать нечего: отдаём то, что уже нашли
    if (!this.hasAccount()) return this.getLibrary();

    const liked = await invoke<YtTrack[]>("ytmusic_liked", { limit: 200 });
    const lists = await invoke<YtPlaylist[]>("ytmusic_playlists");

    const byId = new Map<string, Track>();
    const add = (list: YtTrack[]) => {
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

    // Треки плейлистов аккаунта забираем по одному: они лежат под сессией
    for (const pl of lists.slice(0, 20)) {
      let ids: string[] = [];
      try {
        const tracks = await invoke<YtTrack[]>("yt_playlist", { listId: pl.id });
        add(tracks);
        ids = tracks.map((t) => t.id);
      } catch {
        // Плейлист без доступных треков не пропускаем: он остаётся в списке
      }
      playlists.push({
        id: pl.id,
        providerId: this.id,
        name: pl.title,
        trackIds: ids,
        updatedAt: Date.now(),
      });
    }

    const tracks = [...byId.values()];
    writeJson(K.library, tracks);
    writeJson(K.likes, liked.map((t) => t.id));
    writeJson(K.playlists, playlists);
    this.likes = liked.map((t) => t.id);
    this.accountPlaylists = playlists;
    this.syncedAt = Date.now();
    writeJson(K.syncedAt, this.syncedAt);
    return tracks;
  }

  async getStream(track: Track): Promise<StreamRef> {
    const r = await invoke<{ url: string; via: string }>("yt_resolve", { videoId: track.id });
    return { url: convertFileSrc(`u:${r.url}`, "stream"), kind: "direct" };
  }

  async getCover(track: Track): Promise<string | null> {
    return track.cover ?? null;
  }

  async listPlaylists(): Promise<Playlist[]> {
    // Плейлисты аккаунта и локальные лежат рядом, но не должны путаться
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
