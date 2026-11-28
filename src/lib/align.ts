/**
 * Пословесная разметка текста песни.
 *
 * Здесь нет зависимостей от интерфейса — только чистые функции, их удобно
 * проверять обычным node-тестом. Логика простая:
 *
 *  1. Разбиваем строку на слова и гадаем время каждого слова по длине строки
 *     (пропорционально) — это «выравниватель внутри приложения».
 *  2. Если есть результат распознавания речи (слова с настоящим временем),
 *     сопоставляем его со словами текста и берём время уже из распознавания.
 *     Текст остаётся точным (из LRC), а время — настоящим.
 */

/** Слово с моментом начала (в секундах от начала трека) */
export interface TimedWord {
  text: string;
  t: number;
}

/** Строка текста песни с меткой времени */
export interface LyricLine {
  t: number;
  text: string;
  /** Слова с временем: есть у enhanced LRC, иначе вычисляются пропорционально */
  words?: TimedWord[];
  /** Тайминги слов взяты из распознавания речи, а не посчитаны */
  spoken?: boolean;
}

/** Слово с началом и концом — так отдаёт распознавание речи */
export interface SpokenWord {
  text: string;
  start: number;
  end: number;
}

/** Метка времени строки: [01:23.45] */
const LINE_TAG = /\[(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?\]/g;
/** Метка слова (enhanced LRC): <01:23.45> */
const WORD_TAG = /<(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?>/g;

function toSeconds(m: RegExpMatchArray): number {
  const frac = m[3] ? parseInt(m[3], 10) / Math.pow(10, m[3].length) : 0;
  return parseInt(m[1], 10) * 60 + parseInt(m[2], 10) + frac;
}

/** Слова строки с их метками времени (enhanced LRC) */
function parseWordTags(body: string, offset: number): TimedWord[] {
  const marks = [...body.matchAll(WORD_TAG)];
  if (!marks.length) return [];
  const out: TimedWord[] = [];
  for (let i = 0; i < marks.length; i++) {
    const from = marks[i].index + marks[i][0].length;
    const to = i + 1 < marks.length ? marks[i + 1].index : body.length;
    const text = body.slice(from, to);
    if (!text.trim()) continue;
    out.push({ t: toSeconds(marks[i]) + offset, text });
  }
  return out;
}

/**
 * Разбирает LRC: «[01:23.45]строка», несколько меток на строку, [offset:±мс].
 * Если в строке есть метки слов «<01:23.45>», они сохраняются: так текст
 * подсвечивается по словам, а не по строкам.
 */
export function parseLrc(text: string): LyricLine[] {
  const out: LyricLine[] = [];
  let offset = 0;
  for (const raw of text.split(/\r?\n/)) {
    const off = raw.match(/^\[offset:\s*([+-]?\d+)\]/i);
    if (off) {
      offset = parseInt(off[1], 10) / 1000;
      continue;
    }
    const tags = [...raw.matchAll(LINE_TAG)];
    if (!tags.length) continue;
    const body = raw.replace(/\[[^\]]*\]/g, "");
    const marked = parseWordTags(body, offset);
    const lineText = marked.length ? marked.map((w) => w.text).join("").trim() : body.trim();
    const base = toSeconds(tags[0]) + offset;
    tags.forEach((tag) => {
      const t = toSeconds(tag) + offset;
      // у строки может быть несколько меток времени — сдвигаем слова соответственно
      const shift = t - base;
      out.push({
        t,
        text: lineText,
        words: marked.length ? marked.map((w) => ({ text: w.text, t: w.t + shift })) : undefined,
      });
    });
  }
  return out.sort((a, b) => a.t - b.t);
}

/**
 * Добавляет словам времена там, где их нет: пропорционально длине строки.
 * Между соседними строками время делится по числу букв.
 */
export function alignLines(lines: LyricLine[]): LyricLine[] {
  return lines.map((l, i) => {
    if (l.words?.length) return l;
    const words = splitWords(l.text);
    if (words.length < 2) return l;
    const next = lines[i + 1];
    const end = next ? next.t : l.t + 6;
    const dur = Math.max(0.6, Math.min(end - l.t, 14));
    return { ...l, words: spreadWords(words, l.t, dur) };
  });
}

/** Разбивает строку на слова, сохраняя пробелы между ними */
export function splitWords(text: string): string[] {
  const out = text.match(/\S+\s*/g);
  return out ?? [];
}

/** Приводит слово к сравнимому виду: без регистра и знаков препинания */
export function normalizeWord(w: string): string {
  return w
    .toLowerCase()
    .replace(/[^\p{L}\p{N}']/gu, "")
    .trim();
}

/** Насколько похожи два слова: 1 — совпали, 0 — совсем разные */
export function similarity(a: string, b: string): number {
  if (!a || !b) return a === b ? 1 : 0;
  if (a === b) return 1;
  if (a.startsWith(b) || b.startsWith(a)) return 0.85;
  let i = 0;
  while (i < a.length && i < b.length && a[i] === b[i]) i++;
  if (i === 0) return 0;
  return i / Math.max(a.length, b.length);
}

/**
 * Распределяет слова строки по времени: каждое слово занимает часть промежутка
 * пропорционально своей длине. Так подсветка идёт плавно, слово за словом.
 */
export function spreadWords(
  words: string[],
  start: number,
  duration: number,
): TimedWord[] {
  if (!words.length) return [];
  const total = words.reduce((s, w) => s + Math.max(1, w.trim().length), 0);
  const out: TimedWord[] = [];
  let acc = 0;
  for (const w of words) {
    const len = Math.max(1, w.trim().length);
    out.push({ text: w, t: start + (acc / total) * duration });
    acc += len;
  }
  return out;
}

/**
 * Сопоставляет слова текста со словами распознавания речи и возвращает
 * начало каждого слова текста. Возвращает массив той же длины, что и words;
 * на месте unaligned-words стоит null (время придётся угадать).
 */
export function matchSpeech(
  words: string[],
  speech: SpokenWord[],
): (number | null)[] {
  const n = words.length;
  const m = speech.length;
  const res: (number | null)[] = new Array(n).fill(null);
  if (!n || !m) return res;

  const a = words.map(normalizeWord);
  const b = speech.map((w) => normalizeWord(w.text));
  const GAP = -0.7;

  // Динамика: dp[i][j] — лучший балл для первых i слов текста и j слов речи
  const dp: number[][] = Array.from({ length: n + 1 }, () => new Array(m + 1).fill(0));
  const back: number[][] = Array.from({ length: n + 1 }, () => new Array(m + 1).fill(0));
  for (let i = 1; i <= n; i++) {
    dp[i][0] = dp[i - 1][0] + GAP;
    back[i][0] = 1; // пропуск слова текста
  }
  for (let j = 1; j <= m; j++) {
    dp[0][j] = dp[0][j - 1] + GAP;
    back[0][j] = 2; // лишнее слово речи
  }
  for (let i = 1; i <= n; i++) {
    for (let j = 1; j <= m; j++) {
      const s = 2 * similarity(a[i - 1], b[j - 1]) - 1;
      const diag = dp[i - 1][j - 1] + s;
      const up = dp[i - 1][j] + GAP;
      const left = dp[i][j - 1] + GAP;
      const best = Math.max(diag, up, left);
      dp[i][j] = best;
      back[i][j] = best === diag ? 0 : best === up ? 1 : 2;
    }
  }

  // Обратный ход: восстанавливаем пары «слово текста → слово речи»
  let i = n;
  let j = m;
  while (i > 0 && j > 0) {
    const dir = back[i][j];
    if (dir === 0) {
      res[i - 1] = speech[j - 1].start;
      i--;
      j--;
    } else if (dir === 1) {
      i--;
    } else {
      j--;
    }
  }

  return res;
}

/**
 * Заполняет пропуски во времени: между известными метками — ровно,
 * до первой известной — с начала строки, после последней — с её конца.
 */
export function fillGaps(times: (number | null)[], start: number, end: number): number[] {
  const n = times.length;
  const out = new Array(n).fill(0);
  let first = -1;
  for (let i = 0; i < n; i++) {
    if (times[i] != null) {
      first = i;
      break;
    }
  }
  if (first < 0) return spreadTimes(times.length, start, end);

  for (let i = 0; i < first; i++) out[i] = start;
  let prevIdx = first;
  out[first] = times[first]!;
  for (let i = first + 1; i < n; i++) {
    if (times[i] != null) {
      const step = (times[i]! - times[prevIdx]!) / (i - prevIdx);
      for (let k = prevIdx + 1; k < i; k++) out[k] = out[prevIdx] + step * (k - prevIdx);
      out[i] = times[i]!;
      prevIdx = i;
    }
  }
  const last = times[prevIdx]!;
  const step = Math.max(0.01, (end - last) / Math.max(1, n - 1 - prevIdx));
  for (let k = prevIdx + 1; k < n; k++) out[k] = last + step * (k - prevIdx);
  return out;
}

/** Равномерное распределение без опорных точек */
function spreadTimes(n: number, start: number, end: number): number[] {
  const out = new Array(n).fill(0);
  const step = n > 1 ? (end - start) / (n - 1) : 0;
  for (let i = 0; i < n; i++) out[i] = start + step * i;
  return out;
}

/**
 * Группирует слова распознавания в строки: новая строка начинается после
 * паузы в речи (по умолчанию 1.1 с) или когда строка становится слишком длинной.
 */
export function groupIntoLines(
  speech: SpokenWord[],
  gap = 1.1,
  maxWords = 14,
): { t: number; text: string; words: TimedWord[] }[] {
  const lines: { t: number; text: string; words: TimedWord[] }[] = [];
  let cur: SpokenWord[] = [];
  const flush = () => {
    if (!cur.length) return;
    const words = cur.map((w) => ({ text: w.text, t: w.start }));
    lines.push({ t: cur[0].start, text: cur.map((w) => w.text.trim()).join(" ").trim(), words });
    cur = [];
  };
  for (const w of speech) {
    const prev = cur[cur.length - 1];
    if (prev && (w.start - prev.end > gap || cur.length >= maxWords)) flush();
    cur.push(w);
  }
  flush();
  return lines;
}
