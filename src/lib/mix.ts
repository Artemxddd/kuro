import type { Track } from "./types";

/**
 * Ядро «Моего эфира»: профиль вкуса и подбор треков.
 *
 * Здесь нет ни сети, ни хранилища — только чистые функции. Их можно
 * проверять обычными тестами (scripts/mix.test.ts), а сеть и учётные
 * данные подключает mix.svelte.ts.
 */

/** Как ищем: по похожим, по любимым или по жанру */
export type MixMode = "similar" | "favorites" | "genre";

/** Откуда берём треки */
export type MixSource = "yandex" | "ytmusic" | "soundcloud" | "spotify";

/** Трек в том виде, в каком его знает подбор */
export interface TasteTrack {
  id: string;
  providerId: string;
  title: string;
  artist: string;
  album: string;
  /** Жанр трека, если сервис его отдаёт */
  genre?: string;
  /**
   * Длительность в секундах
   *
   * Обязательна для настоящего трека: без неё ядро отклоняет запрос текста
   * песни (`duration` в запросе — число, а не «может быть»).
   */
  duration?: number;
  /** Адрес обложки */
  cover?: string;
  /** Путь к файлу — только для локальных треков */
  path?: string;
  /** id исполнителя и альбома в сервисе */
  artistId?: string;
  albumId?: string;
  /** Ссылка на короткий отрывок (30 секунд) */
  preview?: string;
}

/** Запись в истории прослушиваний */
export interface HistoryEntry {
  providerId: string;
  id: string;
  title: string;
  artist: string;
  album: string;
  /** Когда послушали (мс) */
  at: number;
}

/** Исполнитель с накопленным весом в профиле */
export interface ScoredArtist {
  name: string;
  score: number;
  /** Откуда пришёл вес: "liked" | "recent" | "library" | "old" | "fresh" */
  from: string[];
}

/** Профиль вкуса слушателя */
export interface TasteProfile {
  artists: ScoredArtist[];
  /** Исполнители, которые слушают прямо сейчас — по свежим прослушиваниям */
  recent: ScoredArtist[];
  genres: ScoredArtist[];
  /** Сколько сигналов учтено */
  signals: number;
  /** Покрыт ли вкус чем-то вообще */
  empty: boolean;
}

/** Опора подбора: исполнитель или жанр, по которому ищем */
export interface Seed {
  name: string;
  /** Вес: чем больше, тем важнее */
  weight: number;
  /** Откуда взялась опора */
  origin: "favorite" | "similar" | "genre";
}

/** Похожий исполнитель с весом: чем больше вес, тем ближе к вкусу */
export interface SimilarSeed {
  name: string;
  /** Вес, перенесённый от исполнителя, у которого нашли похожего */
  weight: number;
}

/** Кандидат с оценкой и объяснением */
export interface MixCandidate {
  track: TasteTrack;
  /** Насколько трек подходит вкусу */
  score: number;
  /** Почему трек попал в подборку */
  reasons: string[];
}

const DAY = 24 * 60 * 60 * 1000;

/**
 * Веса сигналов
 *
 * Лайк — самый сильный знак, прослушанное за неделю — почти такой же.
 * Свежесть прослушивания добавляется сверху: то, что звучало сегодня,
 * должно стоять выше того, что звучало месяц назад.
 */
const W_LIKED = 3;
const W_RECENT = 2.4;
const W_OLD = 0.6;
const W_LIBRARY = 0.8;
/** Бонус за совсем свежий прослушанный трек */
const W_FRESH = 3;
/** Сколько дней «живёт» бонус свежести */
const FRESH_DAYS = 2.5;

/**
 * Вклад количества треков одного исполнителя
 *
 * Линейный счёт не годится: у Яндекса «Мне нравится» — это часто вся
 * библиотека, и исполнитель с 50 треками просто забивал бы собой всех.
 * Поэтому вклад растёт логарифмически: первый трек весит как три, а
 * пятидесятый почти ничего не добавляет.
 */
function scale(count: number): number {
  if (count <= 0) return 0;
  return 1 + Math.log2(count);
}


/** Имя исполнителя приводится к сравнимому виду */
export function normalizeArtist(name: string): string {
  return name
    .split(/,\s*/)[0]
    .replace(/\s*\(.*?\)\s*/g, " ")
    .replace(/\s+feat\.?\s+.*$/i, "")
    .replace(/\s+&.*$/, "")
    .trim()
    .toLowerCase();
}

/** Все исполнители трека: «A, B» → ["A", "B"] */
export function artistNames(track: { artist: string }): string[] {
  return track.artist
    .split(/,\s*/)
    .map((a) => a.replace(/\s+feat\.?\s+.*$/i, "").trim())
    .filter(Boolean);
}

/**
 * Похож ли исполнитель трека на искомого
 *
 * Сравнение мягкое: у каталогов имена отличаются («CUPSIZE» и «Cupsize»,
 * «Мiyagi & Andy Panda» и «Мiyagi»), и трек не должен теряться из-за
 * одной лишней буквы.
 */
export function artistMatches(trackArtist: string, seed: string): boolean {
  const a = normalizeArtist(trackArtist);
  const b = normalizeArtist(seed);
  if (!a || !b) return false;
  if (a === b) return true;
  if (a.includes(b) || b.includes(a)) return true;
  // Совпадение по одному слову: «NLE» и «NLE Exploited»
  const aw = a.split(/\s+/).filter((w) => w.length >= 3);
  const bw = b.split(/\s+/).filter((w) => w.length >= 3);
  return aw.some((w) => bw.includes(w));
}

/** Ключ трека в одном сервисе */
export function trackKey(providerId: string, id: string): string {
  return `${providerId}:${id}`;
}

/** Название трека приводится к сравнимому виду */
export function normalizeTitle(title: string): string {
  return title
    .toLowerCase()
    .replace(/\s*[([][^)\]]*[)\]]\s*/g, " ")
    .replace(/\s+feat\.?\s+.*$/i, "")
    .replace(/[–—-]+.*$/, "")
    .replace(/\s+/g, " ")
    .trim();
}

/**
 * Ключ песни по названию и исполнителю
 *
 * Один и тот же трек есть в нескольких сервисах, и id у них разные.
 * По ключу песни такие дубли убираются: услышанное на Яндексе не должно
 * снова появляться из YouTube Music.
 */
export function songKey(track: { artist: string; title: string }): string {
  return `${normalizeArtist(track.artist)}|${normalizeTitle(track.title)}`;
}

/** Ключи песен, которые уже есть в библиотеке */
export function knownSongKeys(tracks: TasteTrack[]): Set<string> {
  const out = new Set<string>();
  for (const t of tracks) out.add(songKey(t));
  return out;
}

/** Исполнители, которые уже есть в библиотеке */
export function knownArtists(tracks: TasteTrack[]): Set<string> {
  const out = new Set<string>();
  for (const t of tracks) {
    for (const a of artistNames(t)) out.add(normalizeArtist(a));
  }
  return out;
}

interface ArtistAccum {
  /** Сколько треков отметки «Мне нравится» */
  liked: number;
  /** Сколько треков в библиотеке (без уже посчитанных лайков) */
  library: number;
  /** Сколько раз слушали за неделю */
  recent: number;
  /** Сколько раз слушали раньше */
  old: number;
  /** Когда слушали в последний раз */
  lastAt: number;
  from: Set<string>;
}

function bump(map: Map<string, ArtistAccum>, name: string, from: string) {
  const key = normalizeArtist(name);
  if (!key) return;
  const e = map.get(key) ?? { liked: 0, library: 0, recent: 0, old: 0, lastAt: 0, from: new Set<string>() };
  e.from.add(from);
  map.set(key, e);
}

/** Параметры построения профиля */
export interface ProfileInput {
  /** Вся библиотека */
  library: TasteTrack[];
  /** «Мне нравится» из всех сервисов */
  liked: TasteTrack[];
  /** История прослушиваний */
  history: HistoryEntry[];
  /** Жанры исполнителей: имя исполнителя → жанры (заполняется каталогом) */
  genres?: Record<string, string[]>;
  /** Текущее время (мс) */
  now?: number;
  /** За какой срок считать «недавним» (по умолчанию неделя) */
  windowMs?: number;
}

/**
 * Собирает профиль вкуса: любимые исполнители, жанры и недавние прослушивания
 *
 * Три важных правила:
 *
 * 1. **Один трек считается один раз.** У Яндекса «Мне нравится» — это часто
 *    вся библиотека, и без этого каждый исполнитель получал бы двойной вес.
 * 2. **Количество треков одного исполнителя не линейно.** 50 треков одного
 *    артиста не должны забивать всех остальных — вклад растёт логарифмом.
 * 3. **Свежесть важнее накопленного.** То, что звучало сегодня, стоит выше,
 *    чем то, что слушали месяц назад, даже если его больше в библиотеке.
 */
export function buildProfile(input: ProfileInput): TasteProfile {
  const now = input.now ?? Date.now();
  const windowMs = input.windowMs ?? 7 * DAY;
  const artists = new Map<string, ArtistAccum>();
  const genres = new Map<string, { score: number; from: Set<string> }>();
  let signals = 0;

  const addGenre = (artist: string, genre: string, weight: number) => {
    const key = genre.trim().toLowerCase();
    if (!key) return;
    const e = genres.get(key) ?? { score: 0, from: new Set<string>() };
    e.score += weight;
    e.from.add(artist);
    genres.set(key, e);
  };

  // Песни, которые уже засчитаны как лайк: их не считаем ещё раз в библиотеке
  const likedSongs = new Set<string>();
  for (const t of input.liked) {
    likedSongs.add(songKey(t));
    signals++;
    for (const a of artistNames(t)) {
      bump(artists, a, "liked");
      const e = artists.get(normalizeArtist(a));
      if (e) e.liked++;
    }
  }
  for (const t of input.library) {
    signals++;
    if (likedSongs.has(songKey(t))) continue;
    for (const a of artistNames(t)) {
      bump(artists, a, "library");
      const e = artists.get(normalizeArtist(a));
      if (e) e.library++;
    }
  }
  for (const h of input.history) {
    signals++;
    const fresh = now - h.at <= windowMs;
    for (const a of artistNames(h)) {
      bump(artists, a, fresh ? "recent" : "old");
      const e = artists.get(normalizeArtist(a));
      if (!e) continue;
      if (fresh) e.recent++;
      else e.old++;
      if (h.at > e.lastAt) e.lastAt = h.at;
    }
  }

  // Вес исполнителя: лайки, библиотека, прослушивания и бонус за свежесть
  const artistList: ScoredArtist[] = [];
  const recentList: ScoredArtist[] = [];
  /** Вес исполнителя без учёта давних прослушиваний — по нему считаются жанры */
  const baseWeight = new Map<string, number>();
  for (const [name, e] of artists) {
    const days = e.lastAt ? (now - e.lastAt) / DAY : Infinity;
    const fresh = e.lastAt ? W_FRESH * Math.exp(-days / FRESH_DAYS) : 0;
    const base =
      W_LIKED * scale(e.liked) + W_LIBRARY * scale(e.library) + W_RECENT * scale(e.recent);
    const score = base + W_OLD * scale(e.old) + fresh;
    baseWeight.set(name, base);
    const from = [...e.from];
    if (fresh > 0.05) from.push("fresh");
    artistList.push({ name, score: Math.round(score * 100) / 100, from });
    // Кто звучит прямо сейчас: свежие прослушивания плюс их же бонус
    if (e.recent > 0 || fresh > 0.05) {
      recentList.push({
        name,
        score: Math.round((W_RECENT * scale(e.recent) + fresh) * 100) / 100,
        from,
      });
    }
  }
  artistList.sort((a, b) => b.score - a.score);
  recentList.sort((a, b) => b.score - a.score);

  // Жанры известны только для части исполнителей: берём их у всех, кого знаем.
  // Вес жанра — часть веса исполнителя, чтобы один жанр не перевешивал вкус
  const map = input.genres ?? {};
  for (const [artist, e] of artists) {
    const list = map[artist];
    if (!list?.length) continue;
    const weight = baseWeight.get(artist) ?? 0;
    for (const g of list) addGenre(artist, g, weight * 0.6);
  }

  const genreList = [...genres.entries()]
    .map(([name, e]) => ({ name, score: Math.round(e.score * 100) / 100, from: [...e.from].slice(0, 3) }))
    .sort((a, b) => b.score - a.score);

  return {
    artists: artistList,
    recent: recentList,
    genres: genreList,
    signals,
    empty: artistList.length === 0,
  };
}


/**
 * Опоры подбора: по чему ищем треки
 *
 * В режиме «похожим» к любимым добавляются похожие исполнители — именно
 * они дают новые находки, а не те же треки, что уже в библиотеке.
 *
 * Кто звучал недавно, получает повышенный вес: эфир должен отражать то,
 * что слушают сейчас, а не только общую копилку лайков.
 */
export function planSeeds(profile: TasteProfile, mode: MixMode, similar: SimilarSeed[] = []): Seed[] {
  if (mode === "genre") {
    return profile.genres.slice(0, 3).map((g) => ({ name: g.name, weight: g.score, origin: "genre" }));
  }

  // Собираем опоры по имени, чтобы не дублировать одного исполнителя
  const seeds = new Map<string, Seed>();
  const put = (name: string, weight: number, origin: Seed["origin"]) => {
    const key = normalizeArtist(name);
    if (!key) return;
    const have = seeds.get(key);
    if (have) {
      if (weight > have.weight) {
        have.weight = weight;
        have.origin = origin;
      }
      return;
    }
    seeds.set(key, { name, weight, origin });
  };

  for (const a of profile.artists.slice(0, 8)) put(a.name, a.score, "favorite");
  // Свежее прослушивание важнее накопленного: вес слегка поднимаем
  for (const a of profile.recent.slice(0, 5)) put(a.name, a.score * 1.4, "favorite");

  if (mode === "similar") {
    // Вес похожего исполнителя берётся у того, у кого его нашли:
    // находка от «свежего» исполнителя важнее, чем от забытого
    for (const s of similar.slice(0, 24)) put(s.name, s.weight * 0.6, "similar");
  }

  return [...seeds.values()].sort((a, b) => b.weight - a.weight);
}

/** Жанры трека: из самого трека и из известных жанров его исполнителей */
export function trackGenres(track: TasteTrack, genres?: Record<string, string[]>): string[] {
  const out: string[] = [];
  const own = track.genre?.trim().toLowerCase();
  if (own) out.push(own);
  const map = genres ?? {};
  for (const a of artistNames(track)) {
    for (const g of map[normalizeArtist(a)] ?? []) {
      const key = g.trim().toLowerCase();
      if (key && !out.includes(key)) out.push(key);
    }
  }
  return out;
}

/** Совпадает ли жанр трека с искомым жанром */
export function genreMatches(track: TasteTrack, genre: string, genres?: Record<string, string[]>): boolean {
  const want = genre.trim().toLowerCase();
  if (!want) return false;
  return trackGenres(track, genres).some((g) => g === want || g.includes(want) || want.includes(g));
}

/** Параметры оценки кандидата */
export interface ScoreOptions {
  /** Жанры исполнителей: имя → жанры */
  genres?: Record<string, string[]>;
}

/** Оценка одного кандидата по опорам */
export function scoreCandidate(track: TasteTrack, seeds: Seed[], opts: ScoreOptions = {}): MixCandidate {
  const reasons: string[] = [];
  let score = 0;
  // Длительность обязательна для настоящего трека: ядро ждёт число
  const full = { ...track, duration: track.duration ?? 0 } as unknown as Track;
  if (!seeds.length) return { track: full, score: 0, reasons };

  // Вес приводим к единице: иначе разница между опорами забивает остальное
  const max = Math.max(...seeds.map((s) => s.weight), 0.0001);

  for (const seed of seeds) {
    if (seed.origin === "genre") {
      if (!genreMatches(track, seed.name, opts.genres)) continue;
      score += (seed.weight / max) * 0.5;
      if (!reasons.includes("по любимому жанру")) reasons.push("по любимому жанру");
      continue;
    }
    if (!artistMatches(track.artist, seed.name)) continue;
    score += seed.weight / max;
    const why =
      seed.origin === "similar"
        ? "похожий исполнитель"
        : "любимый исполнитель";
    if (!reasons.includes(why)) reasons.push(why);
  }

  return { track: full, score: Math.round(score * 100) / 100, reasons };
}

/** Параметры отсева уже знакомого */
export interface DiscoveryOptions {
  /** Исполнители, которые уже есть в библиотеке */
  knownArtists: Set<string>;
  /** Песни, которые уже есть в библиотеке (по названию и исполнителю) */
  knownSongs: Set<string>;
  /** Насколько режем треки уже знакомых исполнителей */
  knownPenalty?: number;
}

/**
 * Отсев того, что и так уже знакомо
 *
 * Без этого эфир состоит из треков любимых исполнителей, но с других
 * сервисов: id у них разные, и исключение по id их не замечало. Теперь
 * сравнивается сама песня (исполнитель + название), а треки уже знакомых
 * исполнителей уходят в конец: эфир — это находки, а не переборка
 * копилки.
 *
 * Финальный выбор делает `selectMix`: он умеет ещё и добирать знакомым,
 * если находок не хватило.
 */
export function applyDiscovery(candidates: MixCandidate[], opts: DiscoveryOptions): MixCandidate[] {
  const penalty = opts.knownPenalty ?? 0.35;
  const out: MixCandidate[] = [];
  for (const c of candidates) {
    // Та же песня из другого сервиса — повтор, а не находка
    if (opts.knownSongs.has(songKey(c.track))) continue;
    const artist = normalizeArtist(c.track.artist);
    if (opts.knownArtists.has(artist)) {
      out.push({ ...c, score: Math.round(c.score * penalty * 100) / 100 });
      continue;
    }
    const reasons = c.reasons.includes("новый исполнитель") ? c.reasons : [...c.reasons, "новый исполнитель"];
    out.push({ ...c, reasons });
  }
  return out;
}

/** Параметры финального отбора */
export interface SelectOptions {
  /** Сколько треков взять */
  limit?: number;
  /** Сколько треков от одного исполнителя допустимо */
  maxPerArtist?: number;
  /** Ключи треков, которые уже не надо предлагать */
  exclude?: Set<string>;
  /** Исполнители, которые уже есть в библиотеке */
  knownArtists?: Set<string>;
  /** Песни, которые уже есть в библиотеке */
  knownSongs?: Set<string>;
  /** Штрафовать ли треки уже знакомых исполнителей */
  penalizeKnown?: boolean;
  /** Сколько находок нужно, чтобы не добирать знакомым */
  minFinds?: number;
}

/**
 * Финальный отбор: сначала находки, потом уже знакомое
 *
 * Трек, который уже есть в библиотеке, не приносит ничего нового, поэтому
 * находки идут первыми. Но если находок мало, эфир добирается треками
 * знакомых исполнителей — пустой список хуже, чем повтор.
 */
export function selectMix(candidates: MixCandidate[], opts: SelectOptions = {}): MixCandidate[] {
  const limit = opts.limit ?? 40;
  const maxPerArtist = opts.maxPerArtist ?? 1;
  const exclude = opts.exclude ?? new Set<string>();
  const known = opts.knownArtists ?? new Set<string>();
  const knownSongs = opts.knownSongs ?? new Set<string>();
  const penalize = opts.penalizeKnown ?? true;
  const minFinds = opts.minFinds ?? 12;

  const fresh: MixCandidate[] = [];
  const old: MixCandidate[] = [];
  for (const c of candidates) {
    if (exclude.has(trackKey(c.track.providerId, c.track.id))) continue;
    // Та же песня из другого сервиса — повтор, а не находка
    if (knownSongs.has(songKey(c.track))) {
      old.push(c);
      continue;
    }
    const isKnown = known.has(normalizeArtist(c.track.artist));
    let score = c.score;
    const reasons = [...c.reasons];
    if (isKnown) {
      // Свои исполнители остаются, но уходят в конец: эфир — это находки
      if (penalize) score *= 0.35;
    } else if (!reasons.includes("новый исполнитель")) {
      reasons.push("новый исполнитель");
    }
    fresh.push({ ...c, score: Math.round(score * 100) / 100, reasons });
  }

  const picked = pickMix(fresh, { limit, maxPerArtist });
  if (picked.length >= minFinds) return picked;

  // Находок мало — добираем уже знакомыми, чтобы эфир не был пустым
  const taken = new Set(picked.map((c) => trackKey(c.track.providerId, c.track.id)));
  const rest = pickMix(old, { limit: limit - picked.length, maxPerArtist, exclude: taken });
  return [...picked, ...rest];
}

/** Параметры отбора */
export interface PickOptions {
  /** Сколько треков взять */
  limit?: number;
  /** Сколько треков от одного исполнителя допустимо */
  maxPerArtist?: number;
  /** Ключи треков, которые уже не надо предлагать */
  exclude?: Set<string>;
  /** Ключи треков, которые уже в библиотеке: их можно предлагать, но с меньшим весом */
  known?: Set<string>;
  /** Повторять треки из своей библиотеки? */
  includeKnown?: boolean;
}

/**
 * Отбирает треки для эфира: по оценке, с разнообразием исполнителей
 *
 * Один исполнитель не занимает всю подборку: у каждого ограничено число
 * треков (по умолчанию один), а похожие между собой идут по очереди.
 */
export function pickMix(candidates: MixCandidate[], opts: PickOptions = {}): MixCandidate[] {
  const limit = opts.limit ?? 40;
  const maxPerArtist = opts.maxPerArtist ?? 1;
  const exclude = opts.exclude ?? new Set<string>();
  const known = opts.known ?? new Set<string>();

  const usable = candidates.filter((c) => {
    const key = trackKey(c.track.providerId, c.track.id);
    if (exclude.has(key)) return false;
    if (!opts.includeKnown && known.has(key)) return false;
    return true;
  });

  // Сортируем по оценке, но внутри близких оценок порядок случайный:
  // так эфир каждый раз звучит немного по-разному
  const sorted = usable
    .map((c) => ({ c, tie: Math.random() }))
    .sort((a, b) => b.c.score - a.c.score || a.tie - b.tie)
    .map((x) => x.c);

  const perArtist = new Map<string, number>();
  const out: MixCandidate[] = [];

  for (const c of sorted) {
    if (out.length >= limit) break;
    const artist = normalizeArtist(c.track.artist) || c.track.id;
    const used = perArtist.get(artist) ?? 0;
    if (used >= maxPerArtist) continue;
    perArtist.set(artist, used + 1);
    out.push(c);
  }
  return out;
}

/**
 * Перемешивает треки так, чтобы исполнители не шли подряд
 *
 * Оценка остаётся основной, но порядок «по кругу»: сначала лучший трек
 * первого исполнителя, потом лучший трек второго, и так далее.
 */
export function interleave(candidates: MixCandidate[], limit = 40): MixCandidate[] {
  const groups = new Map<string, MixCandidate[]>();
  for (const c of candidates) {
    const artist = normalizeArtist(c.track.artist) || c.track.id;
    const g = groups.get(artist) ?? [];
    g.push(c);
    groups.set(artist, g);
  }
  for (const g of groups.values()) g.sort((a, b) => b.score - a.score);

  const order = [...groups.values()].sort((a, b) => (b[0]?.score ?? 0) - (a[0]?.score ?? 0));
  const out: MixCandidate[] = [];
  let round = 0;
  while (out.length < limit) {
    let added = false;
    for (const g of order) {
      const c = g[round];
      if (!c) continue;
      out.push(c);
      added = true;
      if (out.length >= limit) break;
    }
    if (!added) break;
    round++;
  }
  return out;
}

/** Ключи треков библиотеки — их не предлагаем заново */
export function knownKeys(tracks: TasteTrack[]): Set<string> {
  return new Set(tracks.map((t) => trackKey(t.providerId, t.id)));
}

/** Ключи недавно прослушанного — это уже не «свежая» находка */
export function recentKeys(history: HistoryEntry[], windowMs = 7 * DAY, now = Date.now()): Set<string> {
  const out = new Set<string>();
  for (const h of history) {
    if (now - h.at <= windowMs) out.add(trackKey(h.providerId, h.id));
  }
  return out;
}

/** Режимы подбора — как они выглядят в интерфейсе */
export const MIX_MODES: { id: MixMode; title: string; note: string }[] = [
  { id: "similar", title: "Похожие", note: "Любимые исполнители и похожие на них" },
  { id: "favorites", title: "Любимые", note: "Только те, кого ты любишь" },
  { id: "genre", title: "По жанру", note: "По любимому жанру" },
];

/** Сервисы-источники подборки */
export const MIX_SOURCES: { id: MixSource; title: string; note: string }[] = [
  { id: "yandex", title: "Яндекс Музыка", note: "Нужен вход в Яндекс Музыку" },
  { id: "ytmusic", title: "YouTube Music", note: "Каталог доступен без входа" },
  { id: "soundcloud", title: "SoundCloud", note: "Каталог доступен без входа" },
  { id: "spotify", title: "Spotify", note: "Нужен вход в Spotify" },
];
