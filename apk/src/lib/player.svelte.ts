/**
 * Плеер мобильной версии.
 *
 * Звук идёт через тот же протокол stream://, что и на компьютере: ядро отдаёт
 * поток с поддержкой Range и заголовками CORS, поэтому одинаково играют
 * локальные файлы, потоки Яндекса, YouTube Music и HLS-потоки SoundCloud.
 */
import { convertFileSrc } from "@tauri-apps/api/core";
import { scResolve, spotifyPreview, ytResolve, yandexStreamUrl } from "./api";
import type { Track } from "./types";

/** Кодирование адреса для прокси stream:// (совпадает с base64url без padding в Rust) */
function b64url(s: string): string {
  const bytes = new TextEncoder().encode(s);
  let bin = "";
  for (const b of bytes) bin += String.fromCharCode(b);
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export const player = $state({
  /** Что сейчас играет */
  current: null as Track | null,
  /** Очередь целиком */
  queue: [] as Track[],
  /** Номер текущего трека в очереди */
  index: -1,
  playing: false,
  position: 0,
  duration: 0,
  volume: 0.9,
  muted: false,
  loading: false,
  error: "",
  /** Повтор одного трека */
  repeat: false,
  // Управление лежит прямо на объекте: в компонентах пишется player.toggle()
  playNow,
  playTrack,
  toggle,
  next,
  prev,
  seek,
  setVolume,
  toggleMute,
  toggleRepeat,
  upcoming,
});

const el = new Audio();
el.preload = "auto";
el.volume = player.volume;
let hls: { destroy: () => void } | null = null;

el.addEventListener("timeupdate", () => {
  player.position = el.currentTime;
});
el.addEventListener("durationchange", () => {
  if (Number.isFinite(el.duration) && el.duration > 0) player.duration = el.duration;
});
el.addEventListener("ended", () => {
  if (player.repeat) {
    el.currentTime = 0;
    void el.play();
    return;
  }
  next();
});
el.addEventListener("play", () => (player.playing = true));
el.addEventListener("pause", () => (player.playing = false));
el.addEventListener("error", () => {
  if (!el.src) return;
  player.error = "Не удалось начать воспроизведение";
  player.playing = false;
});

/** Где взять звук трека */
async function resolveUrl(track: Track): Promise<{ url: string; kind: "direct" | "hls" }> {
  if (track.providerId === "yandex") {
    const url = await yandexStreamUrl(track.id);
    return { url: convertFileSrc(`u:${url}`, "stream"), kind: "direct" };
  }
  if (track.providerId === "soundcloud") {
    const r = await scResolve(track.id);
    if (r.kind === "hls") return { url: convertFileSrc(`h:${b64url(r.url)}`, "stream"), kind: "hls" };
    return { url: convertFileSrc(`u:${r.url}`, "stream"), kind: "direct" };
  }
  if (track.providerId === "ytmusic") {
    const r = await ytResolve(track.id);
    return { url: convertFileSrc(`u:${r.url}`, "stream"), kind: "direct" };
  }
  const preview = track.preview ?? (await spotifyPreview(track.id));
  if (!preview) throw new Error("У трека нет доступного отрывка");
  return { url: convertFileSrc(`u:${preview}`, "stream"), kind: "direct" };
}

async function load(track: Track) {
  player.loading = true;
  player.error = "";
  try {
    const { url, kind } = await resolveUrl(track);
    if (hls) {
      hls.destroy();
      hls = null;
    }
    if (kind === "hls") {
      const mod = await import("hls.js");
      const Hls = mod.default;
      if (Hls.isSupported()) {
        const instance = new Hls({ lowLatencyMode: false });
        hls = instance;
        instance.loadSource(url);
        instance.attachMedia(el);
        instance.on(Hls.Events.MANIFEST_PARSED, () => void el.play().catch(() => {}));
        instance.on(Hls.Events.ERROR, (_e: unknown, data: { fatal?: boolean }) => {
          if (data?.fatal) player.error = "Поток SoundCloud недоступен";
        });
      } else {
        // Некоторые телефоны умеют играть HLS сами
        el.src = url;
        void el.play().catch(() => {});
      }
    } else {
      el.src = url;
      void el.play().catch(() => {});
    }
    player.current = track;
    player.duration = track.duration || 0;
    player.position = 0;
  } catch (e) {
    player.error = e instanceof Error ? e.message : String(e);
    player.playing = false;
  } finally {
    player.loading = false;
  }
}

/** Ставит трек и его список в очередь и начинает играть */
export function playNow(track: Track, list: Track[] = player.queue) {
  const queue = list.length ? list : [track];
  const index = Math.max(
    0,
    queue.findIndex((t) => t.id === track.id && t.providerId === track.providerId),
  );
  player.queue = queue;
  player.index = index;
  void load(track);
}

/** Добавить трек в очередь и переключиться на него */
export function playTrack(track: Track, list: Track[] = []) {
  playNow(track, list.length ? list : [...player.queue, track]);
}

export function toggle() {
  if (!player.current) return;
  if (el.paused) void el.play().catch(() => {});
  else el.pause();
}

export function next() {
  if (!player.queue.length) return;
  const i = (player.index + 1) % player.queue.length;
  player.index = i;
  void load(player.queue[i]);
}

export function prev() {
  if (!player.queue.length) return;
  // Если трек только что начался — возвращаемся на предыдущий
  if (el.currentTime > 3) {
    el.currentTime = 0;
    return;
  }
  const i = (player.index - 1 + player.queue.length) % player.queue.length;
  player.index = i;
  void load(player.queue[i]);
}

export function seek(t: number) {
  el.currentTime = Math.max(0, t);
  player.position = el.currentTime;
}

export function setVolume(v: number) {
  player.volume = Math.min(1, Math.max(0, v));
  el.volume = player.volume;
  el.muted = player.muted;
}

export function toggleMute() {
  player.muted = !player.muted;
  el.muted = player.muted;
}

export function toggleRepeat() {
  player.repeat = !player.repeat;
}

/** Треки после текущего — для списка очереди */
export function upcoming(): Track[] {
  return player.queue.slice(player.index + 1);
}
