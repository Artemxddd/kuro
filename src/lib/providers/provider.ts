import type { Playlist, Track } from "../types";

/**
 * Что и как играть.
 *
 * kind "direct" — обычный файл или ссылка, её можно отдать элементу <audio>.
 * kind "hls"    — поток с манифестом (.m3u8): его играет hls.js через MediaSource,
 *                 поэтому адрес сначала прогоняется через прокси stream:// с CORS.
 */
export interface StreamRef {
  url: string;
  kind: "direct" | "hls";
}

/**
 * Адаптер музыкального сервиса.
 *
 * Чтобы подключить новый сервис (Spotify, YouTube Music, SoundCloud…),
 * создай файл рядом, реализуй этот интерфейс и добавь его в registry.ts.
 * Остальная часть приложения работает только через эти методы,
 * поэтому плееру и интерфейсу всё равно, откуда пришла музыка.
 */
export interface MusicProvider {
  readonly id: string;
  readonly name: string;
  readonly description: string;

  /** Подключён ли сервис (для локальных файлов всегда true) */
  isConnected(): boolean;
  connect?(): Promise<void>;
  disconnect?(): Promise<void>;

  /** Треки из библиотеки пользователя ("Моя музыка", "Любимые" и т.п.) */
  getLibrary(): Promise<Track[]>;
  /** Перечитать библиотеку из источника */
  refreshLibrary(): Promise<Track[]>;

  /** Адрес, который можно отдать <audio> для воспроизведения */
  getStream(track: Track): Promise<StreamRef>;
  getCover?(track: Track): Promise<string | null>;

  /**
   * Плейлисты. У сервиса с API они создаются и меняются прямо в аккаунте,
   * поэтому сразу видны в официальном приложении сервиса.
   */
  listPlaylists(): Promise<Playlist[]>;
  createPlaylist(name: string): Promise<Playlist>;
  renamePlaylist(id: string, name: string): Promise<void>;
  deletePlaylist(id: string): Promise<void>;
  setPlaylistTracks(id: string, trackIds: string[]): Promise<void>;
}
