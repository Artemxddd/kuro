/**
 * Состояние мобильного приложения: сервисы, любимые треки, плейлисты,
 * поиск и подборка «Мой эфир».
 */
import {
  fromSc,
  fromSp,
  fromYt,
  fromY,
  scAccount,
  scLiked,
  scPlaylists,
  searchSoundCloud,
  searchSpotify,
  searchYtMusic,
  searchYandex,
  spotifyLibrary,
  spotifyMe,
  spotifyPlaylists,
  ytAccount,
  ytLiked,
  ytPlaylists,
  yandexLiked,
  yandexPlaylists,
} from "./api";
import type { Playlist, Track } from "./types";

export type Tab = "home" | "search" | "playlists" | "services";

export interface ServiceState {
  connected: boolean;
  name: string;
  /** У Яндекса — есть ли подписка Плюс */
  plus?: boolean;
}

export const store = $state({
  tab: "home" as Tab,
  version: "",
  sc: { connected: false, name: "" } as ServiceState,
  yt: { connected: false, name: "" } as ServiceState,
  yandex: { connected: false, name: "", plus: false } as ServiceState,
  spotify: { connected: false, name: "" } as ServiceState,
  /** Любимые треки из всех сервисов */
  liked: [] as Track[],
  /** Плейлисты из всех сервисов */
  playlists: [] as Playlist[],
  /** Подборка «Мой эфир» */
  mix: [] as Track[],
  mixState: "idle" as "idle" | "loading" | "ready" | "error",
  mixError: "",
  /** Поиск */
  query: "",
  searching: false,
  results: [] as { name: string; id: string; tracks: Track[] }[],
  searchError: "",
  /** Прочее */
  busy: false,
  message: "",
});

/** Какие сервисы подключены */
export function anyConnected(): boolean {
  return store.sc.connected || store.yt.connected || store.yandex.connected || store.spotify.connected;
}

/** Читает состояние аккаунтов во всех сервисах */
export async function loadServices() {
  // Токен Spotify хранится в телефоне: после перезапуска возвращаем его в ядро
  const sp = localStorage.getItem("kuro.spotify.token");
  if (sp) {
    try {
      const { spotifySetToken } = await import("./api");
      await spotifySetToken(JSON.parse(sp));
    } catch {
      localStorage.removeItem("kuro.spotify.token");
    }
  }
  // Сессия YouTube Music — тоже в телефоне
  const yt = localStorage.getItem("kuro.yt.cookies");
  if (yt) {
    try {
      const { ytmusicSetCookies } = await import("./api");
      await ytmusicSetCookies(yt);
    } catch {
      localStorage.removeItem("kuro.yt.cookies");
    }
  }

  const [sc, ytAcc, spAcc] = await Promise.all([
    scAccount().catch(() => null),
    ytAccount().catch(() => null),
    spotifyMe().catch(() => null),
  ]);
  store.sc = { connected: !!sc?.connected, name: sc?.username ?? "" };
  store.yt = { connected: !!ytAcc?.connected, name: ytAcc?.name ?? "" };
  store.spotify = { connected: !!spAcc, name: spAcc?.name ?? "" };
  // Яндекс проверяем отдельно: токен лежит в хранилище телефона
  const token = localStorage.getItem("kuro.yandex.token");
  if (token) {
    const acc = await import("./api").then((m) => m.yandexSetToken(token)).catch(() => null);
    store.yandex = { connected: !!acc, name: acc?.name ?? "", plus: !!acc?.hasPlus };
    if (!acc) localStorage.removeItem("kuro.yandex.token");
  } else {
    store.yandex = { connected: false, name: "", plus: false };
  }
}

/** Любимые треки и плейлисты из подключённых сервисов */
export async function loadLibrary() {
  const liked: Track[] = [];
  const lists: Playlist[] = [];

  if (store.sc.connected) {
    const [l, p] = await Promise.all([
      scLiked(200).catch(() => []),
      scPlaylists().catch(() => []),
    ]);
    liked.push(...l.map(fromSc));
    lists.push(
      ...p.map((p2) => ({
        id: p2.id,
        providerId: "soundcloud",
        name: p2.title,
        trackIds: [],
        updatedAt: Date.now(),
        cover: p2.cover ?? undefined,
      })),
    );
  }
  if (store.yt.connected) {
    const [l, p] = await Promise.all([
      ytLiked(200).catch(() => []),
      ytPlaylists().catch(() => []),
    ]);
    liked.push(...l.map(fromYt));
    lists.push(
      ...p.map((p2) => ({
        id: p2.id,
        providerId: "ytmusic",
        name: p2.title,
        trackIds: [],
        updatedAt: Date.now(),
      })),
    );
  }
  if (store.yandex.connected) {
    const [l, p] = await Promise.all([
      yandexLiked().catch(() => []),
      yandexPlaylists().catch(() => []),
    ]);
    liked.push(...l.map(fromY));
    lists.push(
      ...p.map((p2) => ({
        id: String(p2.kind),
        providerId: "yandex",
        name: p2.title,
        trackIds: [],
        updatedAt: Date.now(),
        // Яндекс сразу отдаёт треки плейлиста
        tracks: (p2.tracks ?? []).map(fromY),
      })),
    );
  }
  if (store.spotify.connected) {
    const [l, p] = await Promise.all([
      spotifyLibrary().catch(() => []),
      spotifyPlaylists().catch(() => []),
    ]);
    liked.push(...l.map(fromSp));
    lists.push(
      ...p.map((p2) => ({
        id: p2.id,
        providerId: "spotify",
        name: p2.name,
        trackIds: [],
        updatedAt: Date.now(),
        cover: p2.image ?? undefined,
      })),
    );
  }

  store.liked = liked;
  store.playlists = lists;
}

/** Исполнители, на которых строится подборка */
function seedArtists(): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const t of store.liked) {
    const a = t.artist?.trim();
    if (!a) continue;
    const key = a.toLowerCase();
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(a);
    if (out.length >= 10) break;
  }
  return out;
}

/**
 * Собирает «Мой эфир»: ищет похожих на любимых исполнителей и берёт по треку
 * от каждого нового исполнителя. Источники — YouTube Music и SoundCloud
 * (полные треки без подписки) и Яндекс, если есть вход.
 */
export async function buildMix() {
  store.mixState = "loading";
  store.mixError = "";
  try {
    const seeds = seedArtists();
    const known = new Set(store.liked.map((t) => (t.artist ?? "").toLowerCase()));
    const found: Track[] = [];
    const seenArtists = new Set<string>();
    const seenTracks = new Set<string>();

    for (const seed of seeds) {
      const queries: Promise<Track[]>[] = [searchYtMusic(seed, 5), searchSoundCloud(seed, 5)];
      if (store.yandex.connected) queries.push(searchYandex([seed]));
      const groups = await Promise.allSettled(queries);

      let picked = false;
      for (const g of groups) {
        if (picked || g.status !== "fulfilled") continue;
        for (const t of g.value) {
          const artist = (t.artist ?? "").trim();
          const key = artist.toLowerCase();
          const trackKey = `${t.providerId}:${t.id}`;
          if (!artist || key === seed.toLowerCase()) continue; // ищем именно похожих
          if (seenArtists.has(key) || seenTracks.has(trackKey)) continue;
          seenArtists.add(key);
          seenTracks.add(trackKey);
          found.push(t);
          picked = true;
          break;
        }
      }
    }

    // Знакомые исполнители — в конец, новые — вперёд
    found.sort((a, b) => Number(known.has((a.artist ?? "").toLowerCase())) - Number(known.has((b.artist ?? "").toLowerCase())));
    store.mix = found;
    store.mixState = "ready";
    if (!found.length) store.mixError = "Пока не нашлось похожих. Войдите в сервис или добавьте любимые треки.";
  } catch (e) {
    store.mixState = "error";
    store.mixError = e instanceof Error ? e.message : String(e);
  }
}

/** Поиск по всем доступным источникам сразу */
export async function searchAll(query: string) {
  store.query = query;
  const q = query.trim();
  if (!q) {
    store.results = [];
    return;
  }
  store.searching = true;
  store.searchError = "";
  const jobs: { name: string; id: string; run: () => Promise<Track[]> }[] = [
    { name: "YouTube Music", id: "ytmusic", run: () => searchYtMusic(q, 25) },
    { name: "SoundCloud", id: "soundcloud", run: () => searchSoundCloud(q, 25) },
  ];
  if (store.yandex.connected) jobs.push({ name: "Яндекс Музыка", id: "yandex", run: () => searchYandex([q]) });
  if (store.spotify.connected) jobs.push({ name: "Spotify", id: "spotify", run: () => searchSpotify(q) });

  const settled = await Promise.allSettled(jobs.map((j) => j.run()));
  store.results = settled.map((r, i) => ({
    name: jobs[i].name,
    id: jobs[i].id,
    tracks: r.status === "fulfilled" ? r.value : [],
  }));
  store.searching = false;
  if (settled.every((r) => r.status === "rejected")) {
    store.searchError = "Ни один источник не ответил";
  }
}
