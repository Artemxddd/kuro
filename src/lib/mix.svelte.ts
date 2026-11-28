import type { Track } from "./types";
import { readJson, writeJson } from "./storage";
import {
  buildProfile,
  interleave,
  knownArtists,
  knownKeys,
  knownSongKeys,
  normalizeArtist,
  pickMix,
  planSeeds,
  recentKeys,
  scoreCandidate,
  selectMix,
  songKey,
  trackKey,
  type HistoryEntry,
  type MixCandidate,
  type MixMode,
  type MixSource,
  type Seed,
  type SimilarSeed,
  type TasteProfile,
  type TasteTrack,
} from "./mix";
import { library } from "./library.svelte";
import { yandex, ytmusic, soundcloud, spotify } from "./providers/registry";
import { searchYtMusic } from "./providers/ytmusic.svelte";
import { searchSoundCloud } from "./providers/soundcloud.svelte";
import { searchSpotify, similarSpotifyArtists, recommendSpotify } from "./providers/spotify.svelte";
import { searchCatalog, artistPage } from "./catalog";

/**
 * «Мой эфир»: персональная подборка треков под вкус слушателя.
 *
 * Источники вкуса: вся библиотека, «Мне нравится» во всех сервисах,
 * история прослушиваний за неделю и жанры любимых исполнителей.
 * Кандидаты собираются поиском в выбранных сервисах — по любимым
 * исполнителям, по похожим на них и по любимому жанру.
 */

const HISTORY_KEY = "mix.history.v1";
/** Старый ключ волны: историю переносим, чтобы не терять накопленное */
const OLD_HISTORY_KEY = "wave.history.v1";
const GENRES_KEY = "mix.genres.v1";
const OLD_GENRES_KEY = "wave.genres.v1";
const SOURCES_KEY = "mix.sources.v1";
const MODE_KEY = "mix.mode.v1";
/** Треки, которые пользователь попросил больше не предлагать */
const HIDDEN_KEY = "mix.hidden.v1";
/** Один и тот же трек не засчитывается дважды за это время */
const DUP_WINDOW = 5 * 60 * 1000;
/** Сколько кандидатов набираем от одного запроса */
const PER_QUERY = 8;
/** Сколько треков в эфире */
const MIX_SIZE = 40;
/** Сколько запросов (исполнителей или жанров) делаем за раз */
const MAX_QUERIES = 24;

interface GenreCache {
  at: number;
  map: Record<string, string[]>;
}

/** История: новый ключ, а при его отсутствии — старый */
function readHistory(): HistoryEntry[] {
  const now = readJson<HistoryEntry[] | null>(HISTORY_KEY, null);
  if (now) return now;
  const old = readJson<HistoryEntry[] | null>(OLD_HISTORY_KEY, null);
  if (old) {
    writeJson(HISTORY_KEY, old);
    return old;
  }
  return [];
}

/** Жанры исполнителей (кэш на сутки, чтобы не спрашивать каталог каждый раз) */
function readGenres(): GenreCache {
  const c = readJson<GenreCache | null>(GENRES_KEY, null);
  if (c && Date.now() - c.at < 24 * 60 * 60 * 1000) return c;
  const old = readJson<GenreCache | null>(OLD_GENRES_KEY, null);
  if (old && Date.now() - old.at < 24 * 60 * 60 * 1000) {
    writeJson(GENRES_KEY, old);
    return old;
  }
  return { at: 0, map: {} };
}

/** Порядок: исполнители по кругу — сначала по одному имени от каждого */
function interleaveGroups(groups: SimilarSeed[][]): SimilarSeed[] {
  const out: SimilarSeed[] = [];
  const max = Math.max(0, ...groups.map((g) => g.length));
  for (let round = 0; round < max; round++) {
    for (const g of groups) {
      const item = g[round];
      if (item) out.push(item);
    }
  }
  return out;
}

class Mix {
  /** Треки эфира */
  tracks = $state<MixCandidate[]>([]);
  /** Профиль вкуса */
  profile = $state<TasteProfile | null>(null);
  /** Идёт ли подбор */
  loading = $state(false);
  /** Ошибка подбора */
  error = $state<string | null>(null);
  /** Что сейчас происходит («Ищу в YouTube Music…») */
  stage = $state("");
  /** Когда собрали эфир в последний раз */
  generatedAt = $state(0);
  /** Запускался ли эфир: до этого показываем настройки, а не список */
  started = $state(false);

  /** Выбранные сервисы-источники */
  sources = $state<MixSource[]>(readJson<MixSource[] | null>(SOURCES_KEY, null) ?? []);
  /** Режим подбора */
  mode = $state<MixMode>(readJson<MixMode | null>(MODE_KEY, null) ?? "similar");
  /** Ключи песен, которые больше не предлагаются */
  hidden = $state<string[]>(readJson<string[]>(HIDDEN_KEY, []));

  /** Для кого собрана подборка: название трека, если эфир из похожих */
  similarTo = $state<string | null>(null);

  private history = $state<HistoryEntry[]>(readHistory());

  /** Записывает трек в историю прослушиваний */
  record(track: Track) {
    const now = Date.now();
    const last = this.history[0];
    // Тот же трек, что и полминуты назад, — это перезапуск, а не новое слушание
    if (last && last.providerId === track.providerId && last.id === track.id && now - last.at < DUP_WINDOW) return;
    const entry: HistoryEntry = {
      providerId: track.providerId,
      id: track.id,
      title: track.title,
      artist: track.artist,
      album: track.album,
      at: now,
    };
    this.history = [entry, ...this.history].slice(0, 800);
    writeJson(HISTORY_KEY, this.history);
  }

  /** История прослушиваний */
  get plays(): HistoryEntry[] {
    return this.history;
  }

  /** Треки, которые слушали за последнюю неделю */
  get weekPlays(): HistoryEntry[] {
    const week = 7 * 24 * 60 * 60 * 1000;
    return this.history.filter((h) => Date.now() - h.at <= week);
  }

  /** Очистить историю */
  clearHistory() {
    this.history = [];
    writeJson(HISTORY_KEY, []);
  }

  /**
   * Прячет треки: больше не предлагать
   *
   * Ключ песни (исполнитель + название), а не id: трек из другого сервиса
   * тоже перестаёт попадать в эфир.
   */
  hide(tracks: TasteTrack[]) {
    if (!tracks.length) return;
    const keys = tracks.map((t) => songKey(t));
    this.hidden = [...new Set([...this.hidden, ...keys])];
    writeJson(HIDDEN_KEY, this.hidden);
    this.tracks = this.tracks.filter((c) => !this.hidden.includes(songKey(c.track)));
  }

  /** Скрытые песни — их можно вернуть в подборку */
  get hiddenCount(): number {
    return this.hidden.length;
  }

  /** Вернуть скрытые треки в подборку */
  unhideAll() {
    this.hidden = [];
    writeJson(HIDDEN_KEY, []);
  }

  /** Какие сервисы сейчас доступны для подборки */
  availableSources(): { id: MixSource; ok: boolean; note: string }[] {
    return [
      { id: "yandex", ok: !!yandex.account, note: yandex.account ? "вход есть" : "нужен вход в Яндекс Музыку" },
      { id: "ytmusic", ok: true, note: "каталог доступен без входа" },
      { id: "soundcloud", ok: true, note: "каталог доступен без входа" },
      { id: "spotify", ok: spotify.isConnected(), note: spotify.isConnected() ? "вход есть" : "нужен вход в Spotify" },
    ];
  }

  /** Включён ли сервис в подборке */
  hasSource(id: MixSource): boolean {
    return this.sources.includes(id);
  }

  /**
   * Первый запуск: включаем все доступные сервисы
   *
   * Список сохраняется, поэтому в следующий раз подборка останется
   * в тех источниках, которые выбрал пользователь.
   */
  ensureSources() {
    if (this.sources.length) return;
    const ok = this.availableSources()
      .filter((s) => s.ok)
      .map((s) => s.id);
    this.sources = ok;
    writeJson(SOURCES_KEY, ok);
  }

  /** Включает или выключает сервис-источник */
  toggleSource(id: MixSource) {
    const next = this.hasSource(id) ? this.sources.filter((s) => s !== id) : [...this.sources, id];
    this.sources = next;
    writeJson(SOURCES_KEY, next);
  }

  /** Меняет режим подбора */
  setMode(mode: MixMode) {
    this.mode = mode;
    writeJson(MODE_KEY, mode);
  }

  /** «Мне нравится» из всех сервисов — как треки */
  private likedTracks(): Track[] {
    const out: Track[] = [];
    const take = (providerId: string, ids: string[]) => {
      for (const id of ids) {
        const t = library.find(providerId, id);
        if (t) out.push(t);
      }
    };
    take("yandex", yandex.likedIds());
    take("ytmusic", ytmusic.likedIds());
    take("soundcloud", soundcloud.likedIds());
    take("spotify", spotify.liked);
    return out;
  }

  /** Жанры любимых исполнителей: спрашиваем каталог Яндекса, если есть вход */
  private async genreMap(artists: string[]): Promise<Record<string, string[]>> {
    const cache = readGenres();
    const map: Record<string, string[]> = { ...cache.map };
    if (!yandex.account) return map;

    const missing = artists.filter((a) => !map[a]);
    if (missing.length) {
      const got: Record<string, string[]> = {};
      for (const name of missing.slice(0, 8)) {
        try {
          const r = await searchCatalog(name);
          const best = r.artists[0];
          if (best?.genres?.length) got[normalizeArtist(name)] = best.genres;
        } catch {
          /* каталог может быть недоступен — просто без жанров */
        }
      }
      Object.assign(map, got);
      writeJson(GENRES_KEY, { at: Date.now(), map });
    }
    return map;
  }

  /**
   * Готовит профиль вкуса — без поиска треков
   *
   * Нужен экрану настройки: показывать любимых исполнителей и жанры
   * до того, как эфир запущен.
   */
  async prepare(): Promise<TasteProfile | null> {
    if (this.profile && !this.profile.empty) return this.profile;
    try {
      const lib = library.tracks;
      const liked = this.likedTracks();
      const genres = await this.genreMap(
        [...liked, ...lib]
          .flatMap((t) => t.artist.split(/,\s*/))
          .slice(0, 40)
          .map((a) => normalizeArtist(a)),
      );
      const profile = buildProfile({ library: lib, liked, history: this.history, genres });
      this.profile = profile;
      return profile;
    } catch {
      return this.profile;
    }
  }

  /**
   * Собирает эфир: профиль → опоры → кандидаты → отбор
   *
   * Треки появляются по ходу: как только сервис ответил, его находки уже
   * видны в списке. Список треков не показывается, пока эфир не запущен.
   */
  async generate(force = false): Promise<MixCandidate[]> {
    if (this.loading) return this.tracks;
    if (this.tracks.length && !force) return this.tracks;

    this.loading = true;
    this.error = null;
    this.stage = "Собираю твой вкус…";
    this.similarTo = null;

    try {
      const lib = library.tracks;
      const liked = this.likedTracks();
      const genres = await this.genreMap(
        [...liked, ...lib]
          .flatMap((t) => t.artist.split(/,\s*/))
          .slice(0, 40)
          .map((a) => normalizeArtist(a)),
      );

      const profile = buildProfile({
        library: lib,
        liked,
        history: this.history,
        genres,
      });
      this.profile = profile;

      if (profile.empty) {
        this.tracks = [];
        this.error = "Пока нечего подбирать: добавь треки в библиотеку или отметь «Мне нравится».";
        return [];
      }

      const top = profile.artists.slice(0, 8).map((a) => a.name);
      const similar = this.mode === "similar" ? await this.similarArtists(profile) : [];
      const seeds = planSeeds(profile, this.mode, similar);
      const queries = this.queries(profile, top, similar);

      // Что уже есть: песни отсеиваем совсем, знакомых исполнителей — мягко
      const known = new Set([...knownKeys(lib), ...recentKeys(this.history)]);
      const knownArtistsSet = knownArtists([...lib, ...liked]);
      const knownSongs = knownSongKeys([...lib, ...liked]);

      await this.collect(queries, {
        seeds,
        genres,
        known,
        knownArtistsSet,
        knownSongs,
        penalizeKnown: this.mode === "similar",
      });
      this.generatedAt = Date.now();
      return this.tracks;
    } catch (e) {
      this.error = String(e);
      return [];
    } finally {
      this.loading = false;
      this.stage = "";
    }
  }

  /**
   * Эфир из похожих на конкретный трек
   *
   * Опоры здесь не вкус пользователя, а один трек: сначала находятся похожие
   * исполнители (Яндекс и Spotify), потом по ним ищутся треки.
   */
  async generateSimilarTo(track: Track, flat = false): Promise<MixCandidate[]> {
    if (this.loading) return this.tracks;

    this.loading = true;
    this.error = null;
    this.stage = "Ищу похожих…";
    this.similarTo = track.title;
    // Экран эфира показываем сразу: пусть видно, что идёт сборка
    this.started = true;

    try {
      const sources = this.sources.filter((s) => this.availableSources().find((x) => x.id === s)?.ok);
      if (!sources.length) {
        this.tracks = [];
        this.error = "Не выбран ни один доступный сервис-источник.";
        return [];
      }

      // В полном списке ищем по большему числу похожих — иначе он не отличится
      // от отобранной подборки
      const names = await this.similarToNames(track.artist, track.title, flat ? 40 : MAX_QUERIES);
      if (!names.length) {
        this.tracks = [];
        this.error = "Похожих не нашлось: попробуй другой трек или включи другой источник.";
        return [];
      }

      const queries = names.map((text) => ({ text }));
      const seeds: Seed[] = names.map((name) => ({ name, weight: 1, origin: "similar" as const }));
      const lib = library.tracks;
      // В полном списке показываем всё похожее, включая уже знакомое, — иначе
      // список не отличится от подборки находок. В подборке, наоборот, —
      // только новое.
      const known = new Set<string>(
        flat ? [trackKey(track.providerId, track.id)] : [...knownKeys(lib), trackKey(track.providerId, track.id)],
      );
      const knownSongs = new Set<string>([
        ...(flat ? [] : knownSongKeys(lib)),
        songKey({ artist: track.artist, title: track.title }),
      ]);

      await this.collect(queries, {
        seeds,
        genres: {},
        known,
        knownArtistsSet: new Set<string>(),
        knownSongs,
        penalizeKnown: false,
        flat,
      });
      this.generatedAt = Date.now();
      return this.tracks;
    } catch (e) {
      this.error = String(e);
      return [];
    } finally {
      this.loading = false;
      this.stage = "";
    }
  }

  /**
   * Похожие исполнители для одного трека
   *
   * Два уровня: сначала похожие на самого исполнителя, потом похожие на них.
   * Если по имени ничего не нашлось (у мелких исполнителей похожих может не
   * быть), ищем по названию трека и берём исполнителя найденной песни.
   */
  private async similarToNames(name: string, title?: string, max = MAX_QUERIES): Promise<string[]> {
    const out: string[] = [];
    const seen = new Set<string>([normalizeArtist(name)]);
    const add = (n: string) => {
      const k = normalizeArtist(n);
      if (!k || seen.has(k)) return;
      seen.add(k);
      out.push(n);
    };

    const fetchYandex = async (n: string): Promise<string[]> => {
      if (!yandex.account) return [];
      const r = await searchCatalog(n);
      const id = r.artists[0]?.id;
      if (!id) return [];
      const page = await artistPage(id);
      return page.similar.map((a) => a.name);
    };
    const fetchSpotify = async (n: string): Promise<string[]> => {
      if (!spotify.isConnected()) return [];
      return similarSpotifyArtists(n, 8);
    };

    const first: string[] = [];
    for (const fetch of [fetchYandex, fetchSpotify]) {
      try {
        for (const n of await fetch(name)) {
          add(n);
          first.push(n);
        }
      } catch {
        /* сервис не ответил — идём дальше */
      }
    }
    // Второй уровень: там самые новые имена
    for (const n of first.slice(0, 8)) {
      for (const fetch of [fetchYandex, fetchSpotify]) {
        try {
          for (const x of await fetch(n)) add(x);
        } catch {
          /* сервис не ответил */
        }
      }
    }

    // Запасной путь: по названию песни находим исполнителя и ищем похожих для него
    if (!out.length && title) {
      try {
        const r = await searchCatalog(title);
        const artist = r.tracks[0]?.artist?.split(/,\s*/)[0]?.trim();
        if (artist && normalizeArtist(artist) !== normalizeArtist(name)) {
          return this.similarToNames(artist, undefined, max);
        }
      } catch {
        /* каталог не ответил */
      }
    }
    return out.slice(0, max);
  }

  /**
   * Общая часть сборки: запросы → кандидаты → отбор
   *
   * Список треков появляется по ходу: как только сервис ответил, его находки
   * уже видны в списке.
   */
  private async collect(
    queries: { text: string; genre?: string }[],
    opts: {
      seeds: Seed[];
      genres: Record<string, string[]>;
      known: Set<string>;
      knownArtistsSet: Set<string>;
      knownSongs: Set<string>;
      penalizeKnown: boolean;
      /** Полный список похожих, а не отобранная подборка */
      flat?: boolean;
    },
  ): Promise<void> {
    const found: MixCandidate[] = [];
    const seen = new Set<string>();

    const push = (tracks: TasteTrack[], genre?: string) => {
      for (const t of tracks) {
        const key = trackKey(t.providerId, t.id);
        if (seen.has(key)) continue;
        // Скрытые пользователем песни не попадают в эфир
        if (this.hidden.includes(songKey(t))) continue;
        seen.add(key);
        found.push(scoreCandidate({ ...t, genre: t.genre ?? genre }, opts.seeds, { genres: opts.genres }));
      }
      // Показываем находки сразу, не дожидаясь остальных сервисов
      this.publish(found, opts.known, opts.knownArtistsSet, opts.knownSongs, opts.penalizeKnown, opts.flat);
    };

    // Эфир запущен: экран переключается на список, который растёт по ходу
    this.started = true;

    for (const source of this.sources.filter((s) => this.availableSources().find((x) => x.id === s)?.ok)) {
      this.stage = `Ищу в ${this.sourceTitle(source)}…`;
      try {
        await this.gatherSource(source, queries, push);
      } catch {
        /* сервис не ответил — идём дальше по остальным */
      }
    }

    this.stage = "Отбираю лучшее…";
    // Знакомое отсекаем ещё раз: за это время могли прийти дубли из других сервисов
    const chosen = selectMix(found, {
      // В полном списке похожих ограничений меньше: показываем всё найденное
      limit: opts.flat ? 150 : MIX_SIZE,
      maxPerArtist: opts.flat ? 99 : 1,
      exclude: opts.known,
      knownArtists: opts.knownArtistsSet,
      knownSongs: opts.knownSongs,
      penalizeKnown: opts.penalizeKnown,
    });
    // Итоговый порядок: исполнители чередуются, чтобы эфир не звучал монотонно
    this.tracks = interleave(chosen, opts.flat ? 150 : MIX_SIZE);
    this.started = true;
  }

  /** Обновляет список находок на экране */
  private publish(
    found: MixCandidate[],
    exclude: Set<string>,
    knownArtistsSet: Set<string>,
    knownSongs: Set<string>,
    penalizeKnown = this.mode === "similar",
    flat = false,
  ) {
    this.tracks = selectMix(found, {
      limit: flat ? 150 : MIX_SIZE,
      maxPerArtist: flat ? 99 : 1,
      exclude,
      knownArtists: knownArtistsSet,
      knownSongs,
      penalizeKnown,
    });
  }

  /** Название сервиса для подсказки */
  private sourceTitle(id: MixSource): string {
    return (
      { yandex: "Яндекс Музыке", ytmusic: "YouTube Music", soundcloud: "SoundCloud", spotify: "Spotify" }[id] ?? id
    );
  }

  /**
   * Запросы, по которым ищем треки
   *
   * Сначала идут похожие исполнители — именно они приносят находки, а уже
   * потом любимые: их треки в основном уже есть в библиотеке.
   */
  private queries(
    profile: TasteProfile,
    top: string[],
    similar: SimilarSeed[],
  ): { text: string; genre?: string }[] {
    if (this.mode === "genre") {
      return profile.genres.slice(0, 3).map((g) => ({ text: g.name, genre: g.name }));
    }
    const out: { text: string; genre?: string }[] = [];
    const add = (text: string) => {
      if (out.length >= MAX_QUERIES) return;
      if (out.some((q) => normalizeArtist(q.text) === normalizeArtist(text))) return;
      out.push({ text });
    };
    // Находки вперёд: похожие, затем те, кого слушали недавно
    for (const s of similar) add(s.name);
    for (const a of profile.recent.slice(0, 2)) add(a.name);
    for (const t of top.slice(0, 2)) add(t);
    return out;
  }

  /**
   * Похожие исполнители — главный источник находок
   *
   * Яндекс отдаёт похожих в карточке исполнителя, Spotify — отдельным
   * запросом. Берём их не только у главных любимых, но и у тех, кого
   * слушали недавно: так в эфир попадают новички вроде тех, кого ещё
   * нет в библиотеке.
   */
  /**
   * Похожие исполнители — главный источник находок
   *
   * Яндекс отдаёт похожих в карточке исполнителя, Spotify — отдельным
   * запросом. Берём их не только у главных любимых, но и у тех, кого
   * слушали недавно: так в эфир попадают новички вроде тех, кого ещё
   * нет в библиотеке.
   *
   * Похожие раскрываются в два уровня. У `dekma` в списке похожих первыми
   * идут `ВУЛЬФ`, `WARYKID`, `dmtboy`, а уже у них — `SHTRIHCOD`. Один
   * уровень до такого имени не доходит.
   */
  private async similarArtists(profile: TasteProfile): Promise<SimilarSeed[]> {
    const own = new Set(profile.artists.map((a) => normalizeArtist(a.name)));
    const seen = new Set<string>();

    /** Имена по источникам: список групп, каждая — от одного исполнителя */
    const groups = async (
      list: { name: string; weight: number }[],
      perSource: number,
      fetch: (name: string) => Promise<string[]>,
    ): Promise<SimilarSeed[][]> => {
      const jobs = list.map(async (src) => {
        try {
          return await fetch(src.name);
        } catch {
          return [] as string[];
        }
      });
      const results = await Promise.all(jobs);
      return results.map((names, i) => {
        const src = list[i];
        const group: SimilarSeed[] = [];
        for (const name of names) {
          if (group.length >= perSource) break;
          const key = normalizeArtist(name);
          if (!key || seen.has(key) || own.has(key)) continue;
          seen.add(key);
          group.push({ name, weight: src.weight });
        }
        return group;
      });
    };

    /** Похожие по карточке исполнителя в Яндексе */
    const yandexFetch = async (name: string): Promise<string[]> => {
      const r = await searchCatalog(name);
      const id = r.artists[0]?.id;
      if (!id) return [];
      const page = await artistPage(id);
      return page.similar.map((a) => a.name);
    };

    // Источники: сначала те, кого слушают сейчас, потом любимые.
    // Порядок любимых каждый раз разный — иначе эфир повторял бы один и
    // тот же набор исполнителей, а обновление ничего бы не меняло.
    const recentSources = profile.recent.slice(0, 5).map((a) => ({ name: a.name, weight: a.score * 1.4 }));
    const rest = profile.artists.slice(0, 16).map((a) => ({ name: a.name, weight: a.score }));
    for (let i = rest.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [rest[i], rest[j]] = [rest[j], rest[i]];
    }
    const sources = [...recentSources, ...rest];

    const all: SimilarSeed[][] = [];
    if (yandex.account) all.push(...(await groups(sources.slice(0, 12), 3, yandexFetch)));
    if (spotify.isConnected()) {
      const spotifyFetch = async (name: string): Promise<string[]> => similarSpotifyArtists(name, 8);
      all.push(...(await groups(sources.slice(0, 6), 2, spotifyFetch)));
    }

    // Второй уровень: похожие похожих — там самые новые имена.
    // Берём по одному имени от каждого источника, иначе до дальних
    // исполнителей (например, до кластера вокруг `dekma`) очередь
    // не дойдёт.
    const flat = interleaveGroups(all);
    const second = await groups(
      // Берём по три имени от каждого источника: `SHTRIHCOD` лежит
      // именно на таком расстоянии (`dekma → WARYKID → SHTRIHCOD`)
      flat.slice(0, 36).map((s) => ({ name: s.name, weight: s.weight })),
      3,
      yandexFetch,
    );

    // По кругу: сначала по одному имени от каждого источника, потом по
    // второму. Иначе список запросов упирается в первые имена, и половина
    // похожих исполнителей до запросов просто не доходит.
    // Уровни чередуются: иначе второй уровень (там самые новые имена)
    // вообще не попадает в запросы.
    const mixed: SimilarSeed[][] = [];
    const maxGroups = Math.max(all.length, second.length);
    for (let i = 0; i < maxGroups; i++) {
      if (all[i]) mixed.push(all[i]);
      if (second[i]) mixed.push(second[i]);
    }
    return interleaveGroups(mixed);
  }


  /** Собирает кандидатов из одного сервиса */
  private async gatherSource(
    source: MixSource,
    queries: { text: string; genre?: string }[],
    push: (tracks: TasteTrack[], genre?: string) => void,
  ): Promise<void> {
    // Spotify сначала спрашивает рекомендации сервиса — они точнее поиска,
    // и делаются одним запросом сразу по нескольким исполнителям
    if (source === "spotify") {
      try {
        const artists = queries.filter((q) => !q.genre).map((q) => q.text).slice(0, 5);
        const genres = queries.filter((q) => q.genre).map((q) => q.genre!);
        const rec = await recommendSpotify(artists, genres, 30);
        push(rec.map((t) => this.toTaste(t)));
      } catch {
        /* рекомендаций может не быть — ищем обычным поиском */
      }
    }
    // Запросы внутри сервиса идут параллельно: находки появляются в списке
    // по мере ответов, а ждать приходится только самый медленный
    const jobs = queries.map((q) =>
      this.searchOne(source, q.text)
        .then((tracks) => push(tracks, q.genre))
        .catch(() => {}),
    );
    await Promise.all(jobs);
  }

  /** Поиск кандидатов в одном сервисе по одному запросу */
  private async searchOne(source: MixSource, text: string): Promise<TasteTrack[]> {
    if (source === "yandex") {
      const r = await searchCatalog(text);
      return r.tracks.slice(0, PER_QUERY).map((t) => this.toTaste(t));
    }
    if (source === "ytmusic") {
      const tracks = await searchYtMusic(text, PER_QUERY);
      return tracks.map((t) => this.toTaste(t));
    }
    if (source === "soundcloud") {
      const tracks = await searchSoundCloud(text, PER_QUERY);
      return tracks.map((t) => this.toTaste(t));
    }
    const tracks = await searchSpotify(text);
    return tracks.slice(0, PER_QUERY).map((t) => this.toTaste(t));
  }

  /** Трек сервиса в общий вид подбора */
  private toTaste(t: Track): TasteTrack {
    // Длительность и обложку терять нельзя: без длительности ядро отклоняет
    // запрос текста песни, а без обложки трек в эфире идёт пустым
    return {
      id: t.id,
      providerId: t.providerId,
      title: t.title,
      artist: t.artist,
      album: t.album,
      duration: t.duration,
      cover: t.cover,
      path: t.path,
      artistId: t.artistId,
      albumId: t.albumId,
      preview: t.preview,
    };
  }

  /** Треки эфира в обычном виде */
  get list(): Track[] {
    return this.tracks.map((t) => t.track as unknown as Track);
  }

  /** Почему трек попал в эфир */
  get reasons(): Record<string, string> {
    const out: Record<string, string> = {};
    for (const c of this.tracks) {
      if (c.reasons.length) out[trackKey(c.track.providerId, c.track.id)] = c.reasons.join(" · ");
    }
    return out;
  }
}

export const mix = new Mix();
