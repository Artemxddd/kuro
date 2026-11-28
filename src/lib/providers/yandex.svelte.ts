import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { readJson, removeKey, storeKey, writeJson } from "../storage";
import { listen } from "@tauri-apps/api/event";
import type { Playlist, Track } from "../types";
import type { MusicProvider, StreamRef } from "./provider";

export interface YTrack {
  id: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
  cover: string | null;
  artistId?: string | null;
  albumId?: string | null;
}

interface YPlaylist {
  kind: number;
  title: string;
  revision: number;
  tracks: YTrack[];
}

interface Account {
  uid: number;
  login: string;
  name: string;
  hasPlus: boolean;
}

const K = {
  token: "yandex.token",
  account: "yandex.account",
  library: "yandex.library",
  likes: "yandex.likes",
  playlists: "yandex.playlists",
  syncedAt: "yandex.syncedAt",
};

function read<T>(key: string, fallback: T): T {
  return readJson<T>(key, fallback);
}

function write(key: string, value: unknown) {
  writeJson(key, value);
}

/**
 * Яндекс Музыка: «Мне нравится» и плейлисты аккаунта.
 * Изменения плейлистов сразу отправляются в Яндекс, поэтому видны в официальном приложении.
 */
export class YandexProvider implements MusicProvider {
  readonly id = "yandex";
  readonly name = "Яндекс Музыка";
  readonly description = "«Мне нравится» и плейлисты аккаунта. Для полных треков нужна подписка Плюс.";

  account = $state<Account | null>(read<Account | null>(K.account, null));
  ready = $state(false);
  busy = $state(false);
  error = $state<string | null>(null);
  syncedAt = $state<number>(read(K.syncedAt, 0));
  /** id треков из «Мне нравится», в порядке Яндекса */
  likes = $state<string[]>(read<string[]>(K.likes, []));

  private token: string | null = localStorage.getItem(storeKey(K.token));

  isConnected() {
    return !!this.token && !!this.account;
  }

  /** Перечитывает сохранённый вход */
  applyScope() {
    this.token = localStorage.getItem(storeKey(K.token));
    this.account = read<Account | null>(K.account, null);
    this.likes = read<string[]>(K.likes, []);
    this.syncedAt = read(K.syncedAt, 0);
    this.ready = false;
    if (!this.token) {
      void invoke("yandex_logout").catch(() => {});
      this.account = null;
    }
  }

  /** При запуске передаёт сохранённый токен в ядро. Возвращает false, если токен больше не действует. */
  async restore(): Promise<boolean> {
    if (!this.token) return false;
    try {
      this.account = await invoke<Account>("yandex_set_token", { token: this.token });
      write(K.account, this.account);
      this.ready = true;
      return true;
    } catch (e) {
      this.error = String(e);
      // Сеть недоступна: оставляем кэш, но ничего не меняем в аккаунте
      return false;
    }
  }

  /** Вход через окно Яндекса */
  async connect(): Promise<void> {
    this.error = null;
    const token = await new Promise<string>((resolve, reject) => {
      let done = false;
      listen<string>("yandex-token", (e) => {
        done = true;
        resolve(e.payload);
      }).then((unlisten) => {
        invoke("yandex_login").catch((err) => {
          unlisten();
          reject(err);
        });
        // Если окно закрыли, не дожидаясь входа, промис просто не завершится; сбрасываем через 10 минут
        setTimeout(() => {
          unlisten();
          if (!done) reject(new Error("Время входа истекло"));
        }, 10 * 60 * 1000);
      });
    });
    await this.useToken(token);
  }

  /** Подключение по готовому токену (запасной способ) */
  async useToken(token: string) {
    this.busy = true;
    this.error = null;
    try {
      const acc = await invoke<Account>("yandex_set_token", { token });
      this.token = token.trim();
      localStorage.setItem(storeKey(K.token), this.token);
      this.account = acc;
      write(K.account, acc);
      this.ready = true;
    } catch (e) {
      this.error = String(e);
      throw e;
    } finally {
      this.busy = false;
    }
  }

  async disconnect() {
    await invoke("yandex_logout");
    this.token = null;
    this.account = null;
    this.ready = false;
    this.likes = [];
    Object.values(K).forEach((k) => removeKey(k));
  }

  toTrack(t: YTrack): Track {
    return {
      id: t.id,
      providerId: this.id,
      title: t.title,
      artist: t.artist,
      album: t.album,
      duration: t.duration,
      cover: t.cover ?? undefined,
      artistId: t.artistId ?? undefined,
      albumId: t.albumId ?? undefined,
    };
  }

  async getLibrary(): Promise<Track[]> {
    return read<Track[]>(K.library, []);
  }

  /** id треков из «Мне нравится», в порядке Яндекса */
  likedIds(): string[] {
    return this.likes;
  }

  /** Поставить или снять лайк; сразу отправляется в Яндекс */
  async setLiked(track: Track, like: boolean) {
    await invoke("yandex_like", { id: track.id, like });
    this.likes = like ? [track.id, ...this.likes.filter((x) => x !== track.id)] : this.likes.filter((x) => x !== track.id);
    write(K.likes, this.likes);
    if (like) {
      const lib = await this.getLibrary();
      if (!lib.some((t) => t.id === track.id)) write(K.library, [...lib, track]);
    }
  }

  async refreshLibrary(): Promise<Track[]> {
    if (!this.ready && !(await this.restore())) return this.getLibrary();
    this.busy = true;
    this.error = null;
    try {
      const [liked, lists] = await Promise.all([
        invoke<YTrack[]>("yandex_liked_tracks"),
        invoke<YPlaylist[]>("yandex_playlists"),
      ]);
      const byId = new Map<string, Track>();
      for (const t of liked) byId.set(t.id, this.toTrack(t));
      for (const pl of lists) for (const t of pl.tracks) if (!byId.has(t.id)) byId.set(t.id, this.toTrack(t));

      const tracks = [...byId.values()];
      const playlists: Playlist[] = lists.map((pl) => ({
        id: String(pl.kind),
        providerId: this.id,
        name: pl.title,
        trackIds: pl.tracks.map((t) => t.id),
        updatedAt: Date.now(),
      }));
      write(K.library, tracks);
      this.likes = liked.map((t) => t.id);
      write(K.likes, this.likes);
      write(K.playlists, playlists);
      this.syncedAt = Date.now();
      write(K.syncedAt, this.syncedAt);
      return tracks;
    } catch (e) {
      this.error = String(e);
      throw e;
    } finally {
      this.busy = false;
    }
  }

  async getStream(track: Track): Promise<StreamRef> {
    const url = await invoke<string>("yandex_stream_url", { id: track.id });
    // Через ядро: иначе эквалайзер не может обрабатывать звук с серверов Яндекса
    return { url: convertFileSrc(`u:${url}`, "stream"), kind: "direct" };
  }

  async getCover(track: Track): Promise<string | null> {
    return track.cover ?? null;
  }

  async listPlaylists(): Promise<Playlist[]> {
    return read<Playlist[]>(K.playlists, []);
  }

  private async updateCache(fn: (list: Playlist[]) => Playlist[]) {
    write(K.playlists, fn(await this.listPlaylists()));
  }

  async createPlaylist(name: string): Promise<Playlist> {
    const pl = await invoke<YPlaylist>("yandex_create_playlist", { title: name });
    const created: Playlist = { id: String(pl.kind), providerId: this.id, name: pl.title, trackIds: [], updatedAt: Date.now() };
    await this.updateCache((l) => [...l, created]);
    return created;
  }

  async renamePlaylist(id: string, name: string) {
    await invoke("yandex_rename_playlist", { kind: Number(id), title: name });
    await this.updateCache((l) => l.map((p) => (p.id === id ? { ...p, name, updatedAt: Date.now() } : p)));
  }

  async deletePlaylist(id: string) {
    await invoke("yandex_delete_playlist", { kind: Number(id) });
    await this.updateCache((l) => l.filter((p) => p.id !== id));
  }

  async setPlaylistTracks(id: string, trackIds: string[]) {
    await invoke("yandex_set_playlist_tracks", { kind: Number(id), trackIds });
    await this.updateCache((l) => l.map((p) => (p.id === id ? { ...p, trackIds, updatedAt: Date.now() } : p)));
  }
}
