export interface Track {
  /** Уникальный id внутри сервиса (для локальных файлов это путь) */
  id: string;
  /** Какой сервис отдаёт трек: "local", "spotify", ... */
  providerId: string;
  title: string;
  artist: string;
  album: string;
  /** Длительность в секундах (0, если неизвестна) */
  duration: number;
  /** Путь к файлу, только для локальных треков */
  path?: string;
  /** Адрес обложки, если сервис отдаёт её ссылкой */
  cover?: string;
  /** id исполнителя и альбома в сервисе (для карточки исполнителя и страницы альбома) */
  artistId?: string;
  albumId?: string;
  /** Ссылка на короткий отрывок (30 секунд) — так Spotify отдаёт музыку без подписки */
  preview?: string;
}

export interface Playlist {
  id: string;
  providerId: string;
  name: string;
  trackIds: string[];
  updatedAt: number;
}

export type RepeatMode = "off" | "all" | "one";

/** Снимок состояния плеера, который основное окно рассылает виджету */
export interface PlayerState {
  track: Track | null;
  cover: string | null;
  playing: boolean;
  position: number;
  duration: number;
  volume: number;
  muted: boolean;
  repeat: RepeatMode;
  shuffle: boolean;
  /** Трек в «Мне нравится» (только Яндекс Музыка) */
  liked: boolean;
  canLike: boolean;
  /** Трек играет из оффлайн-кэша */
  offline: boolean;
  /** Текущая строка текста песни (если есть синхронизированный текст) */
  lyric: string;
}

export type PlayerAction =
  | "play-pause"
  | "next"
  | "prev"
  | "toggle-repeat"
  | "toggle-shuffle"
  | "toggle-mute"
  | "toggle-like"
  | "volume-up"
  | "volume-down";

export type PlayerCommand =
  | { action: PlayerAction }
  | { action: "volume"; value: number }
  | { action: "seek"; value: number };

export type WidgetCorner =
  | "top-left"
  | "top-center"
  | "top-right"
  | "bottom-left"
  | "bottom-center"
  | "bottom-right"
  | "free";

export type WidgetStyle = "glass" | "solid" | "light" | "minimal" | "aurora";

/** Раскладка виджета: классическая полоса, обложка во всю карточку, капсула, вертикальная карточка */
export type WidgetLayout = "classic" | "cover" | "pill" | "vertical";

export interface WidgetSettings {
  /** Выключенный виджет не появляется сам */
  enabled: boolean;
  layout: WidgetLayout;
  corner: WidgetCorner;
  margin: number;
  width: number;
  height: number;
  style: WidgetStyle;
  opacity: number;
  radius: number;
  showCover: boolean;
  showVolume: boolean;
  /** Через сколько секунд скрывать виджет, 0 = не скрывать */
  autoHide: number;
  showOnTrackChange: boolean;
  showOnHotkey: boolean;
  /** Появление при наведении: выкл / на месте виджета / в углу экрана */
  hover: "off" | "spot" | "corner";
  hoverDelay: number;
  trayHover: boolean;
  trayClick: "main" | "widget";
  /** Закреплён: не прячется сам */
  pinned: boolean;
  /** Показывать текущую строку текста песни */
  showLyrics: boolean;
  /** Показывать виджет при наведении только когда что-то играет */
  hoverOnlyWhenPlaying: boolean;
  /** Не вылезать по наведению, пока открыто основное окно приложения */
  hideWhenAppOpen: boolean;
}

/** То, что основное окно отправляет виджету вместе с оформлением */
export interface WidgetAppearance {
  widget: WidgetSettings;
  accent: string;
  accent2: string;
  font: string;
  animations: boolean;
}

export type HotkeyAction = "toggle-widget" | PlayerAction;

export interface Settings {
  appearance: import("./theme").Appearance;
  ui: {
    /** Свёрнутые группы плейлистов в боковой панели */
    collapsed: Record<string, boolean>;
  };
  eq: import("./audio").EqSettings;
  playback: {
    /** Плавное затухание при паузе */
    smoothPause: boolean;
    /** Вспоминать очередь и место в треке после перезапуска */
    resume: boolean;
  };
  volume: number;
  widget: WidgetSettings;
  hotkeys: Record<HotkeyAction, string>;
  mediaKeys: boolean;
  /** Свой client_id для Spotify (пусто — использовать встроенный) */
  spotifyClientId: string;
  /** Папки с музыкой для локальной библиотеки */
  folders: string[];
  /** Сохранять любимые треки в оффлайн-кэш автоматически */
  cacheLikes: boolean;
  /** Ключ API для распознавания текста песни (OpenAI-совместимый) */
  speechApiKey: string;
  /** Адрес API для распознавания текста */
  speechBaseUrl: string;
  /** Язык распознавания (пусто — определять автоматически) */
  speechLanguage: string;
}
