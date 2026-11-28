/** Трек в общем виде — тот же, что и в версии для компьютера */
export interface Track {
  id: string;
  providerId: string;
  title: string;
  artist: string;
  album: string;
  /** Длительность в секундах */
  duration: number;
  cover?: string;
  path?: string;
  artistId?: string;
  albumId?: string;
  preview?: string;
}

export interface Playlist {
  id: string;
  providerId: string;
  name: string;
  trackIds: string[];
  updatedAt: number;
  /** Обложка плейлиста, если сервис её отдаёт */
  cover?: string;
  /** Треки плейлиста — есть у тех сервисов, которые отдают их сразу */
  tracks?: Track[];
}

/** Строка текста песни с меткой времени (из разбора LRC) */
export interface LyricsLine {
  t: number;
  text: string;
  /** Слова с временем — если в LRC есть метки слов */
  words?: { text: string; t: number }[];
}

/** Текст песни от ядра */
export interface Lyrics {
  /** LRC с метками времени: «[01:23.45] строка» */
  synced?: string | null;
  /** Обычный текст без времени */
  plain?: string | null;
  /** Откуда взят текст — для подписи в интерфейсе */
  source?: string;
  /** Какие источники уже проверили */
  tried?: string[];
}
