/** Время в минутах:секунды */
export function fmtTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "0:00";
  const m = Math.floor(seconds / 60);
  const s = Math.floor(seconds % 60);
  return `${m}:${s.toString().padStart(2, "0")}`;
}

/** Название исполнителя: у Яндекса иногда приходит списком */
export function artistName(artist: string): string {
  return artist.split(",")[0].trim();
}

/** Значок источника */
export const SOURCE_NAMES: Record<string, string> = {
  yandex: "Яндекс",
  soundcloud: "SoundCloud",
  ytmusic: "YouTube Music",
  spotify: "Spotify",
};
