<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { plannedProviders, yandex, spotify, ytAccount, soundcloud } from "../lib/providers/registry";
  import { library } from "../lib/library.svelte";
  import { settings, saveSettings } from "../lib/settings.svelte";
  import { nav } from "../lib/nav.svelte";
  import Icon from "./Icon.svelte";

  let { onimport }: { onimport: () => void } = $props();

  let showToken = $state(false);
  let token = $state("");
  let manualCode = $state("");
  let copied = $state(false);
  /** Показывать мастер настройки ключа Spotify */
  let showSetup = $state(false);
  let clientId = $state("");
  let authInfo = $state<{ redirect: string; dashboard: string; ownClientId: boolean } | null>(null);
  /** Результат проверки входа Spotify: что именно мешает */
  let diag = $state<{ pageOk: boolean; clientIdOk: boolean; ownClientId: boolean; blocked: boolean; advice: string } | null>(null);
  let checking = $state(false);

  $effect(() => {
    invoke<{ redirect: string; dashboard: string; ownClientId: boolean }>("spotify_auth_info")
      .then((i) => {
        authInfo = i;
        clientId = settings.spotifyClientId ?? "";
      })
      .catch(() => {});
  });

  let syncedLabel = $derived(
    yandex.syncedAt ? new Date(yandex.syncedAt).toLocaleString("ru-RU", { dateStyle: "short", timeStyle: "short" }) : "",
  );

  /** Открыть ссылку в обычном браузере */
  async function openUrl(url: string) {
    await invoke("open_url", { url }).catch(() => {});
  }

  /** Перевести фокус в строку поиска в шапке окна */
  function focusSearch() {
    document.getElementById("global-search")?.focus();
  }

  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } catch {
      copied = false;
    }
  }

  async function connectYandex() {
    try {
      await yandex.connect();
      await library.refresh("yandex");
    } catch {
      /* ошибка уже показана в строке сервиса */
    }
  }

  async function connectYandexWithToken() {
    try {
      await yandex.useToken(token);
      token = "";
      showToken = false;
      await library.refresh("yandex");
    } catch {
      /* ошибка уже показана */
    }
  }

  async function disconnectYandex() {
    await yandex.disconnect();
    library.forget("yandex");
  }

  async function connectSpotify() {
    try {
      await spotify.connect();
    } catch (e) {
      spotify.error = String(e);
    }
  }

  async function disconnectSpotify() {
    await spotify.disconnect();
    library.forget("spotify");
  }

  /** Вход в Spotify во встроенном окне плеера */
  async function connectSpotifyInWindow() {
    try {
      await spotify.connectInWindow();
    } catch (e) {
      spotify.error = String(e);
    }
  }

  /**
   * Проверка входа Spotify: показывает, мешает ключ, страница входа
   * или блокировка адреса (VPN, дата-центр)
   */
  async function checkSpotify() {
    checking = true;
    diag = null;
    try {
      diag = await spotify.diagnose();
    } catch (e) {
      diag = {
        pageOk: false,
        clientIdOk: false,
        ownClientId: false,
        blocked: false,
        advice: "Не удалось выполнить проверку: " + String(e),
      };
    } finally {
      checking = false;
    }
  }

  /** Вход в аккаунт YouTube Music */
  async function connectYtmusic() {
    await ytAccount.connect();
    // После входа забираем «Мне нравится» и плейлисты аккаунта
    if (ytAccount.account) await library.refresh("ytmusic");
  }

  /** Отключение аккаунта YouTube Music */
  async function disconnectYtmusic() {
    await ytAccount.disconnect();
    library.forget("ytmusic");
  }

  /** Синхронизация с аккаунтом YouTube Music */
  async function syncYtmusic() {
    await library.refresh("ytmusic");
  }

  /** Вход в аккаунт SoundCloud */
  async function connectSoundcloud() {
    try {
      await soundcloud.connect();
      // После входа забираем «Мне нравится» и плейлисты аккаунта
      if (soundcloud.account) await library.refresh("soundcloud");
    } catch {
      /* ошибка уже показана в карточке */
    }
  }

  /** Отключение аккаунта SoundCloud */
  async function disconnectSoundcloud() {
    await soundcloud.disconnect();
    library.forget("soundcloud");
  }

  /** Синхронизация с аккаунтом SoundCloud */
  async function syncSoundcloud() {
    await library.refresh("soundcloud");
  }

  /** Сохранить свой Client ID Spotify */
  async function saveClientId() {
    const value = clientId.trim();
    settings.spotifyClientId = value;
    saveSettings();
    await spotify.applyClientId();
    if (authInfo) authInfo = { ...authInfo, ownClientId: !!value };
    // Ключ сохранён — сразу начинаем вход, чтобы не возвращаться к кнопке
    showSetup = false;
    await connectSpotify();
  }
</script>

<section class="view">
  <h1>Сервисы</h1>
  <p class="muted lead">
    Подключи аккаунты музыкальных сервисов. Их плейлисты и «Мне нравится» появятся в плеере, а изменения будут
    уходить обратно в сервис — как в его официальном приложении.
  </p>

  <ul class="list">
    <!-- Файлы на компьютере -->
    <li class="row">
      <span class="logo local"><Icon name="folder" size={19} /></span>
      <div class="info">
        <b>Файлы на компьютере</b>
        <span class="muted">
          {settings.folders.length
            ? `Папок: ${settings.folders.length}. Музыка читается прямо с диска.`
            : "Папки не выбраны — добавь их, и музыка появится в библиотеке."}
        </span>
      </div>
      <div class="right">
        <button class="btn" onclick={() => nav.go({ kind: "library" })}>Выбрать папки</button>
      </div>
    </li>

    <!-- Яндекс Музыка -->
    <li class="row" class:on={!!yandex.account}>
      <span class="logo ya">Я</span>
      <div class="info">
        <b>Яндекс Музыка</b>
        {#if yandex.account}
          <span class="muted">
            {yandex.account.name || yandex.account.login}
            {yandex.account.hasPlus ? "· подписка Плюс" : "· без подписки доступны отрывки по 30 секунд"}
          </span>
          {#if syncedLabel}<span class="muted dim">Синхронизировано {syncedLabel}</span>{/if}
        {:else}
          <span class="muted">
            Вход открывается на странице Яндекса — пароль в плеер не попадает. Дальше «Мне нравится» и плейлисты
            синхронизируются сами.
          </span>
        {/if}
        {#if yandex.error}<span class="err">{yandex.error}</span>{/if}
      </div>
      <div class="right">
        {#if yandex.account}
          <button class="btn primary" disabled={yandex.busy} onclick={() => library.refresh("yandex")}>
            <Icon name="refresh" size={14} /> {yandex.busy ? "Синхронизирую…" : "Синхронизировать"}
          </button>
          <button class="btn" onclick={onimport}><Icon name="list-plus" size={14} /> Импорт из ВК</button>
          <button class="btn ghost" onclick={disconnectYandex}>Отключить</button>
        {:else}
          <button class="btn primary" disabled={yandex.busy} onclick={connectYandex}>Войти</button>
          <button class="btn ghost" onclick={() => (showToken = !showToken)}>Есть токен</button>
        {/if}
      </div>
      {#if showToken && !yandex.account}
        <form class="extra" onsubmit={(e) => { e.preventDefault(); connectYandexWithToken(); }}>
          <input class="field" type="password" placeholder="OAuth-токен Яндекса" bind:value={token} />
          <button class="btn" type="submit" disabled={!token.trim() || yandex.busy}>Подключить</button>
        </form>
      {/if}
    </li>

    <!-- Spotify -->
    <li class="row" class:on={!!spotify.account}>
      <span class="logo sp">S</span>
      <div class="info">
        <b>Spotify</b>
        {#if spotify.account}
          <span class="muted">
            {spotify.account.name || spotify.account.email}
            {spotify.account.product === "premium" ? "· подписка Premium" : "· без подписки играют отрывки по 30 секунд"}
          </span>
        {:else}
          <span class="muted">
            «Моя музыка» и плейлисты аккаунта. «Войти» открывает страницу Spotify в браузере — код входа
            приложение подхватит само. Если встроенный ключ Spotify не подойдёт, мастер ниже объяснит, как
            получить свой за минуту.
          </span>
        {/if}
        {#if spotify.error}<span class="err">{spotify.error}</span>{/if}
      </div>
      <div class="right">
        {#if spotify.account}
          <button class="btn primary" disabled={spotify.busy} onclick={() => library.refresh("spotify")}>
            <Icon name="refresh" size={14} /> {spotify.busy ? "Синхронизирую…" : "Синхронизировать"}
          </button>
          <button class="btn ghost" onclick={disconnectSpotify}>Отключить</button>
        {:else}
          <button class="btn primary" disabled={spotify.busy} onclick={connectSpotify}>
            <Icon name="plug" size={14} /> Войти
          </button>
          <button class="btn ghost" onclick={connectSpotifyInWindow}>В окне плеера</button>
          <button class="btn ghost" disabled={checking} onclick={checkSpotify}>
            {checking ? "Проверяю…" : "Проверить вход"}
          </button>
          <button class="btn ghost" onclick={() => (showSetup = !showSetup)}>
            {showSetup ? "Скрыть мастер" : "Настроить ключ"}
          </button>
        {/if}
      </div>

      {#if diag}
        <div class="extra diag" class:bad={!diag.pageOk || !diag.clientIdOk}>
          <span class="muted small">{diag.advice}</span>
        </div>
      {/if}

      {#if spotify.manualUrl}
        <div class="extra">
          <span class="muted small">
            1. Открой ссылку в браузере (если нужен VPN — включи его).<br />
            2. Войди в Spotify.<br />
            3. Всё: плеер сам заберёт код входа и подключит аккаунт.
          </span>
          <div class="link-row">
            <input class="field" readonly value={spotify.manualUrl} />
            <button class="btn" onclick={() => copy(spotify.manualUrl!)}>{copied ? "Скопировано" : "Скопировать"}</button>
          </div>
          <form class="link-row" onsubmit={(e) => { e.preventDefault(); spotify.finishManualLogin(manualCode.trim()); manualCode = ""; }}>
            <input class="field" placeholder="Если адрес не подхватился сам — вставь его сюда" bind:value={manualCode} />
            <button class="btn primary" type="submit" disabled={spotify.busy || !manualCode.trim()}>Завершить вход</button>
          </form>
          <button class="btn ghost" onclick={() => spotify.startManualLogin()}>Войти по ссылке</button>
        </div>
      {/if}

      {#if showSetup && !spotify.account}
        <div class="extra setup">
          <b class="small">Свой ключ Spotify</b>
          <ol class="steps small">
            <li>
              Открой <button class="link" onclick={() => openUrl(authInfo?.dashboard ?? "https://developer.spotify.com/dashboard")}
                >страницу разработчика</button> и создай приложение.
            </li>
            <li>
              В поле «Redirect URIs» добавь ровно
              <code class="copyable">{authInfo?.redirect ?? "http://127.0.0.1:8898/callback"}</code>
              <button class="link" onclick={() => copy(authInfo?.redirect ?? "http://127.0.0.1:8898/callback")}>
                {copied ? "скопировано" : "скопировать"}
              </button>
              — и нажми «Add».
            </li>
            <li>Скопируй Client ID из настроек приложения и вставь ниже.</li>
          </ol>
          <div class="link-row">
            <input
              class="field"
              placeholder="Client ID, например 5fe01282e44241328a84e7c5cc169165"
              bind:value={clientId} />
            <button class="btn" onclick={saveClientId} disabled={!clientId.trim()}>Сохранить ключ</button>
          </div>
          <span class="muted small">
            Ключ хранится только на этом компьютере. Он нужен, чтобы Spotify понял, какое приложение просит вход.
          </span>
        </div>
      {/if}
    </li>

    <!-- SoundCloud -->
    <li class="row" class:on={!!soundcloud.account}>
      <span class="logo sc">SC</span>
      <div class="info">
        <b>SoundCloud</b>
        {#if soundcloud.account}
          <span class="muted">
            {soundcloud.account.username}
            · «Мне нравится» и плейлисты из аккаунта
          </span>
        {:else}
          <span class="muted">
            Поиск по каталогу SoundCloud и воспроизведение. Вход не нужен: подписка тоже не нужна, треки отдаются потоком и
            играют прямо в плеере. Войди, если нужны «Мне нравится» и плейлисты аккаунта.
          </span>
        {/if}
        {#if soundcloud.error}<span class="err">{soundcloud.error}</span>{/if}
      </div>
      <div class="right">
        {#if soundcloud.account}
          <button class="btn ghost" onclick={disconnectSoundcloud}>Отключить</button>
          <button class="btn" disabled={library.scanning} onclick={syncSoundcloud}>
            <Icon name="refresh" size={14} /> {library.scanning ? "Синхронизирую…" : "Синхронизировать"}
          </button>
          <button class="btn" onclick={focusSearch}>Искать в SoundCloud</button>
        {:else}
          <button class="btn primary" disabled={soundcloud.busy} onclick={connectSoundcloud}>
            <Icon name="plug" size={14} /> {soundcloud.busy ? "Жду входа…" : "Войти"}
          </button>
          <button class="btn" onclick={focusSearch}>Искать в SoundCloud</button>
        {/if}
      </div>
    </li>

    <!-- YouTube Music -->
    <li class="row" class:on={!!ytAccount.account}>
      <span class="logo yt">YT</span>
      <div class="info">
        <b>YouTube Music</b>
        {#if ytAccount.account}
          <span class="muted">
            {ytAccount.account.name}
            · каталог, «Мне нравится» и плейлисты из аккаунта
          </span>
        {:else}
          <span class="muted">
            Поиск по каталогу YouTube Music работает и без входа. Но если YouTube требует подтверждение «я не робот» —
            войди в аккаунт Google: запросы пойдут от имени пользователя, и ограничение исчезнет.
          </span>
        {/if}
        {#if ytAccount.error}<span class="err">{ytAccount.error}</span>{/if}
      </div>
      <div class="right">
        {#if ytAccount.account}
          <button class="btn ghost" onclick={disconnectYtmusic}>Отключить</button>
          <button class="btn" disabled={library.scanning} onclick={syncYtmusic}>
            <Icon name="refresh" size={14} /> {library.scanning ? "Синхронизирую…" : "Синхронизировать"}
          </button>
          <button class="btn" onclick={focusSearch}>Искать в YouTube Music</button>
        {:else}
          <button class="btn primary" disabled={ytAccount.busy} onclick={connectYtmusic}>
            <Icon name="plug" size={14} /> {ytAccount.busy ? "Жду входа…" : "Войти"}
          </button>
          <button class="btn" onclick={focusSearch}>Искать в YouTube Music</button>
        {/if}
      </div>
    </li>
  </ul>

  <h2>В планах</h2>
  <ul class="list">
    {#each plannedProviders as p (p.name)}
      <li class="row planned">
        <span class="logo"><Icon name="plug" size={19} /></span>
        <div class="info">
          <b>{p.name}</b>
          <span class="muted">{p.note}</span>
        </div>
      </li>
    {/each}
  </ul>
</section>

<style>
  .view {
    padding: 28px 32px 32px;
    max-width: 900px;
  }
  h1 {
    margin: 0;
    font-size: 30px;
  }
  .lead {
    max-width: 660px;
    line-height: 1.5;
    margin: 10px 0 22px;
  }
  h2 {
    font-size: 15px;
    margin: 30px 0 12px;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.6px;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .row {
    display: grid;
    /* Описание не сжимается в столбик: кнопки переносятся, а текст остаётся читаемым */
    grid-template-columns: 44px minmax(200px, 1fr) minmax(0, auto);
    gap: 14px;
    align-items: center;
    padding: 14px 16px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  .row.on {
    border-color: color-mix(in srgb, var(--accent) 45%, transparent);
  }
  .row.planned {
    opacity: 0.7;
  }
  .logo {
    width: 44px;
    height: 44px;
    flex-shrink: 0;
    border-radius: 12px;
    background: var(--panel-2);
    display: grid;
    place-items: center;
    color: var(--accent);
    font-weight: 800;
    font-size: 17px;
    letter-spacing: 0.5px;
  }
  .logo.local {
    color: var(--muted);
  }
  .logo.ya {
    background: #fc3f1d;
    color: #fff;
  }
  .logo.sc {
    background: linear-gradient(135deg, #ff5500, #ff8800);
    color: #fff;
    font-size: 15px;
  }
  .logo.sp {
    background: #1db954;
    color: #fff;
  }
  .logo.yt {
    background: #ff0033;
    color: #fff;
    font-size: 15px;
  }
  .info {
    display: flex;
    flex-direction: column;
    gap: 3px;
    line-height: 1.45;
    min-width: 0;
  }
  .info b {
    font-size: 14.5px;
  }
  .info .muted {
    font-size: 12.5px;
  }
  .dim {
    opacity: 0.7;
  }
  .right {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  .extra {
    grid-column: 1 / -1;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    margin-top: 4px;
    border-radius: var(--radius-sm);
    background: var(--panel-2);
  }
  .extra.setup {
    border: 1px solid var(--line-soft);
  }
  /* Результат проверки входа Spotify: подсказка, а не ошибка */
  .extra.diag {
    border: 1px solid var(--line-soft);
  }
  .extra.diag.bad {
    border-color: color-mix(in srgb, var(--danger) 45%, transparent);
  }
  .steps {
    margin: 0;
    padding-left: 20px;
    display: flex;
    flex-direction: column;
    gap: 5px;
    color: var(--muted);
  }
  .link-row {
    display: flex;
    gap: 8px;
  }
  .link-row input {
    flex: 1;
    min-width: 0;
  }
  .copyable {
    font-family: var(--font-mono, monospace);
    background: var(--panel);
    padding: 1px 6px;
    border-radius: 6px;
    color: var(--text);
    user-select: all;
  }
  .link {
    font: inherit;
    color: var(--accent);
    padding: 0;
    text-decoration: underline;
  }
  .small {
    font-size: 12.5px;
  }
  .err {
    color: var(--danger);
    font-size: 12.5px;
    white-space: pre-wrap;
  }
  @media (max-width: 820px) {
    .row {
      grid-template-columns: 44px minmax(0, 1fr);
    }
    .right {
      grid-column: 1 / -1;
      justify-content: flex-start;
    }
  }
</style>
