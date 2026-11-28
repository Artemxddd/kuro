<script lang="ts">
  import type { PlayerCommand, PlayerState, WidgetSettings } from "../lib/types";
  import { fmtTime } from "../lib/format";
  import Icon from "./Icon.svelte";

  let {
    state: ps,
    ws,
    accent,
    accent2,
    font,
    oncommand,
    onopen,
    onclose,
    onpin,
    ondisable,
    draggable = false,
  }: {
    state: PlayerState | null;
    ws: WidgetSettings;
    accent: string;
    accent2: string;
    font: string;
    oncommand: (c: PlayerCommand) => void;
    onopen?: () => void;
    onclose?: () => void;
    onpin?: () => void;
    ondisable?: () => void;
    draggable?: boolean;
  } = $props();

  let layout = $derived(ws.layout ?? "classic");
  let asking = $state(false);

  let compact = $derived(ws.height < 104 || ws.style === "minimal");
  let withCover = $derived(ws.showCover && ws.style !== "minimal");
  let progress = $derived(ps && ps.duration ? Math.min(100, (ps.position / ps.duration) * 100) : 0);
  let vol = $derived(ps ? (ps.muted ? 0 : ps.volume) : 0);
  let volIcon = $derived(vol === 0 ? "mute" : vol < 0.5 ? "volume-low" : "volume");
  let drag = $derived(draggable ? "" : undefined);

  function seekTo(e: MouseEvent) {
    if (!ps?.duration) return;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    oncommand({ action: "seek", value: ((e.clientX - r.left) / r.width) * ps.duration });
  }

  // Колесо мыши над виджетом меняет громкость
  function onWheel(e: WheelEvent) {
    if (!ps) return;
    e.preventDefault();
    oncommand({ action: "volume", value: ps.volume + (e.deltaY < 0 ? 0.05 : -0.05) });
  }
</script>

{#snippet winBtns()}
  <div class="win">
    {#if ps?.canLike}
      <button class:on={ps.liked} title="Мне нравится" onclick={() => oncommand({ action: "toggle-like" })}>
        <Icon name={ps.liked ? "heart-fill" : "heart"} size={13} />
      </button>
    {/if}
    {#if onpin}
      <button class:on={ws.pinned} title={ws.pinned ? "Открепить" : "Закрепить (не прятать)"} onclick={onpin}><Icon name="pin" size={13} /></button>
    {/if}
    {#if onopen}<button title="Открыть плеер" onclick={onopen}><Icon name="expand" size={13} /></button>{/if}
    {#if ondisable}<button title="Больше не показывать виджет" onclick={() => (asking = true)}><Icon name="eye-off" size={13} /></button>{/if}
    {#if onclose}<button title="Скрыть виджет" onclick={onclose}><Icon name="x" size={14} /></button>{/if}
  </div>
{/snippet}

{#snippet progressBar(times: boolean)}
  <div class="progress-wrap">
    {#if times}<span>{fmtTime(ps?.position ?? 0)}</span>{/if}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="progress" onclick={seekTo}><i style="width: {progress}%"></i></div>
    {#if times}<span>{fmtTime(ps?.duration ?? 0)}</span>{/if}
  </div>
{/snippet}

{#snippet controls(full: boolean, small: boolean)}
  <div class="controls">
    {#if full}
      <button class:on={ps?.shuffle} title="Перемешать" onclick={() => oncommand({ action: "toggle-shuffle" })}>
        <Icon name="shuffle" size={15} />
      </button>
    {/if}
    <button title="Предыдущий" onclick={() => oncommand({ action: "prev" })}><Icon name="prev" size={16} /></button>
    <button class="play" title="Пауза / играть" onclick={() => oncommand({ action: "play-pause" })}>
      <Icon name={ps?.playing ? "pause" : "play"} size={small ? 14 : 16} />
    </button>
    <button title="Следующий" onclick={() => oncommand({ action: "next" })}><Icon name="next" size={16} /></button>
    {#if full}
      <button
        class:on={ps && ps.repeat !== "off"}
        title={ps?.repeat === "one" ? "Повтор трека" : ps?.repeat === "all" ? "Повтор списка" : "Повтор выключен"}
        onclick={() => oncommand({ action: "toggle-repeat" })}>
        <Icon name={ps?.repeat === "one" ? "repeat-one" : "repeat"} size={15} />
      </button>
    {/if}
    {#if full && ws.showVolume}
      <div class="vol">
        <button title="Без звука" onclick={() => oncommand({ action: "toggle-mute" })}><Icon name={volIcon} size={15} /></button>
        <input
          type="range"
          min="0"
          max="1"
          step="0.01"
          value={vol}
          style="--fill: {vol * 100}%"
          oninput={(e) => oncommand({ action: "volume", value: +e.currentTarget.value })} />
      </div>
    {/if}
  </div>
{/snippet}

{#snippet meta(lyricOk: boolean)}
  <div class="meta" data-tauri-drag-region={drag}>
    <b data-tauri-drag-region={drag}>{ps?.track?.title ?? "Ничего не играет"}</b>
    {#if ps?.track}
      {#if ws.showLyrics && ps.lyric && lyricOk}
        {#key ps.lyric}
          <small class="lyric" data-tauri-drag-region={drag}>♪ {ps.lyric}</small>
        {/key}
      {:else}
        <small data-tauri-drag-region={drag}>{ps.track.artist || "Неизвестный исполнитель"}</small>
      {/if}
    {/if}
  </div>
{/snippet}

{#snippet coverImg(size: number)}
  {#if ps?.cover}
    <img src={ps.cover} alt="" draggable="false" />
  {:else}
    <Icon name="music" size={size} />
  {/if}
{/snippet}

<div
  class="card s-{ws.style} l-{layout}"
  class:compact={layout === "classic" && compact}
  class:playing={ps?.playing}
  style="--accent: {accent}; --accent2: {accent2}; --op: {ws.opacity}; --r: {layout === 'pill' ? '999px' : ws.radius + 'px'}; font-family: {font}"
  data-tauri-drag-region={drag}
  onwheel={onWheel}
  role="region"
  aria-label="Мини-плеер">
  {#if ws.style === "aurora"}<div class="aurora" data-tauri-drag-region={drag}></div>{/if}

  {#if layout === "cover"}
    <!-- Обложка во всю карточку, поверх неё текст и кнопки -->
    <div class="full-cover" data-tauri-drag-region={drag} ondblclick={onopen} role="presentation">{@render coverImg(40)}</div>
    <div class="shade" data-tauri-drag-region={drag}></div>
    <div class="over-top">{@render winBtns()}</div>
    <div class="over-bottom" data-tauri-drag-region={drag}>
      {@render meta(true)}
      {@render progressBar(false)}
      {@render controls(ws.width >= 240, false)}
    </div>
  {:else if layout === "vertical"}
    <div class="v-top">{@render winBtns()}</div>
    <div class="v-cover" data-tauri-drag-region={drag} ondblclick={onopen} role="presentation">{@render coverImg(36)}</div>
    {@render meta(true)}
    {@render progressBar(true)}
    {@render controls(true, false)}
  {:else if layout === "pill"}
    <!-- Капсула: пластинка крутится, пока играет музыка -->
    <div class="disc" class:spin={ps?.playing} data-tauri-drag-region={drag} ondblclick={onopen} role="presentation">{@render coverImg(16)}</div>
    {@render meta(ws.width >= 320)}
    {@render controls(false, true)}
    {#if ondisable || onclose}
      <div class="pill-x">
        {#if ondisable}<button title="Больше не показывать виджет" onclick={() => (asking = true)}><Icon name="eye-off" size={13} /></button>{/if}
        {#if onclose}<button title="Скрыть" onclick={onclose}><Icon name="x" size={13} /></button>{/if}
      </div>
    {/if}
    <i class="pill-progress" style="width: {progress}%"></i>
  {:else}
    {#if withCover}
      <div class="cover" data-tauri-drag-region={drag} ondblclick={onopen} role="presentation">{@render coverImg(compact ? 16 : 22)}</div>
    {/if}
    <div class="body" data-tauri-drag-region={drag}>
      <div class="top" data-tauri-drag-region={drag}>
        {@render meta(!compact)}
        {#if !compact}{@render winBtns()}{/if}
      </div>
      {#if !compact}{@render progressBar(true)}{/if}
      {@render controls(!compact, compact)}
    </div>
    {#if compact && (ondisable || onclose)}
      <div class="pill-x">
        {#if ondisable}<button title="Больше не показывать виджет" onclick={() => (asking = true)}><Icon name="eye-off" size={13} /></button>{/if}
        {#if onclose}<button title="Скрыть" onclick={onclose}><Icon name="x" size={13} /></button>{/if}
      </div>
    {/if}
  {/if}

  {#if asking}
    <div class="ask">
      <span>Больше не показывать виджет?<small>Вернуть можно в настройках, в трее или горячей клавишей</small></span>
      <div class="ask-btns">
        <button class="no" onclick={() => (asking = false)}>Отмена</button>
        <button class="yes" onclick={() => { asking = false; ondisable?.(); }}>Отключить</button>
      </div>
    </div>
  {/if}
</div>

<style>
  /* Карточка не зависит от общих стилей приложения: окно виджета их не загружает */
  .card,
  .card :global(*) {
    box-sizing: border-box;
  }
  .card button {
    font: inherit;
    color: inherit;
    background: none;
    border: none;
    padding: 0;
    margin: 0;
    cursor: pointer;
    outline: none;
    -webkit-appearance: none;
    appearance: none;
  }
  .card button:focus-visible {
    box-shadow: 0 0 0 2px var(--accent);
  }
  .card {
    --fg: #f2f1fa;
    --fg-2: rgba(242, 241, 250, 0.62);
    --btn: rgba(255, 255, 255, 0.09);
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    gap: 12px;
    padding: 12px;
    border-radius: var(--r);
    color: var(--fg);
    overflow: hidden;
    user-select: none;
    isolation: isolate;
  }
  .s-glass {
    background:
      radial-gradient(120% 140% at 0% 0%, color-mix(in srgb, var(--accent) 40%, transparent), transparent 60%),
      radial-gradient(120% 140% at 100% 100%, color-mix(in srgb, var(--accent2) 22%, transparent), transparent 60%),
      linear-gradient(135deg, rgba(28, 27, 42, var(--op)), rgba(14, 14, 22, var(--op)));
    border: 1px solid rgba(255, 255, 255, 0.1);
  }
  .s-solid {
    background: rgba(20, 20, 30, var(--op));
    border: 1px solid rgba(255, 255, 255, 0.06);
  }
  .s-minimal {
    background: rgba(10, 10, 14, var(--op));
    align-items: center;
    padding: 8px 12px;
  }
  .s-light {
    --fg: #17161f;
    --fg-2: rgba(23, 22, 31, 0.6);
    --btn: rgba(0, 0, 0, 0.06);
    background: rgba(250, 250, 253, var(--op));
    border: 1px solid rgba(0, 0, 0, 0.08);
  }
  /* Перелив: два акцентных цвета медленно перетекают друг в друга */
  .s-aurora {
    background: rgba(12, 10, 22, var(--op));
    border: 1px solid rgba(255, 255, 255, 0.12);
  }
  .aurora {
    position: absolute;
    inset: -60%;
    z-index: -1;
    background: conic-gradient(from 0deg, var(--accent), var(--accent2), var(--accent), var(--accent2), var(--accent));
    opacity: calc(var(--op) * 0.7);
    filter: blur(28px);
    animation: spin 12s linear infinite;
  }
  .s-aurora::after {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    background: rgba(8, 6, 16, 0.45);
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .compact {
    align-items: center;
  }

  .cover {
    height: 100%;
    aspect-ratio: 1;
    flex-shrink: 0;
    border-radius: calc(var(--r) * 0.6);
    background: var(--btn);
    display: grid;
    place-items: center;
    overflow: hidden;
    color: var(--fg-2);
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.3);
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    pointer-events: none;
  }
  .playing .cover img {
    animation: breathe 6s ease-in-out infinite;
  }
  @keyframes breathe {
    50% {
      transform: scale(1.06);
    }
  }
  .body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 4px;
  }
  .compact .body {
    flex-direction: row;
    align-items: center;
    gap: 10px;
  }
  .top {
    display: flex;
    gap: 6px;
    min-width: 0;
  }
  .compact .top {
    flex: 1;
  }
  .meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    line-height: 1.25;
  }
  .meta b,
  .meta small {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta b {
    font-size: 14px;
    font-weight: 700;
  }
  .meta small {
    font-size: 12px;
    color: var(--fg-2);
  }
  .meta .lyric {
    color: var(--accent);
    animation: lyric-in 0.35s ease-out;
  }
  @keyframes lyric-in {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
  .win {
    display: flex;
    gap: 1px;
    margin: -4px -4px 0 0;
    opacity: 0.55;
    transition: opacity 0.2s;
  }
  .card:hover .win {
    opacity: 1;
  }
  .win button {
    width: 24px;
    height: 24px;
    border-radius: 7px;
    display: grid;
    place-items: center;
    color: var(--fg-2);
  }
  .win button:hover {
    background: var(--btn);
    color: var(--fg);
  }
  .win button.on {
    color: var(--accent);
    opacity: 1;
  }

  .progress-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 10.5px;
    color: var(--fg-2);
    font-variant-numeric: tabular-nums;
  }
  .progress {
    flex: 1;
    height: 4px;
    border-radius: 4px;
    background: var(--btn);
    cursor: pointer;
    position: relative;
    transition: height 0.15s;
  }
  .progress:hover {
    height: 7px;
  }
  .progress::before {
    content: "";
    position: absolute;
    inset: -6px 0;
  }
  .progress i {
    display: block;
    height: 100%;
    border-radius: 4px;
    background: linear-gradient(90deg, var(--accent), var(--accent2));
    transition: width 0.4s linear;
  }

  .controls {
    display: flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
  }
  .controls > button {
    flex-shrink: 0;
    width: 30px;
    height: 30px;
    border-radius: 9px;
    display: grid;
    place-items: center;
    color: var(--fg-2);
    transition: background 0.12s, color 0.12s, transform 0.12s;
  }
  .controls > button:hover {
    background: var(--btn);
    color: var(--fg);
  }
  .controls > button:active {
    transform: scale(0.9);
  }
  .controls button.on {
    color: var(--accent);
  }
  .controls .play {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: linear-gradient(90deg, var(--accent), var(--accent2), var(--accent));
    background-size: 200% 100%;
    animation: shimmer 6s linear infinite;
    color: #fff;
    margin: 0 3px;
    box-shadow: 0 4px 16px color-mix(in srgb, var(--accent) 45%, transparent);
  }
  .controls .play:hover {
    background-size: 200% 100%;
    color: #fff;
    transform: scale(1.06);
  }
  @keyframes shimmer {
    to {
      background-position: -200% 0;
    }
  }
  .compact .controls .play {
    width: 30px;
    height: 30px;
  }
  .vol {
    flex: 1;
    justify-content: flex-end;
    display: flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
  }
  .vol button {
    width: 28px;
    height: 28px;
    border-radius: 8px;
    display: grid;
    place-items: center;
    color: var(--fg-2);
  }
  .vol input {
    flex: 1 1 70px;
    min-width: 24px;
    max-width: 84px;
    -webkit-appearance: none;
    appearance: none;
    height: 4px;
    border-radius: 4px;
    background: linear-gradient(to right, var(--accent) 0, var(--accent2) var(--fill), var(--btn) var(--fill) 100%);
    outline: none;
    cursor: pointer;
  }
  .vol input::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--fg);
  }

  /* ---------- Подтверждение «Больше не показывать» ---------- */
  .ask {
    position: absolute;
    inset: 0;
    z-index: 5;
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px 12px;
    padding: 10px 14px;
    background: rgba(10, 10, 16, 0.88);
    backdrop-filter: blur(6px);
    color: #f2f1fa;
    font-size: 13px;
    font-weight: 600;
    animation: lyric-in 0.2s ease-out;
  }
  .ask span {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .ask small {
    font-weight: 400;
    font-size: 11px;
    color: rgba(242, 241, 250, 0.6);
  }
  .ask-btns {
    display: flex;
    gap: 6px;
  }
  .ask-btns button {
    height: 28px;
    padding: 0 12px !important;
    border-radius: 99px;
    font-size: 12px;
    background: rgba(255, 255, 255, 0.1) !important;
  }
  .ask-btns .yes {
    background: linear-gradient(90deg, var(--accent), var(--accent2)) !important;
    color: #fff;
  }

  .pill-x {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 2px;
    opacity: 0;
    transition: opacity 0.2s;
  }
  .card:hover .pill-x {
    opacity: 1;
  }
  .pill-x button {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--fg-2);
  }
  .pill-x button:hover {
    background: var(--btn);
    color: var(--fg);
  }

  /* ---------- Раскладка «Обложка» ---------- */
  .l-cover {
    padding: 0;
    display: block;
  }
  .full-cover {
    position: absolute;
    inset: 0;
    z-index: -1;
    display: grid;
    place-items: center;
    background: var(--btn);
    color: var(--fg-2);
  }
  .full-cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    pointer-events: none;
  }
  .playing .full-cover img {
    animation: breathe 10s ease-in-out infinite;
  }
  .shade {
    position: absolute;
    inset: 0;
    z-index: -1;
    background: linear-gradient(to bottom, rgba(0, 0, 0, 0.35), transparent 30%, transparent 40%, rgba(6, 6, 12, 0.92));
  }
  .l-cover.s-light {
    --fg: #f2f1fa;
    --fg-2: rgba(242, 241, 250, 0.7);
    --btn: rgba(255, 255, 255, 0.14);
  }
  .over-top {
    position: absolute;
    top: 10px;
    right: 10px;
  }
  .over-top .win {
    margin: 0;
    background: rgba(0, 0, 0, 0.35);
    border-radius: 9px;
    padding: 2px;
  }
  .over-bottom {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    padding: 12px 14px 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .l-cover .meta b {
    font-size: 16px;
  }
  .l-cover .controls,
  .l-vertical .controls {
    justify-content: center;
  }
  .l-cover .vol,
  .l-vertical .vol {
    flex: 0 1 auto;
  }

  /* ---------- Вертикальная карточка ---------- */
  .l-vertical {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
    padding: 14px;
  }
  .v-top {
    position: absolute;
    top: 8px;
    right: 8px;
    z-index: 2;
  }
  .v-top .win {
    margin: 0;
    background: rgba(0, 0, 0, 0.3);
    border-radius: 9px;
    padding: 2px;
  }
  .v-cover {
    flex: 1;
    min-height: 0;
    border-radius: calc(var(--r) * 0.7);
    overflow: hidden;
    background: var(--btn);
    display: grid;
    place-items: center;
    color: var(--fg-2);
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.35);
  }
  .v-cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    pointer-events: none;
  }
  .l-vertical .meta {
    flex: 0 0 auto;
    text-align: center;
  }
  .l-vertical .meta b {
    font-size: 15px;
  }

  /* ---------- Капсула ---------- */
  .l-pill {
    align-items: center;
    gap: 10px;
    padding: 6px 10px 6px 6px;
  }
  .disc {
    height: 100%;
    aspect-ratio: 1;
    flex-shrink: 0;
    border-radius: 50%;
    overflow: hidden;
    background: var(--btn);
    display: grid;
    place-items: center;
    color: var(--fg-2);
    position: relative;
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 50%, transparent);
  }
  .disc img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    pointer-events: none;
  }
  .disc::after {
    content: "";
    position: absolute;
    width: 22%;
    height: 22%;
    border-radius: 50%;
    background: rgba(10, 10, 16, 0.85);
    box-shadow: 0 0 0 2px rgba(255, 255, 255, 0.15);
  }
  .disc.spin img {
    animation: spin 8s linear infinite;
  }
  .l-pill .meta {
    flex: 1;
  }
  .l-pill .meta b {
    font-size: 13px;
  }
  .l-pill .controls .play {
    width: 32px;
    height: 32px;
  }
  .pill-progress {
    position: absolute;
    left: 0;
    bottom: 0;
    height: 2px;
    background: linear-gradient(90deg, var(--accent), var(--accent2));
    transition: width 0.4s linear;
  }
</style>
