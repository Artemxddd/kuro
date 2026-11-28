<script lang="ts">
  import { player } from "../lib/player.svelte";
  import { fmtTime } from "../lib/format";
  import Icon from "./Icon.svelte";
  import ArtistLink from "./ArtistLink.svelte";

  let { ontoggle, vertical = false }: { ontoggle: (p: "queue" | "lyrics" | "eq") => void; vertical?: boolean } = $props();
  import { lyrics } from "../lib/lyrics.svelte";
  import { listen } from "../lib/listen.svelte";
  import { isVisible } from "../lib/layout.svelte";
  let line = $derived(lyrics.lineAt(player.position));

  let seeking = $state<number | null>(null);
  let shown = $derived(seeking ?? player.position);
  let progress = $derived(player.duration ? (shown / player.duration) * 100 : 0);
  let vol = $derived(player.muted ? 0 : player.volume);
  let volIcon = $derived(vol === 0 ? "mute" : vol < 0.5 ? "volume-low" : "volume");

  let sleepOpen = $state(false);
  let now = $state(Date.now());
  $effect(() => {
    if (player.sleepMode !== "time") return;
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });
  let sleepLabel = $derived(
    player.sleepMode === "track" ? "после трека" : player.sleepMode === "time" ? fmtTime((player.sleepUntil - now) / 1000) : "",
  );

  function setSleep(m: "off" | "track" | number) {
    player.setSleep(m);
    sleepOpen = false;
  }
</script>

<svelte:window onclick={() => (sleepOpen = false)} />

<footer class="bar glass" class:v={vertical}>
  <div class="now">
    <div class="cover" class:spin={player.playing && !player.cover}>
      {#if player.cover}
        <img src={player.cover} alt="" />
      {:else}
        <Icon name="music" size={20} />
      {/if}
    </div>
    {#if player.current}
      <div class="meta">
        <b>{player.current.title}</b>
        <small><ArtistLink artist={player.current.artist} artistId={player.current.artistId} /></small>
        {#if line && !isVisible("lyrics")}<span class="lyric">♪ {line}</span>{/if}
      </div>
      {#if player.offline}
        <span class="offline" title="Играет из оффлайн-кэша"><Icon name="disk" size={13} /> офлайн</span>
      {/if}
      {#if player.canLike}
        <button class="icon-btn like" class:on={player.liked} title="Мне нравится (L)" onclick={() => player.toggleLike()}>
          <Icon name={player.liked ? "heart-fill" : "heart"} size={17} />
        </button>
      {/if}
    {:else}
      <div class="meta muted">Ничего не играет</div>
    {/if}
  </div>

  <div class="center">
    <div class="controls">
      <button class="icon-btn" class:active={player.shuffle} title="Перемешать (S)" onclick={() => player.toggleShuffle()}>
        <Icon name="shuffle" size={17} />
      </button>
      <button class="icon-btn" title="Предыдущий (Ctrl+←)" onclick={() => player.prev()}><Icon name="prev" size={18} /></button>
      <button class="play" title={player.playing ? "Пауза (пробел)" : "Играть (пробел)"} onclick={() => player.togglePlay()}>
        <Icon name={player.playing ? "pause" : "play"} size={20} />
      </button>
      <button class="icon-btn" title="Следующий (Ctrl+→)" onclick={() => player.next(true)}><Icon name="next" size={18} /></button>
      <button
        class="icon-btn"
        class:active={player.repeat !== "off"}
        title={player.repeat === "one" ? "Повтор трека (R)" : player.repeat === "all" ? "Повтор списка (R)" : "Повтор выключен (R)"}
        onclick={() => player.cycleRepeat()}>
        <Icon name={player.repeat === "one" ? "repeat-one" : "repeat"} size={17} />
      </button>
    </div>
    <div class="seek">
      <span>{fmtTime(shown)}</span>
      <input
        type="range"
        min="0"
        max={player.duration || 0}
        step="0.1"
        value={shown}
        style="--fill: {progress}%"
        oninput={(e) => (seeking = +e.currentTarget.value)}
        onchange={(e) => { player.seek(+e.currentTarget.value); seeking = null; }} />
      <span>{fmtTime(player.duration)}</span>
    </div>
  </div>

  <div class="right">
    <div class="sleep-wrap">
      <button
        class="icon-btn"
        class:active={player.sleepMode !== "off"}
        title="Таймер сна"
        onclick={(e) => { e.stopPropagation(); sleepOpen = !sleepOpen; }}>
        <Icon name="moon" size={17} />
      </button>
      {#if sleepLabel}<span class="sleep-left">{sleepLabel}</span>{/if}
      {#if sleepOpen}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="menu glass" onclick={(e) => e.stopPropagation()}>
          <div class="menu-title">Остановить музыку</div>
          {#each [15, 30, 45, 60, 90] as m (m)}
            <button onclick={() => setSleep(m)}>Через {m} минут</button>
          {/each}
          <button onclick={() => setSleep("track")}>После этого трека</button>
          {#if player.sleepMode !== "off"}
            <button class="off" onclick={() => setSleep("off")}>Выключить таймер</button>
          {/if}
        </div>
      {/if}
    </div>
    <button class="icon-btn" class:active={isVisible("lyrics")} title="Текст песни (T)" onclick={() => ontoggle("lyrics")}>
      <Icon name="mic" size={17} />
    </button>
    <button
      class="icon-btn"
      class:active={listen.open}
      title="Режим слушания: обложка и текст песни (F)"
      onclick={() => listen.toggle()}>
      <Icon name="expand" size={16} />
    </button>
    <button class="icon-btn" class:active={isVisible("eq")} title="Эквалайзер (E)" onclick={() => ontoggle("eq")}>
      <Icon name="eq" size={17} />
    </button>
    <button class="icon-btn" class:active={isVisible("queue")} title="Очередь (Q)" onclick={() => ontoggle("queue")}>
      <Icon name="queue" size={18} />
    </button>
    <button class="icon-btn" title="Без звука (M)" onclick={() => player.toggleMute()}><Icon name={volIcon} size={18} /></button>
    <input
      class="vol"
      type="range"
      min="0"
      max="1"
      step="0.01"
      value={vol}
      style="--fill: {vol * 100}%"
      onwheel={(e) => { e.preventDefault(); player.setVolume(player.volume + (e.deltaY < 0 ? 0.05 : -0.05)); }}
      oninput={(e) => player.setVolume(+e.currentTarget.value)} />
    <span class="vol-num muted">{Math.round(vol * 100)}</span>
  </div>
  {#if player.error}
    <div class="error">{player.error}</div>
  {/if}
</footer>

<style>
  .bar {
    position: relative;
    height: 100%;
    width: 100%;
    flex-shrink: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(320px, 1.4fr) minmax(0, 1fr);
    align-items: center;
    gap: 16px;
    padding: 0 18px;
    border-radius: calc(var(--radius) + 4px);
    min-width: 0;
  }
  /* В боковой зоне панель плеера становится вертикальной */
  .bar.v {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto auto auto;
    align-content: center;
    justify-items: stretch;
    gap: 10px;
    padding: 12px;
  }
  .bar.v .right {
    justify-content: flex-start;
    flex-wrap: wrap;
  }
  .bar.v .cover {
    width: 44px;
    height: 44px;
  }
  .now {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .cover {
    width: 56px;
    height: 56px;
    flex-shrink: 0;
    border-radius: var(--radius-sm);
    background: var(--panel-2);
    display: grid;
    place-items: center;
    color: var(--muted);
    overflow: hidden;
    box-shadow: 0 6px 20px color-mix(in srgb, var(--accent) calc(var(--glow) * 30%), transparent);
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .meta {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .meta b,
  .meta small {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta b {
    font-weight: 700;
  }
  .meta small {
    color: var(--muted);
  }
  .lyric {
    font-size: 12px;
    color: var(--accent);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Метка у трека, который играет с диска */
  .offline {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--accent);
    padding: 2px 8px;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--accent) 40%, transparent);
    white-space: nowrap;
  }
  .like.on {
    color: var(--accent);  }
  .center {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .play {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    background: var(--grad);
    background-size: 200% 100%;
    animation: shimmer calc(6s * var(--anim)) linear infinite;
    color: #fff;
    display: grid;
    place-items: center;
    transition: transform 0.12s;
    box-shadow: 0 6px 22px color-mix(in srgb, var(--accent) calc(var(--glow) * 45%), transparent);
  }
  .play:hover {
    transform: scale(1.07);
  }
  .play:active {
    transform: scale(0.95);
  }
  .seek {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 12px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .seek input {
    flex: 1;
  }
  .right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
  }
  .vol {
    width: 110px;
    margin-left: 4px;
  }
  .vol-num {
    width: 28px;
    text-align: right;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .sleep-wrap {
    position: relative;
    display: flex;
    align-items: center;
  }
  .sleep-left {
    font-size: 11px;
    color: var(--accent);
    font-variant-numeric: tabular-nums;
    margin-right: 4px;
  }
  .menu {
    position: absolute;
    bottom: 46px;
    right: 0;
    z-index: 30;
    min-width: 200px;
    padding: 6px;
    border-radius: var(--radius);
    background: var(--glass-strong);
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.45);
  }
  .menu-title {
    font-size: 12px;
    color: var(--muted);
    padding: 6px 10px;
  }
  .menu button {
    display: block;
    width: 100%;
    text-align: left;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
  }
  .menu button:hover {
    background: var(--panel-2);
  }
  .menu .off {
    color: var(--danger);
  }
  .error {
    position: absolute;
    left: 50%;
    top: -42px;
    transform: translateX(-50%);
    background: var(--danger);
    color: #fff;
    padding: 6px 14px;
    border-radius: var(--radius-sm);
    font-size: 13px;
    max-width: 70%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  @media (max-width: 1100px) {
    .vol,
    .vol-num {
      display: none;
    }
  }
</style>
