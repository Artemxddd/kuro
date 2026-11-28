<script lang="ts">
  import { net, setProxy, setCookies, checkNetwork, type NetStatus } from "../lib/net.svelte";
  import Icon from "./Icon.svelte";
  import Toggle from "./Toggle.svelte";

  /**
   * Сеть: прокси (VPN), cookies и проверка доступности сервисов.
   *
   * Если YouTube или Spotify не открываются, почти всегда виновата сеть:
   * браузер ходит через VPN, а программа — напрямую. Здесь можно указать
   * адрес прокси, и тогда все запросы пойдут через него.
   */
  let value = $state(net.url);
  let cookies = $state(net.cookies);
  let busy = $state(false);
  let status = $state<NetStatus[]>([]);
  let note = $state("");

  $effect(() => {
    value = net.url;
    cookies = net.cookies;
  });

  async function apply() {
    note = "";
    await setProxy(value);
    await setCookies(cookies);
    const parts: string[] = [];
    parts.push(value.trim() ? "Прокси применён" : "Прокси выключен: соединения прямые");
    if (cookies.trim()) parts.push("Файл cookies подключён");
    note = parts.join(". ");
    await check();
  }

  async function useDetected() {
    if (!net.detected) return;
    value = net.detected;
    await apply();
  }

  async function check() {
    busy = true;
    status = await checkNetwork();
    busy = false;
  }
</script>

<section class="block">
  <h3>Прокси и VPN</h3>
  <p class="muted">
    Браузер ходит в интернет через системный прокси, а программа — напрямую. Если YouTube или Spotify не
    открываются, укажи здесь адрес прокси (например, из VPN-программы), и запросы пойдут через него.
  </p>

  <label>
    <span>Адрес прокси</span>
    <input class="field" type="text" placeholder="http://127.0.0.1:2080" bind:value={value} />
  </label>

  <label>
    <span>Файл cookies для YouTube</span>
    <input
      class="field"
      type="text"
      placeholder="C:\Users\Имя\cookies.txt"
      bind:value={cookies}
    />
  </label>
  <p class="muted small">
    YouTube блокирует воспроизведение для адресов дата-центров и требует подтверждение «я не робот». Файл
    cookies.txt (выгружается из браузера расширением «Get cookies.txt LOCALLY») снимает это ограничение. Подойдёт
    и вход в Google — тогда трафик идёт от имени пользователя.
  </p>

  <div class="row">
    <button class="btn primary" disabled={busy} onclick={apply}>Применить</button>
    {#if net.detected}
      <button class="btn" class:warn={!net.detectedAlive} onclick={useDetected}>
        <Icon name="globe" size={14} /> Взять из Windows: {net.detected}
        {#if !net.detectedAlive}<span class="muted">— не отвечает</span>{/if}
      </button>
    {/if}
    <button class="btn" disabled={busy} onclick={check}>
      <Icon name="refresh" size={14} /> {busy ? "Проверяю…" : "Проверить доступность сервисов"}
    </button>
  </div>

  <p class="muted small">
    Проверка просто спрашивает у сайтов сервисов, отвечают ли они из этой сети. Ничего не скачивает и никуда не логинится.
  </p>

  {#if note}<p class="ok">{note}</p>{/if}

  {#if status.length}
    <div class="status">
      {#each status as s (s.service)}
        <div class="line" class:bad={!s.ok}>
          <Icon name={s.ok ? "check" : "info"} size={14} />
          <b>{s.service}</b>
          <span class="muted">{s.note}</span>
        </div>
      {/each}
    </div>
  {/if}

  <p class="muted hint">
    Прокси действует на всё приложение: поиск, каталоги, вход в Spotify и воспроизведение. Если адрес известен,
    но сервисы всё равно не отвечают — скорее всего, VPN сейчас выключен.
  </p>
</section>

<style>
  label {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 12.5px;
    color: var(--muted);
    max-width: 340px;
  }
  .row {
    display: flex;
    gap: 8px;
    margin-top: 10px;
    flex-wrap: wrap;
  }
  .small {
    font-size: 12px;
  }
  .status {
    margin-top: 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--accent);
  }
  .line.bad {
    color: var(--danger);
  }
  .line span {
    color: var(--muted);
  }
  .ok {
    color: var(--accent);
    font-size: 13px;
    margin: 10px 0 0;
  }
  .warn {
    color: var(--danger);
  }
  .warn .muted {
    color: var(--danger);
    font-size: 12px;
  }
  .hint {
    font-size: 12.5px;
    line-height: 1.5;
    margin: 12px 0 0;
  }
</style>
