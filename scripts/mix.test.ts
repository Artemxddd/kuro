/**
 * Проверки ядра «Моего эфира»: node scripts/mix.test.ts
 *
 * Здесь чистые функции подбора — их можно проверять без сети и без плеера.
 */
import {
  artistMatches,
  artistNames,
  buildProfile,
  genreMatches,
  interleave,
  knownArtists,
  knownKeys,
  knownSongKeys,
  normalizeArtist,
  normalizeTitle,
  pickMix,
  planSeeds,
  recentKeys,
  scoreCandidate,
  selectMix,
  songKey,
  trackGenres,
  type HistoryEntry,
  type MixCandidate,
  type Seed,
  type TasteTrack,
} from "../src/lib/mix.ts";

let failed = 0;

function check(name: string, condition: boolean) {
  if (condition) {
    console.log(`  ok   ${name}`);
  } else {
    failed++;
    console.log(`  FAIL ${name}`);
  }
}

const track = (id: string, artist: string, providerId = "ytmusic"): TasteTrack => ({
  id,
  providerId,
  title: `Трек ${id}`,
  artist,
  album: "Альбом",
});

const now = Date.UTC(2026, 0, 20);
const DAY = 24 * 60 * 60 * 1000;

console.log("Проверка «Моего эфира»");

// Имя исполнителя приводится к сравнимому виду
{
  check("имя без регистра", normalizeArtist("Miyagi") === "miyagi");
  check("берётся первый исполнитель", normalizeArtist("A, B") === "a");
  check("убирается feat", normalizeArtist("A feat. B") === "a");
  check("убирается скобка", normalizeArtist("A (Live)") === "a");
  check("список исполнителей", artistNames({ artist: "A, B feat. C" }).length === 2);
}

// Мягкое сравнение исполнителей: разные каталоги пишут имена по-разному
{
  check("точное совпадение", artistMatches("Miyagi", "miyagi"));
  check("разный регистр", artistMatches("CUPSIZE", "cupsize"));
  check("совпадение по подстроке", artistMatches("NLE Exploited", "NLE"));
  check("совпадение по слову", artistMatches("Miyagi & Andy Panda", "Miyagi"));
  check("чужие не совпадают", !artistMatches("Зоха", "Miyagi"));
  check("пустое имя не совпадает", !artistMatches("", "Miyagi"));
}

// Профиль: лайк весит больше библиотеки, недавнее — больше давнего
{
  const liked = track("l1", "Любимый");
  const lib = track("b1", "Просто В библиотеке");
  const profile = buildProfile({
    library: [lib],
    liked: [liked],
    history: [
      { providerId: "ytmusic", id: "r1", title: "", artist: "Свежий", album: "", at: now - 2 * DAY },
      { providerId: "ytmusic", id: "o1", title: "", artist: "Давний", album: "", at: now - 90 * DAY },
    ],
    now,
  });
  const score = (name: string) => profile.artists.find((a) => a.name === name)?.score ?? 0;
  check("лайк весит больше библиотеки", score("любимый") > score("просто в библиотеке"));
  check("недавнее весит больше давнего", score("свежий") > score("давний"));
  check("в профиле есть все исполнители", profile.artists.length === 4);
  check("профиль не пустой", !profile.empty);
  check("у лайка есть источник", profile.artists.find((a) => a.name === "любимый")?.from.includes("liked"));
}

// Пустой профиль: без сигналов подбор невозможен
{
  const profile = buildProfile({ library: [], liked: [], history: [], now });
  check("пустой профиль помечается", profile.empty);
  check("в пустом профиле нет исполнителей", profile.artists.length === 0);
}

// Опоры подбора: режимы «похожие», «любимые» и «по жанру»
{
  const profile = buildProfile({
    library: [],
    liked: [track("l1", "Любимый"), track("l2", "Второй")],
    history: [],
    genres: { "любимый": ["Рэп"] },
    now,
  });
  const fav = planSeeds(profile, "favorites");
  const source = profile.artists[0];
  const sim = planSeeds(profile, "similar", [{ name: "Похожий", weight: source.score }]);
  const gen = planSeeds(profile, "genre");
  check("в режиме любимых только свои исполнители", fav.every((s) => s.origin === "favorite"));
  check("в режиме похожих есть похожие", sim.some((s) => s.origin === "similar"));
  check("похожий не дублирует любимого", !sim.some((s) => s.origin === "similar" && normalizeArtist(s.name) === "любимый"));
  check("в режиме жанра опоры — жанры", gen.length > 0 && gen.every((s) => s.origin === "genre"));
  check(
    "у похожего исполнителя вес меньше, чем у источника",
    (sim.find((s) => s.origin === "similar")?.weight ?? 99) < source.score,
  );
}

// Количество треков одного исполнителя не должно забивать остальных
{
  const many = Array.from({ length: 50 }, (_, i) => track(`m${i}`, "Забивщик"));
  const few = Array.from({ length: 3 }, (_, i) => track(`f${i}`, "Скромный"));
  const profile = buildProfile({ library: [], liked: [...many, ...few], history: [], now });
  const score = (name: string) => profile.artists.find((a) => a.name === name)?.score ?? 0;
  check("забивщик всё же выше", score("забивщик") > score("скромный"));
  check("но не в пятьдесят раз", score("забивщик") < score("скромный") * 4);
}

// Лайк и библиотека не считаются дважды, если это один и тот же трек
{
  const one = track("x", "Один");
  const profile = buildProfile({ library: [one], liked: [one], history: [], now });
  const score = profile.artists.find((a) => a.name === "один")?.score ?? 0;
  const onlyLiked = buildProfile({ library: [], liked: [one], history: [], now });
  const scoreLiked = onlyLiked.artists.find((a) => a.name === "один")?.score ?? 0;
  check("один трек не посчитан дважды", score === scoreLiked);
}

// Свежее прослушивание поднимает исполнителя над тем, что слушали давно
{
  const profile = buildProfile({
    library: [],
    liked: [],
    history: [
      { providerId: "ytmusic", id: "r", title: "", artist: "Свежий", album: "", at: now - 2 * 60 * 1000 },
      { providerId: "ytmusic", id: "o", title: "", artist: "Давний", album: "", at: now - 60 * DAY },
    ],
    now,
  });
  const score = (name: string) => profile.artists.find((a) => a.name === name)?.score ?? 0;
  check("свежий выше давнего", score("свежий") > score("давний"));
  check("свежий попал в список недавних", profile.recent.some((a) => a.name === "свежий"));
  check("давний в список недавних не попал", !profile.recent.some((a) => a.name === "давний"));
  check("у свежего есть метка свежести", profile.artists.find((a) => a.name === "свежий")?.from.includes("fresh"));
}

// Ключ песни: один трек из разных сервисов узнаётся как одна песня
{
  const a = { artist: "CUPSIZE", title: "ЗППП" };
  const b = { artist: "Cupsize", title: "ЗППП (Remix)" };
  check("регистр и приписки не мешают", songKey(a) === songKey(b));
  check("название нормализуется", normalizeTitle("ЗППП (Remix)") === "зппп");
  const keys = knownSongKeys([{ ...track("1", "CUPSIZE"), title: "ЗППП" }]);
  check("ключ песни собирается", keys.has(songKey(a)));
  check("исполнители библиотеки собираются", knownArtists([track("1", "CUPSIZE, Другой")]).has("cupsize"));
}

// Отсев знакомого: та же песня уходит в запас, а новый исполнитель получает фору
{
  const mk = (id: string, artist: string, score: number): MixCandidate => ({
    track: { ...track(id, artist) } as unknown as MixCandidate["track"],
    score,
    reasons: [],
  });
  const candidates = [mk("1", "Знакомый", 10), mk("2", "Новичок", 10)];
  const out = selectMix(candidates, {
    knownArtists: new Set(["знакомый"]),
    knownSongs: new Set([songKey({ artist: "Знакомый", title: "Трек 1" })]),
    minFinds: 1,
  });
  check("та же песня из другого сервиса не попала в эфир", !out.some((c) => c.track.artist === "Знакомый"));
  check("новый исполнитель остался", out.some((c) => c.track.artist === "Новичок"));
  check("у находки есть причина", out.find((c) => c.track.artist === "Новичок")?.reasons.includes("новый исполнитель"));
}

// Знакомый исполнитель уходит в конец, но не исчезает совсем
{
  const mk = (id: string, artist: string): MixCandidate => ({
    track: { ...track(id, artist) } as unknown as MixCandidate["track"],
    score: 10,
    reasons: [],
  });
  const out = selectMix([mk("1", "Знакомый"), mk("2", "Новичок")], {
    knownArtists: new Set(["знакомый"]),
    knownSongs: new Set<string>(),
    minFinds: 1,
  });
  const known = out.find((c) => c.track.artist === "Знакомый");
  const fresh = out.find((c) => c.track.artist === "Новичок");
  check("знакомый остался в списке", !!known);
  check("но вес у него меньше", (known?.score ?? 0) < (fresh?.score ?? 0));
}

// Находок мало — эфир добирается уже знакомым, чтобы не был пустым
{
  const mk = (id: string, artist: string): MixCandidate => ({
    track: { ...track(id, artist) } as unknown as MixCandidate["track"],
    score: 10,
    reasons: [],
  });
  const out = selectMix([mk("1", "Новичок"), mk("2", "Знакомый")], {
    knownArtists: new Set(["знакомый"]),
    knownSongs: new Set([songKey({ artist: "Знакомый", title: "Трек 2" })]),
    minFinds: 12,
  });
  check("знакомый добран", out.some((c) => c.track.artist === "Знакомый"));
  check("находка осталась", out.some((c) => c.track.artist === "Новичок"));
  check("длина списка не упала", out.length === 2);
}

// Оценка кандидата и объяснение выбора
{
  const seeds: Seed[] = [{ name: "любимый", weight: 3, origin: "favorite" }];
  const hit = scoreCandidate(track("c1", "Любимый"), seeds);
  const miss = scoreCandidate(track("c2", "Чужой"), seeds);
  check("свой исполнитель набирает больше", hit.score > miss.score);
  check("у совпадения есть объяснение", hit.reasons.includes("любимый исполнитель"));
  check("чужой исполнитель не набирает очков", miss.score === 0);
}

// Похожий исполнитель объясняется отдельно
{
  const seeds: Seed[] = [{ name: "похожий", weight: 3, origin: "similar" }];
  const c = scoreCandidate(track("c1", "Похожий"), seeds);
  check("причина похожего исполнителя", c.reasons.includes("похожий исполнитель"));
}

// Вес опор нормируется: разница в весе не забивает остальное
{
  const seeds: Seed[] = [
    { name: "первый", weight: 100, origin: "favorite" },
    { name: "второй", weight: 1, origin: "favorite" },
  ];
  const strong = scoreCandidate(track("c1", "Первый"), seeds);
  const weak = scoreCandidate(track("c2", "Второй"), seeds);
  check("сильная опора даёт 1", Math.abs(strong.score - 1) < 0.001);
  check("слабая опора не обнуляется", weak.score > 0 && weak.score < 0.1);
}

// Жанр подсказывает похожие треки
{
  const seeds: Seed[] = [{ name: "рэп", weight: 3, origin: "genre" }];
  const same = scoreCandidate(track("c1", "Похожий"), seeds, { genres: { "похожий": ["РЭП"] } });
  const other = scoreCandidate(track("c2", "Другой"), seeds, { genres: { "другой": ["Классика"] } });
  check("похожий жанр повышает оценку", same.score > other.score);
  check("в объяснении есть жанр", same.reasons.includes("по любимому жанру"));
  check("чужой жанр не набирает очков", other.score === 0);
}

// Жанр самого трека тоже считается
{
  const t: TasteTrack = { ...track("c1", "Кто-то"), genre: "РЭП" };
  check("жанр трека виден", trackGenres(t).includes("рэп"));
  check("жанр трека совпал", genreMatches(t, "рэп"));
  check("чужой жанр не совпал", !genreMatches(t, "классика"));
}

// Отбор: один исполнитель не занимает весь эфир
{
  const mk = (id: string, artist: string): MixCandidate => ({
    track: { ...track(id, artist) } as unknown as MixCandidate["track"],
    score: 10,
    reasons: [],
  });
  const candidates = [mk("a1", "Один"), mk("a2", "Один"), mk("a3", "Один"), mk("b1", "Другой"), mk("b2", "Третий")];
  const picked = pickMix(candidates, { limit: 4, maxPerArtist: 2 });
  const one = picked.filter((p) => p.track.artist === "Один").length;
  check("исполнитель ограничен двумя треками", one <= 2);
  check("выбран нужный объём", picked.length === 4);
}

// Отбор по умолчанию: по одному треку от исполнителя, пока есть другие
{
  const mk = (id: string, artist: string): MixCandidate => ({
    track: { ...track(id, artist) } as unknown as MixCandidate["track"],
    score: 10,
    reasons: [],
  });
  const picked = pickMix([mk("a1", "Один"), mk("a2", "Один"), mk("b1", "Другой"), mk("c1", "Третий")], {
    limit: 10,
  });
  check("по умолчанию один трек от исполнителя", picked.filter((p) => p.track.artist === "Один").length === 1);
  check("остальные исполнители попали в подборку", picked.length === 3);
}

// Если других исполнителей нет — отбор строгий, добрать можно отдельным проходом
{
  const mk = (id: string, artist: string): MixCandidate => ({
    track: { ...track(id, artist) } as unknown as MixCandidate["track"],
    score: 10,
    reasons: [],
  });
  const picked = pickMix([mk("a1", "Один"), mk("a2", "Один")], { limit: 10 });
  check("строгий отбор берёт по одному треку", picked.length === 1);
  const relaxed = pickMix([mk("a1", "Один"), mk("a2", "Один")], { limit: 10, maxPerArtist: 2 });
  check("мягкий отбор добирает вторым треком", relaxed.length === 2);
}

// Отбор: треки из библиотеки и недавно услышанные не повторяются
{
  const mk = (id: string, artist: string): MixCandidate => ({
    track: { ...track(id, artist) } as unknown as MixCandidate["track"],
    score: 5,
    reasons: [],
  });
  const candidates = [mk("a1", "А"), mk("b1", "Б")];
  const exclude = knownKeys([track("a1", "А")]);
  const picked = pickMix(candidates, { limit: 10, exclude });
  check("трек из библиотеки не предлагается", picked.every((p) => p.track.id !== "a1"));
  check("другой трек остаётся", picked.some((p) => p.track.id === "b1"));
}

// Чередование: исполнители не идут подряд
{
  const mk = (id: string, artist: string, score: number): MixCandidate => ({
    track: { ...track(id, artist) } as unknown as MixCandidate["track"],
    score,
    reasons: [],
  });
  const picked = interleave(
    [mk("a1", "Первый", 10), mk("a2", "Первый", 9), mk("b1", "Второй", 8), mk("c1", "Третий", 7)],
    4,
  );
  const names = picked.map((p) => p.track.artist);
  check("исполнители чередуются", names[0] !== names[1] && names[1] !== names[2]);
  check("все треки на месте", picked.length === 4);
}

// Недавние прослушивания не считаются находкой
{
  const history: HistoryEntry[] = [
    { providerId: "ytmusic", id: "x", title: "", artist: "", album: "", at: now - DAY },
    { providerId: "ytmusic", id: "y", title: "", artist: "", album: "", at: now - 30 * DAY },
  ];
  const keys = recentKeys(history, 7 * DAY, now);
  check("свежее прослушивание в списке", keys.has("ytmusic:x"));
  check("давнее прослушивание не в списке", !keys.has("ytmusic:y"));
}

// Пустой отбор не ломает подборку
{
  check("без кандидатов отбор пуст", pickMix([], { limit: 10 }).length === 0);
  check("без опор оценка нулевая", scoreCandidate(track("c1", "Кто-то"), []).score === 0);
}

console.log("");
if (failed) {
  console.log(`Провалено проверок: ${failed}`);
  process.exit(1);
}
console.log("Все проверки пройдены");
