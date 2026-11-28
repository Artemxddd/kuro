import { invoke } from "@tauri-apps/api/core";
import type { Track } from "./types";
import { cache } from "./cache.svelte";
import { lyrics } from "./lyrics.svelte";
import { settings } from "./settings.svelte";
import { groupIntoLines, type SpokenWord } from "./align";

/** Ответ ядра: распознанный текст и слова с временем */
interface RawSpeech {
  text: string;
  words: { start: number; end: number; text: string }[];
  duration: number;
}

/**
 * «Нейронка» внутри плеера: распознавание речи через OpenAI-совместимый API.
 * Само приложение только выравнивает слова по времени строки, а настоящие
 * тайминги даёт нейросеть — так подсветка идёт точно по словам.
 */
class Speech {
  busy = $state(false);
  error = $state<string | null>(null);
  /** Готов ли ключ API */
  ready = $derived(!!settings.speechApiKey?.trim());

  /**
   * Распознаёт слова трека. Файл берётся из оффлайн-кэша (при необходимости
   * трек скачивается), результат подставляется в текущий текст песни.
   */
  async recognize(track: Track | null): Promise<boolean> {
    if (!track) {
      this.error = "Сначала включите трек";
      return false;
    }
    const key = settings.speechApiKey?.trim();
    if (!key) {
      this.error = "Укажите ключ API в настройках → «Распознавание текста»";
      return false;
    }
    this.busy = true;
    this.error = null;
    try {
      // Файл для распознавания: из кэша, иначе скачиваем
      let path = cache.pathFor(track);
      if (!path) {
        const ok = await cache.add(track);
        path = ok ? cache.pathFor(track) : null;
      }
      if (!path) {
        this.error =
          "Для этого трека нет файла: Spotify без подписки отдаёт только 30-секундное превью, а поток SoundCloud сохранить нельзя";
        return false;
      }

      const res = await invoke<RawSpeech>("transcribe_speech", {
        query: {
          path,
          apiKey: key,
          baseUrl: settings.speechBaseUrl?.trim() || "https://api.openai.com/v1",
          language: settings.speechLanguage?.trim() || null,
          prompt: [track.title, track.artist].filter(Boolean).join(" — "),
        },
      });

      const spoken: SpokenWord[] = (res.words ?? [])
        .map((w) => ({ text: w.text ?? "", start: w.start ?? 0, end: w.end ?? w.start ?? 0 }))
        .filter((w) => w.text.trim().length > 0);
      if (!spoken.length) {
        this.error = "Распознавание не нашло слов";
        return false;
      }
      if (lyrics.current?.lines?.length) {
        // Точный текст из LRC, время — из распознавания
        lyrics.applySpeech(spoken);
      } else {
        // Синхронизированного текста не было: строим строки из распознанных слов
        lyrics.setSpokenLines(
          groupIntoLines(spoken).map((l) => ({ t: l.t, text: l.text, words: l.words })),
          res.text ?? "",
        );
      }
      return true;
    } catch (e) {
      this.error = String(e).replace(/^Error:\s*/, "");
      return false;
    } finally {
      this.busy = false;
    }
  }
}

export const speech = new Speech();
