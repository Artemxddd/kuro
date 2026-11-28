<script lang="ts">
  import { settings, saveSettings } from "../lib/settings.svelte";
  import { player } from "../lib/player.svelte";
  import { speech } from "../lib/speech.svelte";
  import Icon from "./Icon.svelte";

  const s = settings;

  $effect(() => {
    // Любое изменение сразу уходит в настройки
    s.speechApiKey;
    s.speechBaseUrl;
    s.speechLanguage;
    saveSettings();
  });

  async function check() {
    await speech.recognize(player.current);
  }
</script>

<section class="block">
  <div class="head">
    <h3><Icon name="sparkles" size={16} /> Распознавание текста</h3>
    {#if speech.ready}<span class="ok">ключ задан</span>{/if}
  </div>
  <p class="muted">
    Плеер умеет сам размечать слова по времени — этого хватает для большинства песен. Но если в
    тексте нет меток времени или они неточные, слова можно распознать нейросетью: приложение отправит
    трек в сервис распознавания речи и подсветит текст слово за словом.
  </p>

  <label class="field-row">
    <span>Ключ API</span>
    <input
      class="field"
      type="password"
      placeholder="sk-…"
      value={s.speechApiKey}
      oninput={(e) => (s.speechApiKey = e.currentTarget.value)} />
  </label>
  <small class="muted">
    Подойдёт любой OpenAI-совместимый сервис (OpenAI, Groq, Together, LM Studio). Ключ хранится
    только у вас на компьютере и никуда не передаётся, кроме самого сервиса распознавания.
  </small>

  <label class="field-row">
    <span>Адрес сервиса</span>
    <input
      class="field"
      type="text"
      placeholder="https://api.openai.com/v1"
      value={s.speechBaseUrl}
      oninput={(e) => (s.speechBaseUrl = e.currentTarget.value)} />
  </label>

  <label class="field-row">
    <span>Язык</span>
    <input
      class="field"
      type="text"
      placeholder="определять автоматически"
      value={s.speechLanguage}
      oninput={(e) => (s.speechLanguage = e.currentTarget.value)} />
  </label>

  <div class="row">
    <button class="btn primary" disabled={!speech.ready || speech.busy || !player.current} onclick={check}>
      <Icon name="sparkles" size={14} />
      {speech.busy ? "Распознаю…" : "Распознать текущий трек"}
    </button>
    {#if speech.error}<span class="err">{speech.error}</span>{/if}
  </div>
  <small class="muted">
    Файл трека берётся из офлайн-кэша: если его там нет, трек скачается. Spotify без подписки
    отдаёт только 30-секундное превью, а поток SoundCloud сохранить нельзя — для таких треков
    распознавание не сработает.
  </small>
</section>

<style>
  .block {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 20px 22px;
    border-radius: calc(var(--radius) + 2px);
    background: var(--panel);
    border: 1px solid var(--line);
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  h3 {
    margin: 0;
    font-family: var(--font-head);
    font-size: 15px;
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .ok {
    font-size: 11.5px;
    color: var(--accent);
    padding: 2px 9px;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
  }
  p {
    margin: 0;
    line-height: 1.6;
    font-size: 13px;
  }
  small {
    font-size: 11.5px;
    line-height: 1.5;
  }
  .field-row {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12.5px;
    color: var(--muted);
  }
  .field {
    width: 100%;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .err {
    color: var(--danger);
    font-size: 12.5px;
  }
</style>
