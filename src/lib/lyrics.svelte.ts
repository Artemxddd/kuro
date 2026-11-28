import { invoke } from "@tauri-apps/api/core";
import type { Track } from "./types";
import {
  alignLines,
  fillGaps,
  matchSpeech,
  parseLrc,
  splitWords,
  type LyricLine,
  type SpokenWord,
  type TimedWord,
} from "./align";

export type { LyricLine, TimedWord } from "./align";

export interface LyricWord extends TimedWord {
  text: string;
  t: number;
}

interface RawLyrics {
  synced: string | null;
  plain: string | null;
  source: string;
  tried: string[];
}

/** Какой источник текста запросить: "auto" — все по очереди */
export type LyricsSource = "auto" | "genius" | "lrclib" | "ovh" | "local";

export interface TrackLyrics {
  lines: LyricLine[] | null;
  plain: string | null;
  source: string;
  /** Какие источники проверили — показывается, если текст не нашёлся */
  tried: string[];
}

/** Убирает метки времени, оставляя сам текст песни */
function lrcToPlain(lines: LyricLine[]): string {
  return lines
    .map((l) => l.text)
    .join("\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}

const key = (t: Track) => `${t.providerId}:${t.id}`;

class Lyrics {
  current = $state<TrackLyrics | null>(null);
  loading = $state(false);
  error = $state<string | null>(null);
  /** Источник, который выбрал пользователь (null — автоматический выбор) */
  source = $state<LyricsSource>("auto");
  private forKey = "";
  private cache = new Map<string, TrackLyrics>();

  /** Список источников, которые умеет приложение */
  readonly sources: { id: LyricsSource; name: string; hint: string }[] = [
    { id: "auto", name: "Авто", hint: "Перебираем все источники по очереди" },
    { id: "genius", name: "Genius", hint: "Только Genius" },
    { id: "lrclib", name: "LRCLIB", hint: "Открытая база с метками времени" },
    { id: "ovh", name: "Lyrics.ovh", hint: "Архив обычных текстов" },
    { id: "local", name: "Файл", hint: "Файл .lrc или теги рядом с песней" },
  ];

  async load(track: Track | null, force = false, source?: LyricsSource) {
    if (!track) {
      this.current = null;
      this.forKey = "";
      this.currentTrack = null;
      return;
    }
    this.currentTrack = track;
    const want = source ?? this.source;
    const k = `${key(track)}|${want}`;
    if (!force && k === this.forKey) return;
    this.forKey = k;
    this.error = null;
    if (!force && this.cache.has(k)) {
      this.current = this.cache.get(k)!;
      return;
    }
    this.current = null;
    this.loading = true;
    try {
      const r = await invoke<RawLyrics>("get_lyrics", {
        query: {
          providerId: track.providerId,
          id: track.id,
          path: track.path ?? null,
          title: track.title,
          artist: track.artist,
          album: track.album,
          duration: track.duration,
          source: want === "auto" ? null : want,
        },
      });
      // Синхронизированный текст разбираем в строки; если строк не вышло — берём обычный текст
      const raw = r.synced ? parseLrc(r.synced) : [];
      const lines = raw.length ? alignLines(raw) : [];
      const plain = r.plain ?? (lines.length ? lrcToPlain(lines) : null);
      const data: TrackLyrics = {
        lines: lines.length ? lines : null,
        plain,
        source: r.source ?? "",
        tried: r.tried ?? [],
      };
      this.cache.set(k, data);
      if (this.forKey === k) this.current = data;
    } catch (e) {
      if (this.forKey === k) this.error = String(e);
    } finally {
      if (this.forKey === k) this.loading = false;
    }
  }

  /** Перезагрузить текст текущего трека из выбранного источника */
  async reload(track: Track | null = null) {
    const t = track ?? this.currentTrack;
    this.cache.clear();
    await this.load(t, true);
  }

  /** Трек, для которого загружен текст (нужен для кнопки «Обновить») */
  currentTrack = $state<Track | null>(null);

  /** Номер строки, которая звучит в момент `pos` (−1 до первой строки) */
  indexAt(pos: number): number {
    const lines = this.current?.lines;
    if (!lines) return -1;
    let lo = 0;
    let hi = lines.length - 1;
    let ans = -1;
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      if (lines[mid].t <= pos + 0.15) {
        ans = mid;
        lo = mid + 1;
      } else hi = mid - 1;
    }
    return ans;
  }

  lineAt(pos: number): string {
    const i = this.indexAt(pos);
    return i >= 0 ? (this.current?.lines?.[i]?.text ?? "") : "";
  }

  /**
   * Подставляет настоящие тайминги слов из распознавания речи.
   * Текст остаётся точным (из LRC), время берётся из распознавания.
   */
  applySpeech(speech: SpokenWord[]) {
    const data = this.current;
    if (!data?.lines?.length || !speech.length) return;
    const lines = data.lines.map((line, i) => {
      const next = data.lines![i + 1];
      const end = next ? next.t : line.t + 6;
      const words = line.words?.length ? line.words : splitWords(line.text).map((text) => ({ text, t: line.t }));
      if (!words.length) return line;
      const matched = matchSpeech(
        words.map((w) => w.text),
        speech,
      );
      const times = fillGaps(matched, line.t, end);
      return {
        ...line,
        words: words.map((w, k) => ({ text: w.text, t: times[k] })),
        spoken: true,
      };
    });
    this.current = { ...data, lines };
  }

  /** Строки из одних слов распознавания — когда синхронизированного текста не было */
  setSpokenLines(lines: LyricLine[], text: string) {
    this.current = {
      lines,
      plain: text || lines.map((l) => l.text).join("\n"),
      source: "Распознавание речи",
      tried: ["Распознавание речи"],
    };
  }
}

export const lyrics = new Lyrics();
