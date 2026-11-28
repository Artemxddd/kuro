<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import logo from "../assets/logo.png";

  interface AppInfo {
    name: string;
    version: string;
    tagline: string;
  }
  interface YtTools {
    ytdlp: boolean;
  }

  let info = $state<AppInfo | null>(null);
  let tools = $state<YtTools | null>(null);

  $effect(() => {
    invoke<AppInfo>("app_info")
      .then((i) => (info = i))
      .catch(() => {});
    invoke<YtTools>("yt_tools")
      .then((t) => (tools = t))
      .catch(() => {});
  });

  const services = [
    { name: "Файлы на компьютере", note: "MP3, FLAC, OGG, M4A, WAV из выбранных папок" },
    { name: "Яндекс Музыка", note: "«Мне нравится» и плейлисты аккаунта" },
    { name: "SoundCloud", note: "Каталог и воспроизведение без подписки" },
    { name: "YouTube Music", note: "Каталог и полные треки без подписки" },
    { name: "Spotify", note: "«Моя музыка» и плейлисты; без подписки — отрывки по 30 секунд" },
  ];
</script>

<section class="block">
  <h3>О программе</h3>
  <div class="about">
    <div class="logo"><img src={logo} alt="KURO" /></div>
    <div class="who">
      <b>{info?.name ?? "KURO"}</b>
      <small class="muted">{info?.tagline ?? "Плеер для музыки с компьютера и из сервисов"}</small>
      <small class="muted">Версия {info?.version ?? "—"}</small>
    </div>
  </div>

  <h3>Что умеет</h3>
  <ul class="list">
    <li>Музыка с компьютера и из сервисов: Яндекс Музыка, SoundCloud, YouTube Music, Spotify.</li>
    <li>Текст песни с метками времени: LRCLIB, Lyrics.ovh, Genius, файл .lrc рядом с песней.</li>
    <li>Эквалайзер и спектр, мини-виджет поверх всех окон, глобальные горячие клавиши.</li>
    <li>Аккаунты: свои настройки, плейлисты и сервисы у каждого профиля.</li>
    <li>Работает в трее, сворачивается в невидимку и не мешает.</li>
  </ul>

  <h3>Сервисы</h3>
  <div class="list">
    {#each services as s (s.name)}
      <div class="row">
        <b>{s.name}</b>
        <small class="muted">{s.note}</small>
      </div>
    {/each}
  </div>

  <h3>Внешние инструменты</h3>
  <div class="row">
    <b>yt-dlp</b>
    <small class="muted">
      {#if tools?.ytdlp}
        Установлен — YouTube Music играет треки даже там, где сам YouTube требует подтверждение.
      {:else}
        Не найден. YouTube Music всё равно ищет и показывает треки, но для их воспроизведения поставь yt-dlp:
        <code>pip install yt-dlp</code>
      {/if}
    </small>
  </div>
  <div class="row">
    <b>curl</b>
    <small class="muted">
      Уже есть в Windows 10 и 11. Нужен, чтобы обходить защиту Cloudflare у Genius и части других сайтов —
      без него текст с Genius может не прийти.
    </small>
  </div>

  <h3>Ключ приложения Spotify</h3>
  <p class="muted hint">
    Spotify с начала 2026 года проверяет ключи приложений, поэтому встроенного ключа недостаточно. Свой Client ID
    вписывается в «Сервисах» → Spotify → «Настроить ключ»: мастер сам открывает страницу разработчика и
    показывает нужный адрес перенаправления.
  </p>
</section>

<style>
  .about {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 6px;
  }
  .logo {
    width: 52px;
    height: 52px;
    border-radius: 14px;
    overflow: hidden;
    flex-shrink: 0;
  }
  .logo img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .who {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .who b {
    font-size: 18px;
    font-family: var(--font-head);
  }
  .who small {
    font-size: 12.5px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-bottom: 8px;
  }
  .list li {
    font-size: 13.5px;
    line-height: 1.5;
    color: var(--muted);
  }
  .row {
    display: flex;
    align-items: baseline;
    gap: 10px;
    flex-wrap: wrap;
    border-top: 1px solid var(--line);
    padding: 8px 0;
  }
  .row b {
    font-size: 13.5px;
  }
  .row small {
    font-size: 12.5px;
  }
  .hint {
    font-size: 13px;
    line-height: 1.5;
    margin: 4px 0 8px;
  }
  code {
    background: var(--panel-2);
    padding: 1px 6px;
    border-radius: 6px;
    font-size: 12px;
  }
</style>
