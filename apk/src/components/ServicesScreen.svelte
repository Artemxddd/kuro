<script lang="ts">
  import {
    openUrl,
    scLoginUrl,
    scUseCode,
    spotifyManualFinish,
    spotifyManualUrl,
    yandexSetToken,
    YANDEX_AUTH_URL,
    ytmusicSetCookies,
  } from "../lib/api";
  import { loadServices, loadLibrary, store } from "../lib/store.svelte";
  import Icon from "./Icon.svelte";

  /** Что вводит пользователь в поле */
  let scCode = $state("");
  let yandexToken = $state("");
  let ytCookies = $state("");
  let spotifyRedirect = $state("");
  /** Открытая карточка: "sc" | "yandex" | "yt" | "spotify" | "" */
  let open = $state<string>("");
  let busy = $state(false);
  let error = $state("");
  let ok = $state("");

  async function run(fn: () => Promise<void>) {
    busy = true;
    error = "";
    ok = "";
    try {
      await fn();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  // ---------- SoundCloud ----------

  async function scOpenLogin() {
    await run(async () => {
      const url = await scLoginUrl();
      await openUrl(url);
      open = "sc";
      ok = "В браузере откроется вход. Разрешите переход на 127.0.0.1 — в адресе будет код, скопируйте его и вставьте ниже.";
    });
  }

  async function scFinish() {
    await run(async () => {
      const acc = await scUseCode(scCode);
      store.sc = { connected: !!acc?.connected, name: acc?.username ?? "" };
      scCode = "";
      open = "";
      ok = `SoundCloud подключён: ${acc?.username ?? "аккаунт"}`;
      await loadLibrary();
    });
  }

  // ---------- Яндекс ----------

  async function yandexOpenLogin() {
    await run(async () => {
      await openUrl(YANDEX_AUTH_URL);
      open = "yandex";
      ok = "Войдите в Яндекс в браузере. После входа в адресе будет access_token — скопируйте адрес целиком и вставьте ниже.";
    });
  }

  /** Достаёт токен из адреса: «…#access_token=…&token_type=…» */
  function extractYandexToken(text: string): string {
    const raw = text.trim();
    const m = raw.match(/access_token=([^&\s#]+)/);
    if (m) return m[1];
    return raw;
  }

  async function yandexFinish() {
    await run(async () => {
      const token = extractYandexToken(yandexToken);
      const acc = await yandexSetToken(token);
      localStorage.setItem("kuro.yandex.token", token);
      store.yandex = { connected: true, name: acc?.name ?? "", plus: !!acc?.hasPlus };
      yandexToken = "";
      open = "";
      ok = `Яндекс Музыка подключена: ${acc?.name ?? "аккаунт"}${acc?.hasPlus ? " (Плюс)" : " — без подписки"}`;
      await loadLibrary();
    });
  }

  // ---------- YouTube Music ----------

  async function ytFinish() {
    await run(async () => {
      const acc = await ytmusicSetCookies(ytCookies);
      localStorage.setItem("kuro.yt.cookies", ytCookies);
      store.yt = { connected: !!acc?.connected, name: acc?.name ?? "" };
      ytCookies = "";
      open = "";
      ok = `YouTube Music подключён: ${acc?.name ?? "аккаунт"}`;
      await loadLibrary();
    });
  }

  // ---------- Spotify ----------

  async function spotifyOpenLogin() {
    await run(async () => {
      const r = await spotifyManualUrl();
      await openUrl(r.url);
      open = "spotify";
      ok = "Войдите в Spotify в браузере. Страница перенаправит на 127.0.0.1:8898 — скопируйте адрес из строки браузера и вставьте ниже.";
    });
  }

  async function spotifyFinish() {
    await run(async () => {
      const token = await spotifyManualFinish(spotifyRedirect);
      localStorage.setItem("kuro.spotify.token", JSON.stringify(token));
      spotifyRedirect = "";
      open = "";
      await loadServices();
      ok = `Spotify подключён: ${store.spotify.name || "аккаунт"}`;
      await loadLibrary();
    });
  }

  async function logout(which: "sc" | "yt" | "yandex" | "spotify") {
    await run(async () => {
      if (which === "yandex") {
        const { yandexLogout } = await import("../lib/api");
        yandexLogout();
        localStorage.removeItem("kuro.yandex.token");
        store.yandex = { connected: false, name: "", plus: false };
      }
      if (which === "yt") {
        const { ytmusicLogout } = await import("../lib/api");
        ytmusicLogout();
        localStorage.removeItem("kuro.yt.cookies");
        store.yt = { connected: false, name: "" };
      }
      if (which === "sc") {
        const { scLogout } = await import("../lib/api");
        scLogout();
        store.sc = { connected: false, name: "" };
      }
      if (which === "spotify") {
        const { spotifyLogout } = await import("../lib/api");
        spotifyLogout();
        localStorage.removeItem("kuro.spotify.token");
        store.spotify = { connected: false, name: "" };
      }
      await loadLibrary();
    });
  }
</script>

<div class="page">
  <header class="head">
    <h1>Сервисы</h1>
    <p class="muted">Подключите аккаунты, чтобы видеть своё. Поиск и прослушивание работают и без входа.</p>
  </header>

  <!-- Подсказка про подписку -->
  <section class="card free">
    <div class="free-ic"><Icon name="sparkles" size={20} /></div>
    <div>
      <h2>Музыка без подписки</h2>
      <p>
        <b>YouTube Music</b> и <b>SoundCloud</b> дают полные треки без подписки — их можно слушать целиком.
        У <b>Spotify</b> без подписки доступны только 30-секундные отрывки: это ограничение самого сервиса,
        обходить его нельзя. У <b>Яндекс Музыки</b> без Плюса часть треков тоже недоступна — плеер сам переключается
        на запасной путь.
      </p>
    </div>
  </section>

  {#if error}<p class="note err">{error}</p>{/if}
  {#if ok}<p class="note ok">{ok}</p>{/if}

  <!-- SoundCloud -->
  <section class="card svc">
    <div class="row">
      <div class="logo sc">SC</div>
      <div class="grow">
        <b>SoundCloud</b>
        <small class="muted">
          {store.sc.connected ? store.sc.name : "Не подключён · полные треки без подписки"}
        </small>
      </div>
      {#if store.sc.connected}
        <button class="mbtn-text" onclick={() => logout("sc")}>Выйти</button>
      {:else}
        <button class="mbtn-text primary" onclick={scOpenLogin} disabled={busy}>Войти</button>
      {/if}
    </div>
    {#if open === "sc"}
      <div class="login">
        <input class="mfield" placeholder="Код из адреса страницы" bind:value={scCode} />
        <button class="mbtn-text primary" onclick={scFinish} disabled={busy || !scCode.trim()}>Войти по коду</button>
      </div>
    {/if}
  </section>

  <!-- Яндекс -->
  <section class="card svc">
    <div class="row">
      <div class="logo ya">Я</div>
      <div class="grow">
        <b>Яндекс Музыка</b>
        <small class="muted">
          {store.yandex.connected
            ? `${store.yandex.name}${store.yandex.plus ? " · Плюс" : " · без Плюс"}`
            : "Не подключён"}
        </small>
      </div>
      {#if store.yandex.connected}
        <button class="mbtn-text" onclick={() => logout("yandex")}>Выйти</button>
      {:else}
        <button class="mbtn-text primary" onclick={yandexOpenLogin} disabled={busy}>Войти</button>
      {/if}
    </div>
    {#if open === "yandex"}
      <div class="login">
        <input class="mfield" placeholder="Адрес страницы или access_token" bind:value={yandexToken} />
        <button class="mbtn-text primary" onclick={yandexFinish} disabled={busy || !yandexToken.trim()}>Подключить</button>
      </div>
    {/if}
  </section>

  <!-- YouTube Music -->
  <section class="card svc">
    <div class="row">
      <div class="logo yt">YT</div>
      <div class="grow">
        <b>YouTube Music</b>
        <small class="muted">
          {store.yt.connected ? store.yt.name : "Не подключён · полные треки без подписки"}
        </small>
      </div>
      {#if store.yt.connected}
        <button class="mbtn-text" onclick={() => logout("yt")}>Выйти</button>
      {:else}
        <button class="mbtn-text primary" onclick={() => (open = open === "yt" ? "" : "yt")} disabled={busy}>
          Войти
        </button>
      {/if}
    </div>
    {#if open === "yt"}
      <div class="login">
        <p class="muted small">
          Откройте music.youtube.com в браузере, войдите в аккаунт и скопируйте cookie сайта
          (в консоли браузера: <code>document.cookie</code>). Нужны SID, SSID и SAPISID.
          Поиск и прослушивание работают и без входа.
        </p>
        <textarea class="mfield area" rows="3" placeholder="SID=…; SSID=…; SAPISID=…" bind:value={ytCookies}></textarea>
        <button class="mbtn-text primary" onclick={ytFinish} disabled={busy || !ytCookies.trim()}>Подключить</button>
      </div>
    {/if}
  </section>

  <!-- Spotify -->
  <section class="card svc">
    <div class="row">
      <div class="logo sp">SP</div>
      <div class="grow">
        <b>Spotify</b>
        <small class="muted">
          {store.spotify.connected ? store.spotify.name : "Не подключён · без подписки только отрывки 30 секунд"}
        </small>
      </div>
      {#if store.spotify.connected}
        <button class="mbtn-text" onclick={() => logout("spotify")}>Выйти</button>
      {:else}
        <button class="mbtn-text primary" onclick={spotifyOpenLogin} disabled={busy}>Войти</button>
      {/if}
    </div>
    {#if open === "spotify"}
      <div class="login">
        <input class="mfield" placeholder="Адрес вида http://127.0.0.1:8898/callback?code=…" bind:value={spotifyRedirect} />
        <button class="mbtn-text primary" onclick={spotifyFinish} disabled={busy || !spotifyRedirect.trim()}>Подключить</button>
      </div>
    {/if}
  </section>

  <section class="card about">
    <h2>О программе</h2>
    <p class="muted">
      KURO Mobile {store.version ? `· версия ${store.version}` : ""} — мобильная версия плеера.
      Ядро то же, что и у версии для компьютера: тот же поиск, те же потоки, тот же текст песни.
    </p>
  </section>
</div>

<style>
  .page {
    padding: 16px 14px 28px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .head h1 {
    font-size: 26px;
  }
  .head p {
    margin: 6px 0 0;
    font-size: 13px;
    line-height: 1.45;
  }
  .free {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    background: linear-gradient(140deg, color-mix(in srgb, var(--accent) 12%, transparent), transparent 70%);
  }
  .free h2 {
    font-size: 15px;
    margin-bottom: 6px;
  }
  .free p {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--muted);
  }
  .free p b {
    color: var(--text);
  }
  .free-ic {
    width: 38px;
    height: 38px;
    flex-shrink: 0;
    border-radius: 12px;
    display: grid;
    place-items: center;
    color: #04120e;
    background: var(--grad);
  }
  .svc {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .grow b {
    display: block;
    font-size: 15px;
    font-weight: 600;
  }
  .grow small {
    display: block;
    font-size: 12px;
    margin-top: 2px;
  }
  .logo {
    width: 42px;
    height: 42px;
    flex-shrink: 0;
    border-radius: 13px;
    display: grid;
    place-items: center;
    font-size: 13px;
    font-weight: 800;
    letter-spacing: 0.02em;
    color: #05050a;
  }
  .sc { background: linear-gradient(135deg, #ff5c39, #ff9b3d); color: #fff; }
  .ya { background: linear-gradient(135deg, #ffdb4d, #ff8f3d); }
  .yt { background: linear-gradient(135deg, #ff0033, #ff5b3d); color: #fff; }
  .sp { background: linear-gradient(135deg, #1ed760, #14b84a); color: #04140a; }
  .login {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-top: 4px;
    border-top: 1px solid var(--line);
  }
  .login .small {
    font-size: 12px;
    line-height: 1.45;
    margin: 0;
  }
  .area {
    border-radius: var(--radius-sm);
    resize: vertical;
    font-size: 12px;
  }
  code {
    background: var(--surface-2);
    padding: 1px 5px;
    border-radius: 5px;
    font-size: 11.5px;
  }
  .note {
    margin: 0;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    font-size: 12.5px;
    line-height: 1.45;
  }
  .err {
    background: color-mix(in srgb, var(--danger) 14%, transparent);
    color: #ffc2cb;
  }
  .ok {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    color: #b8f5e6;
  }
  .about h2 {
    font-size: 15px;
    margin-bottom: 6px;
  }
  .about p {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.5;
  }
</style>
