<script lang="ts">
  import { tick } from "svelte";
  import { player } from "../lib/player.svelte";
  import { lyrics, type LyricsSource } from "../lib/lyrics.svelte";
  import Spectrum from "./Spectrum.svelte";
  import Icon from "./Icon.svelte";
  import { panelIn, panelOut } from "../lib/anim";

  let { onclose }: { onclose: () => void } = $props();

  let box: HTMLDivElement;
  let follow = $state(true);
  let active = $derived(lyrics.indexAt(player.position));

  $effect(() => {
    lyrics.load(player.current);
  });

  // Текущая строка держится в центре, пока пользователь сам не листает текст
  $effect(() => {
    const i = active;
    if (!follow || i < 0 || !box) return;
    tick().then(() => {
      const el = box.querySelector<HTMLElement>(`[data-i="${i}"]`);
      if (!el) return;
      // Скроллим сам список, а не через scrollIntoView: тот дёргает и родителей
      const top = el.offsetTop - (box.clientHeight - el.clientHeight) / 2;
      box.scrollTo({ top: Math.max(0, top), behavior: "smooth" });
    });
  });

  let userScrollTimer: ReturnType<typeof setTimeout> | undefined;
  function onWheel() {
    follow = false;
    clearTimeout(userScrollTimer);
    userScrollTimer = setTimeout(() => (follow = true), 4000);
  }

  /** Смена источника: ищем заново только в выбранном */
  async function pickSource(e: Event) {
    const value = (e.currentTarget as HTMLSelectElement).value as LyricsSource;
    lyrics.source = value;
    await lyrics.reload(player.current);
  }

  async function retry() {
    await lyrics.reload(player.current);
  }
</script>

<aside class="panel glass" in:panelIn out:panelOut>
  <header>
    <div>
      <h2>Текст</h2>
      {#if lyrics.current?.source}<small class="muted">Источник: {lyrics.current.source}</small>{/if}
    </div>
    <div class="hbtns">
      <select class="src" value={lyrics.source} onchange={pickSource} title="Где искать текст">
        {#each lyrics.sources as s (s.id)}
          <option value={s.id}>{s.name}</option>
        {/each}
      </select>
      <button class="icon-btn" title="Искать заново" disabled={lyrics.loading} onclick={retry}>
        <Icon name="refresh" size={15} />
      </button>
      <button class="icon-btn" title="Закрыть (T)" onclick={onclose}><Icon name="x" size={16} /></button>
    </div>
  </header>

  <div class="viz"><Spectrum bars={36} height={34} mirror /></div>

  <div class="text" bind:this={box} onwheel={onWheel}>
    {#if !player.current}
      <p class="muted empty">Включи трек, и здесь появится его текст.</p>
    {:else if lyrics.loading}
      <p class="muted empty">Ищу текст…</p>
    {:else if lyrics.current?.lines}
      <div class="pad"></div>
      {#each lyrics.current.lines as l, i (i)}
        <button
          class="line"
          class:active={i === active}
          class:past={i < active}
          data-i={i}
          title="Перейти к этому месту"
          onclick={() => player.seek(l.t)}>
          {l.text || "♪"}
        </button>
      {/each}
      <div class="pad"></div>
    {:else if lyrics.current?.plain}
      <pre class="plain">{lyrics.current.plain}</pre>
    {:else}
      <div class="empty">
        <p class="muted">Текст для этого трека не нашёлся.</p>
        {#if lyrics.current?.tried?.length}
          <small class="muted tried">Проверено: {lyrics.current.tried.join(", ")}</small>
        {/if}
        <button class="btn" onclick={retry}><Icon name="refresh" size={14} /> Поискать ещё раз</button>
        <button class="btn" onclick={() => { lyrics.source = "genius"; lyrics.reload(player.current); }}>
          <Icon name="globe" size={14} /> Поискать на Genius
        </button>
      </div>
    {/if}
  </div>
  {#if !follow && lyrics.current?.lines}
    <button class="btn back" onclick={() => (follow = true)}>К текущей строке</button>
  {/if}
</aside>

<style>
  .panel {
    width: 100%;
    height: 100%;
    border-radius: calc(var(--radius) + 4px);
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 10px 10px;
    min-height: 0;
    position: relative;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    padding: 0 6px;
  }
  .hbtns {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .src {
    height: 28px;
    border-radius: 99px;
    background: var(--panel-2);
    color: var(--text);
    border: 1px solid var(--line);
    font-size: 12px;
    padding: 0 8px;
    cursor: pointer;
  }
  .src:hover {
    border-color: var(--accent);
    color: var(--accent);
  }
  h2 {
    margin: 0 0 2px;
    font-size: 17px;
  }
  small {
    font-size: 11.5px;
  }
  .viz {
    padding: 0 6px;
    opacity: 0.7;
  }
  .text {
    position: relative;
    flex: 1;
    overflow-y: auto;
    padding: 0 8px;
    mask-image: linear-gradient(to bottom, transparent, black 12%, black 88%, transparent);
  }
  .pad {
    height: 40%;
  }
  .line {
    display: block;
    width: 100%;
    text-align: left;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    font-family: var(--font-head);
    font-size: 19px;
    font-weight: 600;
    line-height: 1.35;
    color: var(--muted);
    opacity: 0.55;
    transition: color 0.3s, opacity 0.3s, transform 0.3s;
    transform-origin: left center;
  }
  .line:hover {
    opacity: 0.9;
    background: var(--panel);
  }
  .line.past {
    opacity: 0.35;
  }
  .line.active {
    opacity: 1;
    color: transparent;
    background-image: linear-gradient(90deg, var(--text), var(--accent), var(--accent2), var(--text));
    background-size: 300% 100%;
    background-clip: text;
    -webkit-background-clip: text;
    animation: flow calc(4s * var(--anim)) linear infinite;
    transform: scale(1.04);
  }
  @keyframes flow {
    to {
      background-position: -300% 0;
    }
  }
  .plain {
    white-space: pre-wrap;
    font-family: var(--font);
    font-size: 15px;
    line-height: 1.7;
    margin: 12px 4px;
  }
  .empty {
    padding: 30px 8px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
  }
  .tried {
    opacity: 0.75;
    line-height: 1.5;
  }
  .back {
    position: absolute;
    bottom: 18px;
    left: 50%;
    transform: translateX(-50%);
    font-size: 12.5px;
    padding: 7px 14px;
    background: var(--glass-strong);
  }
</style>
