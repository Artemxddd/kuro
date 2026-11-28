import type { Track } from "./types";

/** Трек, распознанный во вставленном тексте */
export interface ParsedTrack {
  /** Две части строки: обычно название и исполнитель (порядок у разных сайтов разный) */
  a: string;
  b: string;
  query: string;
}

const DURATION = /^\d{1,2}:\d{2}(:\d{2})?$/;
const DASH = /\s+[—–-]\s+/;

// Строки интерфейса ВК, которые попадают в буфер при Ctrl+A
const JUNK = new Set(
  [
    "моя музыка", "музыка", "плейлисты", "альбомы", "исполнители", "подкасты", "рекомендации", "обзор",
    "перемешать", "перемешать все", "слушать", "слушать всё", "слушать все", "показать все", "показать всё",
    "поиск", "новости", "мессенджер", "сообщения", "друзья", "сообщества", "фотографии", "видео", "клипы",
    "игры", "мини-приложения", "маркет", "сервисы", "закладки", "файлы", "реклама", "подписки",
    "добавить", "скачать", "ещё", "еще", "моя страница", "главная", "треки", "аудиозаписи", "недавно прослушанные",
    "загруженные", "мой плейлист", "вконтакте", "vk", "войти", "регистрация", "помощь", "блог", "разработчикам",
    "о компании", "правила", "для бизнеса", "русский", "english",
  ].map((s) => s.toLowerCase()),
);

function isJunk(line: string) {
  const l = line.toLowerCase();
  return (
    JUNK.has(l) ||
    l.length > 160 ||
    /^\d+$/.test(l) ||
    /^(©|vk ©|\d+ (трек|аудио|песн))/.test(l) ||
    /^\d+\s*(трек|треков|трека|аудиозапис)/.test(l)
  );
}

function clean(s: string) {
  return s.replace(/\s+/g, " ").replace(/^[\s•·▶►]+|[\s•·]+$/g, "").trim();
}

/**
 * Достаёт треки из скопированного текста. Понимает два формата:
 * 1) «Исполнитель — Название» в одной строке (длительность в конце не мешает);
 * 2) как копирует ВК: название и исполнитель отдельными строками, затем длительность «3:45».
 */
export function parseTrackList(text: string): ParsedTrack[] {
  const lines = text.split(/\r?\n/).map(clean).filter(Boolean);
  const out: ParsedTrack[] = [];
  const seen = new Set<string>();

  const push = (a: string, b: string) => {
    a = clean(a);
    b = clean(b);
    if (!a || !b) return;
    const key = normalize(`${a} ${b}`);
    if (!key || seen.has(key)) return;
    seen.add(key);
    out.push({ a, b, query: `${b} ${a}`.slice(0, 120) });
  };

  let buffer: string[] = [];
  for (const raw of lines) {
    const line = raw.replace(/\s+\d{1,2}:\d{2}(:\d{2})?$/, "");
    if (DURATION.test(raw)) {
      // Длительность закрывает трек: берём две последние строки перед ней
      const parts = buffer.filter((l) => !isJunk(l));
      if (parts.length >= 2) push(parts[parts.length - 2], parts[parts.length - 1]);
      else if (parts.length === 1 && DASH.test(parts[0])) {
        const [artist, ...rest] = parts[0].split(DASH);
        push(rest.join(" — "), artist);
      }
      buffer = [];
      continue;
    }
    if (isJunk(line)) continue;
    if (DASH.test(line) && line.length < 140) {
      const [artist, ...rest] = line.split(DASH);
      push(rest.join(" — "), artist);
      buffer = [];
      continue;
    }
    buffer.push(line);
    if (buffer.length > 4) buffer.shift();
  }
  return out;
}

/** Приводит строку к виду для сравнения: без регистра, «ё», скобок с feat/remastered и знаков */
export function normalize(s: string) {
  return s
    .toLowerCase()
    .replace(/ё/g, "е")
    .replace(/\((feat|ft|prod|remaster|remastered|explicit|original mix)[^)]*\)/g, " ")
    .replace(/\[[^\]]*\]/g, " ")
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();
}

function tokens(s: string) {
  return normalize(s).split(" ").filter((t) => t.length > 0);
}

/** Насколько найденный трек похож на искомый: 0..1 */
export function similarity(p: ParsedTrack, t: Track) {
  const want = tokens(`${p.a} ${p.b}`);
  if (!want.length) return 0;
  const have = new Set(tokens(`${t.artist} ${t.title}`));
  const hit = want.filter((w) => have.has(w)).length;
  const recall = hit / want.length;
  const precision = have.size ? hit / have.size : 0;
  return recall * 0.7 + precision * 0.3;
}

export type MatchStatus = "found" | "maybe" | "missing";

export function statusOf(score: number): MatchStatus {
  return score >= 0.75 ? "found" : score >= 0.45 ? "maybe" : "missing";
}
