/**
 * Обращения к ядру плеера.
 *
 * Ядро у мобильной версии то же, что и у версии для компьютера: те же команды
 * и тот же формат ответа. Здесь только тонкая обёртка и приведение треков
 * к общему виду.
 */
import { invoke } from "@tauri-apps/api/core";
import type { Lyrics, Playlist, Track } from "./types";

// ---------- Форматы ядра ----------

interface ScTrack {
  id: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
  cover?: string | null;
  permalink: string;
  playable: boolean;
}

interface ScPlaylist {
  id: string;
  title: string;
  count: number;
  cover?: string | null;
}

interface YtTrack {
  id: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
  cover?: string | null;
  permalink: string;
}

interface YtPlaylist {
  id: string;
  title: string;
  count?: number;
}

interface YTrack {
  id: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
  cover?: string | null;
  artistId?: string | null;
  albumId?: string | null;
}

interface YPlaylist {
  kind: number;
  title: string;
  revision: number;
  /** Яндекс сразу отдаёт треки плейлиста */
  tracks?: YTrack[];
}

interface SpTrack {
  id: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
  cover?: string | null;
  preview?: string | null;
  uri: string;
}

interface SpPlaylist {
  id: string;
  name: string;
  owner: string;
  tracks: number;
  image?: string | null;
}

interface ScAccount {
  connected: boolean;
  id?: string;
  username?: string;
  permalink?: string;
  avatar?: string | null;
}

interface YAccount {
  uid: number;
  login: string;
  name: string;
  hasPlus: boolean;
}

interface AppInfo {
  name: string;
  version: string;
  tagline: string;
}

// ---------- Приведение к общему виду ----------

export function fromSc(t: ScTrack): Track {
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

export function fromYt(t: YtTrack): Track {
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

export function fromY(t: YTrack): Track {
  return {
    id: t.id,
    providerId: "yandex",
    title: t.title,
    artist: t.artist,
    album: t.album,
    duration: t.duration,
    cover: t.cover ?? undefined,
    artistId: t.artistId ?? undefined,
    albumId: t.albumId ?? undefined,
  };
}

export function fromSp(t: SpTrack): Track {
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

// ---------- Поиск ----------

/** SoundCloud: каталог и воспроизведение без подписки */
export async function searchSoundCloud(query: string, limit = 25): Promise<Track[]> {
  const r = await invoke<ScTrack[]>("sc_search", { query, limit });
  return r.map(fromSc);
}

/** YouTube Music: полные треки без подписки */
export async function searchYtMusic(query: string, limit = 25): Promise<Track[]> {
  const r = await invoke<YtTrack[]>("yt_search", { query, limit });
  return r.map(fromYt);
}

/** Spotify: только 30-секундные отрывки без подписки */
export async function searchSpotify(query: string): Promise<Track[]> {
  const r = await invoke<SpTrack[]>("spotify_search", { query });
  return r.map(fromSp);
}

/** Яндекс: поиск по каталогу (нужен вход) */
export async function searchYandex(queries: string[]): Promise<Track[]> {
  const r = await invoke<{ query: string; tracks: YTrack[] }[]>("yandex_search_many", { queries });
  return r.flatMap((x) => x.tracks.map(fromY));
}

// ---------- Аккаунты ----------

export const scAccount = () => invoke<ScAccount | null>("sc_account");
export const scLiked = (limit = 200) => invoke<ScTrack[]>("sc_liked", { limit });
export const scPlaylists = () => invoke<ScPlaylist[]>("sc_playlists");
/** Вход по коду из адреса страницы. Ядро возвращает профиль аккаунта. */
export const scUseCode = (code: string) => invoke<ScAccount>("sc_use_code", { code });
export const scPlaylistTracks = (id: string) => invoke<ScTrack[]>("sc_playlist_tracks", { id });
export const scLogout = () => invoke<void>("sc_logout");
/** Ссылка для входа: на телефоне её открывают в системном браузере */
export const scLoginUrl = () => invoke<string>("sc_login_url");

export const ytAccount = () => invoke<{ connected: boolean; name?: string } | null>("ytmusic_account");
export const ytLiked = (limit = 200) => invoke<YtTrack[]>("ytmusic_liked", { limit });
export const ytPlaylists = () => invoke<YtPlaylist[]>("ytmusic_playlists");
export const ytPlaylist = (id: string) => invoke<YtTrack[]>("yt_playlist", { listId: id });
export const ytmusicLogout = () => invoke<void>("ytmusic_logout");
/** Вход по cookie из браузера: «SID=…; SSID=…; SAPISID=…» */
export const ytmusicSetCookies = (cookies: string) =>
  invoke<{ connected: boolean; name?: string }>("ytmusic_set_cookies", { cookies });

export const yandexSetToken = (token: string) => invoke<YAccount>("yandex_set_token", { token });
export const yandexLiked = () => invoke<YTrack[]>("yandex_liked_tracks");
export const yandexPlaylists = () => invoke<YPlaylist[]>("yandex_playlists");
export const yandexLogout = () => invoke<void>("yandex_logout");

export const spotifyMe = () => invoke<{ id: string; name: string; product: string } | null>("spotify_me");
export const spotifyLibrary = () => invoke<SpTrack[]>("spotify_library");
export const spotifyPlaylists = () => invoke<SpPlaylist[]>("spotify_playlists");
export const spotifyPlaylistTracks = (id: string) => invoke<SpTrack[]>("spotify_playlist_tracks", { id });
export const spotifyLogout = () => invoke<void>("spotify_logout");
/** Ручной вход: адрес страницы входа и адрес, на который браузер вернёт код */
export const spotifyManualUrl = () => invoke<{ url: string; redirect: string }>("spotify_manual_url");
/** Завершение ручного входа: пользователь приносит адрес с кодом */
export const spotifyManualFinish = (redirectUrl: string) =>
  invoke<{ accessToken: string; refreshToken: string; expiresAt: number }>("spotify_manual_finish", {
    redirectUrl,
  });
/** Возврат сохранённого токена после перезапуска приложения */
export const spotifySetToken = (token: {
  accessToken: string;
  refreshToken: string;
  expiresAt: number;
}) => invoke<void>("spotify_set_token", { token });

export const appInfo = () => invoke<AppInfo>("app_info");

// ---------- Воспроизведение ----------

/** Ссылка на поток трека Яндекса (временная, берётся перед каждым воспроизведением) */
export const yandexStreamUrl = (id: string) => invoke<string>("yandex_stream_url", { id });

/** Что и как играть у SoundCloud: поток HLS или обычный файл */
export const scResolve = (id: string) => invoke<{ kind: string; url: string }>("sc_resolve", { id });

/** Готовая ссылка YouTube Music */
export const ytResolve = (videoId: string) => invoke<{ url: string; via: string }>("yt_resolve", { videoId });

/** Отрывок Spotify (30 секунд) */
export const spotifyPreview = (id: string) => invoke<string>("spotify_preview", { id });

// ---------- Текст песни ----------

/**
 * Текст песни. Ядро ищет его по цепочке источников и отдаёт LRC с метками
 * времени (synced) либо обычный текст (plain).
 */
export const getLyrics = (query: {
  providerId: string;
  id: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
  path?: string;
  source?: string;
}) => invoke<Lyrics | null>("get_lyrics", { query });

// ---------- Общее ----------

/** Открыть ссылку в системном браузере (вход в сервис) */
export const openUrl = (url: string) => invoke<void>("open_url", { url });

/** Адрес страницы входа Яндекса: после входа браузер покажет адрес с токеном */
export const YANDEX_AUTH_URL =
  "https://oauth.yandex.ru/authorize?response_type=token&client_id=23cabbbdc6cd418abb4b39c32c41195d";

/** Плейлисты в общем виде */
export function playlistFromSc(p: ScPlaylist): Playlist {
  return { id: p.id, providerId: "soundcloud", name: p.title, trackIds: [], updatedAt: Date.now() };
}

export function playlistFromYt(p: YtPlaylist): Playlist {
  return { id: p.id, providerId: "ytmusic", name: p.title, trackIds: [], updatedAt: Date.now() };
}

export function playlistFromY(p: YPlaylist): Playlist {
  return { id: String(p.kind), providerId: "yandex", name: p.title, trackIds: [], updatedAt: Date.now() };
}

export function playlistFromSp(p: SpPlaylist): Playlist {
  return { id: p.id, providerId: "spotify", name: p.name, trackIds: [], updatedAt: Date.now() };
}
