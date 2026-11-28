<script lang="ts">
  import { tick } from "svelte";
  import { player } from "../lib/player.svelte";
  import { lyrics } from "../lib/lyrics.svelte";
  import { listen } from "../lib/listen.svelte";
  import { speech } from "../lib/speech.svelte";
  import { fmtTime } from "../lib/format";
  import { fadeIn, fadeOut } from "../lib/anim";
  import Icon from "./Icon.svelte";
  import ArtistLink from "./ArtistLink.svelte";

  let box = $state<HTMLDivElement>();
  /** Точное время: для плавной подсветки слов */
  let pos = $state(0);
  /** Следить за текущей строкой (пользователь может листать текст сам) */
  let follow = $state(true);

  const lines = $derived(lyrics.current?.lines ?? null);
  const active = $derived(lines ? lyrics.indexAt(pos) : -1);
  const bg = $derived(player.cover ? `url("${player.cover}")` : "none");
  const progress = $derived(player.duration ? (pos / player.duration) * 100 : 0);
  const spoken = $derived(!!lyrics.current?.lines?.some((l) => l.spoken));
  /** Громкость с учётом беззвучного режима */
  const vol = $derived(player.muted ? 0 : player.volume);
  const volIcon = $derived(vol === 0 ? "mute" : vol < 0.5 ? "volume-low" : "volume");

  // Время обновляем чаще, чем приходит событие timeupdate: иначе слова «мигают»
  $effect(() => {
    let raf = 0;
    let last = 0;
    const step = (t: number) => {
      if (t - last > 40) {
        last = t;
        pos = player.live;
      }
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  });

  // Текст текущего трека должен быть загружен
  $effect(() => {
    lyrics.load(player.current);
  });

  // Текущая строка всегда в центре, пока пользователь сам не листает текст
  $effect(() => {
    const i = active;
    const list = box;
    if (!follow || i < 0 || !list) return;
    tick().then(() => {
      const el = list.querySelector<HTMLElement>(`[data-i="${i}"]`);
      if (!el) return;
      // Скроллим сам список, а не через scrollIntoView: тот дёргает и родителей
      const top = el.offsetTop - (list.clientHeight - el.clientHeight) / 2;
      list.scrollTo({ top: Math.max(0, top), behavior: "smooth" });
    });
  });

  function onWheel() {
    follow = false;
    clearTimeout(wheelTimer);
    wheelTimer = setTimeout(() => (follow = true), 4000);
  }
  let wheelTimer: ReturnType<typeof setTimeout> | undefined;

  function close() {
    listen.hide();
  }

  async function recognize() {
    await speech.recognize(player.current);
  }

  /** Горячие клавиши прямо в режиме слушания */
  function onKey(e: KeyboardEvent) {
    const target = e.target as HTMLElement | null;
    // В полях ввода клавиши принадлежат полю, а не плееру
    if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) return;
    // Пробел на кнопке нажимает саму кнопку
    if (e.key === " " && target instanceof HTMLButtonElement) return;
    const k = e.key.toLowerCase();
    if (e.key === "Escape") {
      close();
      return;
    }
    switch (k) {
      case " ":
        e.preventDefault();
        player.togglePlay();
        break;
      case "arrowright":
        e.preventDefault();
        player.seek(pos + 5);
        break;
      case "arrowleft":
        e.preventDefault();
        player.seek(pos - 5);
        break;
      case "arrowup":
        e.preventDefault();
        player.setVolume(player.volume + 0.05);
        break;
      case "arrowdown":
        e.preventDefault();
        player.setVolume(player.volume - 0.05);
        break;
      case "m":
        player.toggleMute();
        break;
      case "s":
        player.toggleShuffle();
        break;
      case "r":
        player.cycleRepeat();
        break;
      case "l":
        if (player.canLike) player.toggleLike();
        break;
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="listen" in:fadeIn out:fadeOut>
  <div class="bg" style:background-image={bg}></div>
  <div class="veil"></div>

  <header>
    <button class="icon-btn" title="Закрыть (Esc)" onclick={close}><Icon name="x" size={18} /></button>
    <div class="src muted">{lyrics.current?.source ? `Текст: ${lyrics.current.source}` : ""}</div>
    <button
      class="icon-btn"
      class:active={speech.busy}
      title={speech.ready ? "Распознать слова песни нейросетью" : "Укажите ключ API в настройках"}
      disabled={speech.busy}
      onclick={recognize}>
      <Icon name="sparkles" size={17} />
    </button>
  </header>

  <div class="stage">
    <div class="cover" class:spin={player.playing && !player.cover}>
      {#if player.cover}
        <img src={player.cover} alt="" />
      {:else}
        <Icon name="music" size={64} />
      {/if}
    </div>

    <div class="meta">
      <h1>{player.current?.title ?? "Ничего не играет"}</h1>
      <div class="artist">
        {#if player.current}
          <ArtistLink artist={player.current.artist} artistId={player.current.artistId} />
        {:else}
          <span class="muted">Включите трек</span>
        {/if}
      </div>
      <div class="tags">
        {#if player.offline}<span class="chip"><Icon name="disk" size={12} /> офлайн</span>{/if}
        {#if spoken}<span class="chip accent"><Icon name="sparkles" size={12} /> слова распознаны</span>{/if}
      </div>
    </div>
  </div>

  <div class="lyrics-wrap">
    {#if lyrics.loading}
      <p class="muted center-note">Ищу текст песни…</p>
    {:else if lines}
      <div class="lyrics" bind:this={box} onwheel={onWheel}>
        <div class="pad"></div>
        {#each lines as l, i (i)}
          <button
            class="line"
            class:active={i === active}
            class:past={i < active}
            data-i={i}
            title="Перейти к этому месту"
            onclick={() => player.seek(l.t)}>
            {#if i === active && l.words?.length}
              {#each l.words as w, k (k)}
                <span class="w" class:on={w.t <= pos + 0.02}>{w.text}</span>
              {/each}
            {:else}
              {l.text || "♪"}
            {/if}
          </button>
        {/each}
        <div class="pad"></div>
      </div>
      <p class="hint muted">Нажмите на строку — трек перейдёт к этому месту</p>
    {:else if lyrics.current?.plain}
      <pre class="plain">{lyrics.current.plain}</pre>
    {:else}
      <p class="muted center-note">Для этого трека нет синхронизированного текста.<br />Распознайте слова нейросетью — и подсветка пойдёт по словам.</p>
    {/if}
    {#if speech.error}
      <p class="speech-error">{speech.error}</p>
    {/if}
  </div>

  <div class="controls">
    <div class="seek">
      <span>{fmtTime(pos)}</span>
      <div
        class="bar"
        role="slider"
        tabindex="0"
        aria-label="Позиция в треке"
        aria-valuemin={0}
        aria-valuemax={Math.round(player.duration)}
        aria-valuenow={Math.round(pos)}
        onkeydown={(e) => {
          e.stopPropagation();
          if (e.key === "ArrowRight") player.seek(pos + 5);
          if (e.key === "ArrowLeft") player.seek(pos - 5);
        }}
        onclick={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          player.seek(((e.clientX - r.left) / r.width) * player.duration);
        }}>
        <i style="width: {progress}%"></i>
      </div>
      <span>{fmtTime(player.duration)}</span>
    </div>
    <div class="btns">
      <button class="icon-btn" class:active={player.shuffle} title="Перемешать (S)" onclick={() => player.toggleShuffle()}>
        <Icon name="shuffle" size={18} />
      </button>
      <button class="icon-btn" title="Предыдущий" onclick={() => player.prev()}><Icon name="prev" size={20} /></button>
      <button class="play" title={player.playing ? "Пауза (пробел)" : "Играть (пробел)"} onclick={() => player.togglePlay()}>
        <Icon name={player.playing ? "pause" : "play"} size={22} />
      </button>
      <button class="icon-btn" title="Следующий" onclick={() => player.next(true)}><Icon name="next" size={20} /></button>
      <button
        class="icon-btn"
        class:active={player.repeat !== "off"}
        title={player.repeat === "one" ? "Повтор трека (R)" : player.repeat === "all" ? "Повтор списка (R)" : "Повтор выключен (R)"}
        onclick={() => player.cycleRepeat()}>
        <Icon name={player.repeat === "one" ? "repeat-one" : "repeat"} size={18} />
      </button>
    </div>

    <div class="extras">
      {#if player.canLike}
        <button class="icon-btn like" class:on={player.liked} title="Мне нравится (L)" onclick={() => player.toggleLike()}>
          <Icon name={player.liked ? "heart-fill" : "heart"} size={17} />
        </button>
      {/if}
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
  </div>
</div>

<style>
  .listen {
    position: fixed;
    inset: 0;
    z-index: 500;
    display: flex;
    flex-direction: column;
    background: #07070d;
    overflow: hidden;
  }
  .bg {
    position: absolute;
    inset: -10%;
    background-size: cover;
    background-position: center;
    filter: blur(70px) saturate(1.4);
    opacity: 0.32;
    transform: scale(1.15);
  }
  .veil {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(120% 80% at 50% 0%, transparent, rgba(4, 4, 10, 0.72) 70%),
      linear-gradient(to bottom, rgba(4, 4, 10, 0.55), rgba(4, 4, 10, 0.88));
  }
  header {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 16px;
    flex-shrink: 0;
  }
  .src {
    font-size: 12px;
    letter-spacing: 0.02em;
  }
  .stage {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
    padding: 4px 20px 10px;
    flex-shrink: 0;
  }
  .cover {
    width: min(26vh, 280px);
    height: min(26vh, 280px);
    border-radius: calc(var(--radius) + 6px);
    overflow: hidden;
    display: grid;
    place-items: center;
    color: var(--muted);
    background: var(--panel-2);
    box-shadow:
      0 24px 60px rgba(0, 0, 0, 0.55),
      0 0 0 1px color-mix(in srgb, var(--accent) calc(var(--glow) * 26%), transparent);
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .meta {
    text-align: center;
    max-width: 640px;
  }
  h1 {
    margin: 0;
    font-size: clamp(18px, 2.6vh, 26px);
    line-height: 1.2;
  }
  .artist {
    margin-top: 3px;
    font-size: 14px;
    color: var(--muted);
  }
  .tags {
    display: flex;
    gap: 6px;
    justify-content: center;
    margin-top: 8px;
    flex-wrap: wrap;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    padding: 2px 9px;
    border-radius: 999px;
    background: var(--panel-2);
    color: var(--muted);
  }
  .chip.accent {
    color: var(--accent);
    border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
  }
  .lyrics-wrap {
    position: relative;
    flex: 1;
    min-height: 140px;
    display: flex;
    flex-direction: column;
    padding: 0 20px;
  }
  .lyrics {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    text-align: center;
    mask-image: linear-gradient(to bottom, transparent, black 14%, black 82%, transparent);
    scrollbar-width: none;
  }
  .lyrics::-webkit-scrollbar {
    display: none;
  }
  .pad {
    height: 34%;
  }
  .line {
    display: block;
    width: 100%;
    max-width: 760px;
    margin: 0 auto;
    text-align: center;
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    font-family: var(--font-head);
    font-size: clamp(15px, 2.1vh, 21px);
    font-weight: 600;
    line-height: 1.4;
    color: var(--muted);
    opacity: 0.4;
    transition: opacity 0.35s, color 0.35s, transform 0.35s;
  }
  .line:hover {
    opacity: 0.85;
    background: var(--panel);
  }
  .line.past {
    opacity: 0.28;
  }
  .line.active {
    opacity: 1;
    color: var(--text);
    transform: scale(1.03);
  }
  /* Слова текущей строки: подсвеченное — спелось, остальное ещё впереди */
  .w {
    transition: color 0.18s, text-shadow 0.18s;
    color: var(--muted);
  }
  .w.on {
    color: var(--text);
  }
  .line.active .w.on {
    color: var(--accent);
    text-shadow: 0 0 18px color-mix(in srgb, var(--accent) 45%, transparent);
  }
  .plain {
    flex: 1;
    overflow-y: auto;
    margin: 0 auto;
    max-width: 760px;
    white-space: pre-wrap;
    text-align: center;
    font-size: 16px;
    line-height: 1.8;
    color: var(--muted);
  }
  .center-note {
    margin: auto;
    text-align: center;
    line-height: 1.7;
  }
  .hint {
    text-align: center;
    font-size: 11.5px;
    margin: 6px 0 0;
    flex-shrink: 0;
  }
  .speech-error {
    text-align: center;
    color: var(--danger);
    font-size: 12.5px;
    margin: 6px 0 0;
  }
  .controls {
    position: relative;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 10px 20px 16px;
  }
  .seek {
    display: flex;
    align-items: center;
    gap: 10px;
    width: min(720px, 100%);
    font-size: 11.5px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .seek .bar {
    flex: 1;
    height: 4px;
    border-radius: 4px;
    background: var(--panel-3);
    cursor: pointer;
    overflow: hidden;
  }
  .seek .bar i {
    display: block;
    height: 100%;
    background: var(--grad);
    border-radius: 4px;
    transition: width 0.1s linear;
  }
  .btns {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .play {
    width: 52px;
    height: 52px;
    border-radius: 50%;
    background: var(--grad);
    background-size: 200% 100%;
    color: #fff;
    display: grid;
    place-items: center;
    box-shadow: 0 8px 26px color-mix(in srgb, var(--accent) calc(var(--glow) * 45%), transparent);
    transition: transform 0.12s;
  }
  .play:hover {
    transform: scale(1.06);
  }
  .play:active {
    transform: scale(0.95);
  }
  /* Дополнительные кнопки: лайк, беззвучный режим, громкость */
  .extras {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 2px 6px 0;
  }
  .extras .like.on {
    color: var(--accent);
  }
  .vol {
    width: 160px;
  }
  .vol-num {
    width: 30px;
    text-align: right;
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
  }
  @media (max-width: 900px) {
    .vol {
      width: 110px;
    }
  }
</style>
