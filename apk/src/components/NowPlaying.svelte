<script lang="ts">
  import { fmtTime, SOURCE_NAMES } from "../lib/format";
  import { activeLine, lyrics, loadLyrics } from "../lib/lyrics.svelte";
  import { player } from "../lib/player.svelte";
  import Icon from "./Icon.svelte";

  let { onclose }: { onclose: () => void } = $props();

  /** Вкладка под текстом песни: "lyrics" | "queue" */
  let tab = $state<"lyrics" | "queue">("lyrics");
  /** Прокрутка текста — обновляется по времени */
  let lineBox = $state<HTMLElement | null>(null);
  /** Показывать ли текст во весь экран */
  let bigText = $state(false);

  const cur = $derived(player.current);
  const dur = $derived(player.duration || cur?.duration || 0);
  const progress = $derived(dur ? (player.position / dur) * 100 : 0);
  const active = $derived(activeLine());

  $effect(() => {
    // Текст перезапрашивается при смене трека
    void loadLyrics(player.current);
  });

  $effect(() => {
    if (!player.playing) return;
    const t = setInterval(() => {
      // Перечитываем позицию: подсветка текста идёт по времени трека
      void player.position;
    }, 250);
    return () => clearInterval(t);
  });

  // Активная строка текста едет в середину экрана
  $effect(() => {
    const idx = active;
    if (idx < 0 || !lineBox) return;
    const el = lineBox.querySelector(`[data-line="${idx}"]`);
    if (el) el.scrollIntoView({ block: "center", behavior: "smooth" });
  });

  function onSeek(e: Event) {
    const v = Number((e.currentTarget as HTMLInputElement).value);
    player.seek(v);
  }

  function onVolume(e: Event) {
    const v = Number((e.currentTarget as HTMLInputElement).value);
    player.setVolume(v / 100);
  }

  const upcoming = $derived(player.queue.slice(player.index + 1));
</script>

<div class="np">
  <!-- Шапка -->
  <header class="top">
    <button class="mbtn" onclick={onclose} aria-label="Свернуть">
      <Icon name="chevron-down" size={24} />
    </button>
    <div class="src">
      <span class="dot"></span>
      {SOURCE_NAMES[cur?.providerId ?? ""] ?? "Плеер"}
    </div>
    <button
      class="mbtn"
      onclick={() => (bigText = !bigText)}
      class:on={bigText}
      aria-label="Текст во весь экран">
      <Icon name="music" size={20} />
    </button>
  </header>

  <div class="body">
    <!-- Обложка -->
    <div class="art" class:hidden={bigText}>
      {#if cur?.cover}
        <img src={cur.cover} alt="" />
      {:else}
        <span class="ph"><Icon name="music" size={54} /></span>
      {/if}
    </div>

    <!-- Текст песни -->
    {#if bigText}
      <div class="lyrics big" bind:this={lineBox}>
        {#if lyrics.loading}
          <p class="muted center">Ищу текст…</p>
        {:else if lyrics.lines.length}
          {#each lyrics.lines as l, i (i)}
            <p data-line={i} class="ln" class:on={i === active}>{l.text}</p>
          {/each}
        {:else if lyrics.plain}
          <pre class="plain">{lyrics.plain}</pre>
        {:else}
          <p class="muted center">{lyrics.error || "Текст песни не найден"}</p>
        {/if}
      </div>
    {/if}

    <!-- Название -->
    <div class="meta" class:hidden={bigText}>
      <b>{cur?.title ?? "Ничего не играет"}</b>
      <small class="muted">{cur?.artist ?? ""}</small>
    </div>

    <!-- Позиция -->
    <div class="seek" class:hidden={bigText}>
      <input
        type="range"
        min="0"
        max={dur || 1}
        step="0.5"
        value={Math.min(player.position, dur || 1)}
        style="--fill: {progress}%"
        oninput={onSeek} />
      <div class="times">
        <span class="muted">{fmtTime(player.position)}</span>
        <span class="muted">{fmtTime(dur)}</span>
      </div>
    </div>

    <!-- Кнопки -->
    <div class="ctrl" class:hidden={bigText}>
      <button class="mbtn" class:on={player.repeat} onclick={() => player.toggleRepeat()} aria-label="Повтор">
        <Icon name="repeat-one" size={21} />
      </button>
      <button class="mbtn" onclick={() => player.prev()} aria-label="Предыдущий">
        <Icon name="prev" size={26} />
      </button>
      <button class="mbtn play" onclick={() => player.toggle()} aria-label="Пауза или играть">
        {#if player.loading}
          <span class="spin"></span>
        {:else}
          <Icon name={player.playing ? "pause" : "play"} size={26} />
        {/if}
      </button>
      <button class="mbtn" onclick={() => player.next()} aria-label="Следующий">
        <Icon name="next" size={26} />
      </button>
      <button
        class="mbtn"
        class:on={player.muted}
        onclick={() => player.toggleMute()}
        aria-label="Звук">
        <Icon name={player.muted ? "mute" : "volume"} size={21} />
      </button>
    </div>

    {#if player.error}
      <p class="err">{player.error}</p>
    {/if}

    <!-- Вкладки: текст и очередь -->
    <div class="tabs" class:hidden={bigText}>
      <button class="tab" class:active={tab === "lyrics"} onclick={() => (tab = "lyrics")}>Текст</button>
      <button class="tab" class:active={tab === "queue"} onclick={() => (tab = "queue")}>
        Очередь{upcoming.length ? ` · ${upcoming.length}` : ""}
      </button>
    </div>

    {#if tab === "lyrics" && !bigText}
      <div class="lyrics" bind:this={lineBox}>
        {#if lyrics.loading}
          <p class="muted center">Ищу текст…</p>
        {:else if lyrics.lines.length}
          {#each lyrics.lines as l, i (i)}
            <p data-line={i} class="ln" class:on={i === active}>{l.text}</p>
          {/each}
        {:else if lyrics.plain}
          <pre class="plain">{lyrics.plain}</pre>
        {:else}
          <p class="muted center">{lyrics.error || "Текст песни не найден"}</p>
        {/if}
      </div>
    {:else if tab === "queue" && !bigText}
      <div class="queue">
        {#if upcoming.length}
          {#each upcoming as t, i (t.providerId + t.id + i)}
            <button class="q" onclick={() => player.playNow(t, player.queue)}>
              <b>{t.title}</b>
              <small class="muted">{t.artist}</small>
            </button>
          {/each}
        {:else}
          <p class="muted center">Очередь пуста</p>
        {/if}
      </div>
    {/if}

    <!-- Звук -->
    {#if !bigText}
      <div class="vol">
        <Icon name={player.muted ? "mute" : "volume-low"} size={18} />
        <input
          type="range"
          min="0"
          max="100"
          value={player.muted ? 0 : Math.round(player.volume * 100)}
          style="--fill: {player.muted ? 0 : player.volume * 100}%"
          oninput={onVolume} />
      </div>
    {/if}
  </div>
</div>

<style>
  .np {
    position: fixed;
    inset: 0;
    z-index: 40;
    background: var(--bg);
    display: flex;
    flex-direction: column;
    animation: up 0.24s ease-out;
    padding-top: env(safe-area-inset-top);
  }
  @keyframes up {
    from {
      transform: translateY(28px);
      opacity: 0;
    }
  }
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 10px;
  }
  .src {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 11.5px;
    letter-spacing: 0.07em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
  }
  .body {
    flex: 1;
    overflow-y: auto;
    padding: 4px 20px calc(24px + env(safe-area-inset-bottom));
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .art {
    width: min(74vw, 320px);
    aspect-ratio: 1;
    margin: 6px auto 0;
    border-radius: 26px;
    overflow: hidden;
    background: var(--surface-2);
    display: grid;
    place-items: center;
    color: var(--muted);
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.5);
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .meta {
    text-align: center;
  }
  .meta b {
    display: block;
    font-size: 19px;
    font-weight: 700;
    line-height: 1.25;
  }
  .meta small {
    display: block;
    margin-top: 4px;
    font-size: 13px;
  }
  .seek {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .times {
    display: flex;
    justify-content: space-between;
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
  }
  .ctrl {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    padding: 0 4px;
  }
  .err {
    margin: 0;
    padding: 9px 12px;
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--danger) 14%, transparent);
    color: #ffc2cb;
    font-size: 12.5px;
    text-align: center;
  }
  .tabs {
    display: flex;
    gap: 6px;
    padding: 4px;
    background: var(--surface);
    border-radius: 999px;
    border: 1px solid var(--line);
  }
  .tab {
    flex: 1;
    padding: 8px 10px;
    border-radius: 999px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--muted);
  }
  .tab.active {
    background: var(--surface-2);
    color: var(--text);
  }
  .lyrics {
    max-height: 30vh;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 4px 2px;
    mask-image: linear-gradient(to bottom, transparent, #000 12px, #000 calc(100% - 12px), transparent);
  }
  .lyrics.big {
    max-height: none;
    flex: 1;
    justify-content: center;
    mask-image: linear-gradient(to bottom, transparent, #000 20px, #000 calc(100% - 20px), transparent);
  }
  .ln {
    margin: 0;
    font-size: 14.5px;
    line-height: 1.4;
    color: var(--muted);
    transition: color 0.2s, transform 0.2s;
    transform-origin: left center;
  }
  .ln.on {
    color: var(--text);
    font-weight: 700;
    transform: scale(1.03);
  }
  .plain {
    margin: 0;
    font-family: inherit;
    font-size: 13.5px;
    line-height: 1.6;
    color: var(--muted);
    white-space: pre-wrap;
  }
  .center {
    text-align: center;
    font-size: 13px;
    padding: 18px 0;
  }
  .queue {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 30vh;
    overflow-y: auto;
  }
  .q {
    text-align: left;
    padding: 8px 6px;
    border-radius: var(--radius-sm);
  }
  .q b {
    display: block;
    font-size: 13.5px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .q small {
    display: block;
    font-size: 11.5px;
  }
  .vol {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--muted);
    margin-top: auto;
    padding-top: 6px;
  }
  .vol input {
    flex: 1;
  }
  .hidden {
    display: none;
  }
  .spin {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 2px solid rgba(4, 18, 14, 0.35);
    border-top-color: #04120e;
    animation: rot 0.8s linear infinite;
  }
  @keyframes rot {
    to {
      transform: rotate(360deg);
    }
  }
</style>
