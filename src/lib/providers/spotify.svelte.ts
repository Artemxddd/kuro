import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Playlist, Track } from "../types";
import type { MusicProvider, StreamRef } from "./provider";
import { readJson, removeKey, writeJson } from "../storage";
import { settings } from "../settings.svelte";

export interface SpotifyAccount {
  id: string;
  name: string;
  email: string;
  /** "premium" или "free" */
  product: string;
  image: string | null;
}

export interface SpTrack {
  id: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
  cover: string | null;
  preview: string | null;
  uri: string;
}

export interface SpPlaylist {
  id: string;
  name: string;
  owner: string;
  tracks: number;
  image: string | null;
}

interface SpToken {
  accessToken: string;
  refreshToken: string;
  expiresAt: number;
}

/** Диагностика входа: что именно мешает Spotify пустить вход */
export interface SpotifyDiag {
  /** Открывается ли страница входа */
  pageOk: boolean;
  /** Признаёт ли Spotify ключ приложения */
  clientIdOk: boolean;
  /** Задан ли свой ключ (не встроенный) */
  ownClientId: boolean;
  /** Блокирует ли Spotify этот адрес (VPN, дата-центр) */
  blocked: boolean;
  /** Что делать пользователю */
  advice: string;
}

const K = {
  token: "spotify.token",
  account: "spotify.account",
  library: "spotify.library",
  playlists: "spotify.playlists",
  liked: "spotify.liked",
};

function toTrack(t: SpTrack): Track {
  return {
    id: t.id,
    providerId: "spotify",
    title: t.title,
    artist: t.artist,
    album: t.album,
    duration: t.duration,
    cover: t.cover ?? undefined,
    preview: t.preview ?? undefined,
  };
}

/**
 * Spotify: вход по OAuth, «Моя музыка», плейлисты и поиск.
 *
 * Ограничение Spotify: официальный API не отдаёт адреса аудиопотоков.
 * Без подписки доступны 30-секундные отрывки — их и играет плеер.
 */
export class SpotifyProvider implements MusicProvider {
  readonly id = "spotify";
  readonly name = "Spotify";
  readonly description = "«Моя музыка» и плейлисты. Без подписки играют 30-секундные отрывки.";

  account = $state<SpotifyAccount | null>(readJson<SpotifyAccount | null>(K.account, null));
  busy = $state(false);
  error = $state<string | null>(null);
  syncedAt = $state(0);
  /** id сохранённых треков */
  liked = $state<string[]>(readJson<string[]>(K.liked, []));
  /** Ссылка для ручного входа, когда страница входа недоступна из этой сети */
  manualUrl = $state<string | null>(null);
  /** Адрес, на который браузер перенаправит после входа */
  manualRedirect = $state<string>("");

  private token: SpToken | null = readJson<SpToken | null>(K.token, null);
  private unlisten: (() => void) | null = null;

  isConnected() {
    return !!this.token && !!this.account;
  }

  /** Перечитывает сохранённый вход после смены профиля */
  applyScope() {
    this.token = readJson<SpToken | null>(K.token, null);
    this.account = readJson<SpotifyAccount | null>(K.account, null);
    this.liked = readJson<string[]>(K.liked, []);
  }

  /** Свой client_id из настроек — если он задан, вход идёт через него */
  async applyClientId() {
    const id = settings.spotifyClientId?.trim() ?? "";
    await invoke("spotify_set_client_id", { clientId: id }).catch(() => {});
  }

  /** Подписка на событие входа: ядро присылает токен после редиректа */
  watch() {
    if (this.unlisten) return;
    void listen<SpToken>("spotify-connected", async (e) => {
      this.token = e.payload;
      writeJson(K.token, e.payload);
      this.manualUrl = null;
      await this.loadAccount();
      await this.refreshLibrary();
    })
      .then((un) => (this.unlisten = un))
      .catch(() => {});
    // Spotify из некоторых стран не пускает на страницу входа
    void listen("spotify-login-blocked", () => {
      this.error =
        "Spotify не пускает на страницу входа из этой сети. Включи VPN или укажи прокси в «Настройках» → «Сеть», либо войди по ссылке вручную.";
      void this.startManualLogin();
    }).catch(() => {});
    // Ошибка обмена кода на токен
    void listen<string>("spotify-login-error", (e) => {
      const reason = e.payload || "вход не удался";
      this.error = `Вход не завершился: ${reason}. Если причина в ключе приложения или адресе перенаправления — пройди мастер в «Сервисах» → Spotify → «Настроить ключ».`;
    }).catch(() => {});
  }

  /** Готовит ссылку для ручного входа: страница входа открывается у пользователя */
  async startManualLogin() {
    try {
      const data = await invoke<{ url: string; redirect: string }>("spotify_manual_url");
      this.manualUrl = data.url;
      this.manualRedirect = data.redirect;
    } catch (e) {
      this.error = String(e);
    }
  }

  /** Завершает ручной вход: пользователь приносит адрес, куда его перенаправило */
  async finishManualLogin(redirectUrl: string) {
    this.busy = true;
    this.error = null;
    try {
      const token = await invoke<SpToken>("spotify_manual_finish", { redirectUrl });
      this.token = token;
      writeJson(K.token, token);
      this.manualUrl = null;
      await this.loadAccount();
      await this.refreshLibrary();
    } catch (e) {
      this.error = String(e);
    } finally {
      this.busy = false;
    }
  }

  /** Восстанавливает сохранённый вход при запуске приложения */
  async restore(): Promise<boolean> {
    if (!this.token) return false;
    try {
      await this.applyClientId();
      await invoke("spotify_set_token", { token: this.token });
      await this.loadAccount();
      return true;
    } catch (e) {
      this.error = String(e);
      return false;
    }
  }

  private async loadAccount() {
    try {
      const acc = await invoke<SpotifyAccount>("spotify_me");
      this.account = acc;
      writeJson(K.account, acc);
    } catch (e) {
      this.error = String(e);
    }
  }

  async connect(): Promise<void> {
    this.error = null;
    this.watch();
    await this.applyClientId();
    await invoke("spotify_login");
  }

  /**
   * Проверяет, что именно мешает входу: ключ приложения, страница входа
   * или блокировка адреса. Возвращает понятное объяснение, а не код 403.
   */
  async diagnose(): Promise<SpotifyDiag> {
    return await invoke<SpotifyDiag>("spotify_diagnose");
  }

  /** Вход во встроенном окне плеера — запасной способ */
  async connectInWindow(): Promise<void> {
    this.error = null;
    this.watch();
    await this.applyClientId();
    await invoke("spotify_login_window");
  }

  async disconnect() {
    await invoke("spotify_logout");
    this.token = null;
    this.account = null;
    this.liked = [];
    removeKey(K.token);
    removeKey(K.account);
  }

  async getLibrary(): Promise<Track[]> {
    return readJson<Track[]>(K.library, []);
  }

  async refreshLibrary(): Promise<Track[]> {
    this.busy = true;
    this.error = null;
    try {
      const [saved, lists] = await Promise.all([
        invoke<SpTrack[]>("spotify_library"),
        invoke<SpPlaylist[]>("spotify_playlists"),
      ]);
      const tracks = saved.map(toTrack);
      writeJson(K.library, tracks);

      const playlists: Playlist[] = [];
      for (const pl of lists) {
        let ids: string[] = [];
        try {
          const items = await invoke<SpTrack[]>("spotify_playlist_tracks", { id: pl.id });
          ids = items.map((t) => t.id);
          for (const t of items) {
            if (!tracks.some((x) => x.id === t.id)) tracks.push(toTrack(t));
          }
        } catch {
          /* треки плейлиста могли не загрузиться — показываем пустым */
        }
        playlists.push({
          id: pl.id,
          providerId: this.id,
          name: pl.name,
          trackIds: ids,
          updatedAt: Date.now(),
        });
      }
      writeJson(K.playlists, playlists);
      writeJson(K.library, tracks);
      this.syncedAt = Date.now();
      return tracks;
    } catch (e) {
      this.error = String(e);
      throw e;
    } finally {
      this.busy = false;
    }
  }

  /** Отрывок трека: играет то, что Spotify разрешил отдать */
  async getStream(track: Track): Promise<StreamRef> {
    let preview = track.preview;
    if (!preview) {
      preview = await invoke<string>("spotify_preview", { id: track.id });
    }
    if (!preview) throw new Error("У трека нет доступного отрывка");
    return { url: convertFileSrc(`u:${preview}`, "stream"), kind: "direct" };
  }

  async getCover(track: Track): Promise<string | null> {
    return track.cover ?? null;
  }

  async listPlaylists(): Promise<Playlist[]> {
    return readJson<Playlist[]>(K.playlists, []);
  }

  async createPlaylist(name: string): Promise<Playlist> {
    const created = await invoke<SpPlaylist>("spotify_create_playlist", { name });
    const pl: Playlist = {
      id: created.id,
      providerId: this.id,
      name: created.name,
      trackIds: [],
      updatedAt: Date.now(),
    };
    const list = await this.listPlaylists();
    writeJson(K.playlists, [...list, pl]);
    return pl;
  }

  async renamePlaylist(id: string, name: string) {
    await invoke("spotify_rename_playlist", { id, name });
    writeJson(K.playlists, (await this.listPlaylists()).map((p) => (p.id === id ? { ...p, name, updatedAt: Date.now() } : p)));
  }

  async deletePlaylist(id: string) {
    await invoke("spotify_delete_playlist", { id });
    writeJson(K.playlists, (await this.listPlaylists()).filter((p) => p.id !== id));
  }

  async setPlaylistTracks(id: string, trackIds: string[]) {
    const current = (await this.listPlaylists()).find((p) => p.id === id);
    const before = current?.trackIds ?? [];
    const added = trackIds.filter((t) => !before.includes(t));
    const removed = before.filter((t) => !trackIds.includes(t));
    if (added.length) await invoke("spotify_add_to_playlist", { id, trackIds: added });
    if (removed.length) await invoke("spotify_remove_from_playlist", { id, trackIds: removed });
    writeJson(
      K.playlists,
      (await this.listPlaylists()).map((p) => (p.id === id ? { ...p, trackIds, updatedAt: Date.now() } : p)),
    );
  }

  /** Добавить или убрать трек из «Моя музыки» */
  async setLiked(track: Track, like: boolean) {
    await invoke("spotify_like", { id: track.id, like });
    this.liked = like
      ? [track.id, ...this.liked.filter((x) => x !== track.id)]
      : this.liked.filter((x) => x !== track.id);
    writeJson(K.liked, this.liked);
  }
}

/** Поиск по каталогу Spotify */
export async function searchSpotify(query: string): Promise<Track[]> {
  const r = await invoke<SpTrack[]>("spotify_search", { query });
  return r.map(toTrack);
}

/**
 * Похожие исполнители по имени
 *
 * Spotify сам знает, кто на кого похож: подбор по его подсказкам
 * находит то, что обычный поиск не показывает.
 */
export async function similarSpotifyArtists(query: string, limit = 10): Promise<string[]> {
  const r = await invoke<string[]>("spotify_similar", { query, limit });
  return r ?? [];
}

/**
 * Рекомендации Spotify: треки по исполнителям и жанрам
 *
 * Это самый точный источник находок — сервис строит их по всему,
 * что знает о слушателе.
 */
export async function recommendSpotify(artists: string[], genres: string[], limit = 30): Promise<Track[]> {
  const r = await invoke<SpTrack[]>("spotify_recommend", { artists, genres, limit });
  return r.map(toTrack);
}
