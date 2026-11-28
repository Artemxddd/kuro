<script lang="ts">
  import type { Playlist, Track } from "../lib/types";
  import { player } from "../lib/player.svelte";
  import { library } from "../lib/library.svelte";
  import { yandex, ytAccount, soundcloud, spotify } from "../lib/providers/registry";
  import { fmtTime } from "../lib/format";
  import Icon from "./Icon.svelte";
  import ArtistLink from "./ArtistLink.svelte";
  import { nav } from "../lib/nav.svelte";
  import { cache } from "../lib/cache.svelte";
  import { listen } from "../lib/listen.svelte";
  import { mix } from "../lib/mix.svelte";

  let {
    tracks,
    playlist = null,
    sortable = true,
    reasons = {},
  }: { tracks: Track[]; playlist?: Playlist | null; sortable?: boolean; reasons?: Record<string, string> } = $props();

  type SortKey = "none" | "title" | "artist" | "album" | "duration";
  let sortKey = $state<SortKey>("none");
  let sortDir = $state<1 | -1>(1);

  // Отображаемый (и проигрываемый) порядок
  let shown = $derived.by(() => {
    if (sortKey === "none") return tracks;
    const k = sortKey;
    return [...tracks].sort((a, b) =>
      k === "duration" ? (a.duration - b.duration) * sortDir : String(a[k]).localeCompare(String(b[k]), "ru") * sortDir,
    );
  });

  // ---------- Мультивыбор ----------
  /** Ключи выбранных треков */
  let selected = $state<string[]>([]);
  /** Открыт ли выбор плейлиста для выбранных треков */
  let pickPlaylist = $state(false);
  /** Имя нового плейлиста для выбранных треков */
  let bulkName = $state("");

  const keyOf = (t: Track) => `${t.providerId}:${t.id}`;

  /** Выбранные треки (в порядке показа) */
  let picked = $derived(tracks.filter((t) => selected.includes(keyOf(t))));

  function toggleSelect(t: Track, e?: Event) {
    e?.stopPropagation();
    const k = keyOf(t);
    selected = selected.includes(k) ? selected.filter((x) => x !== k) : [...selected, k];
  }

  /** Выбрать все или снять выделение */
  function toggleAll() {
    const all = shown.map(keyOf);
    const same = all.length > 0 && all.every((k) => selected.includes(k));
    selected = same ? [] : all;
  }

  /** Все ли треки на экране выбраны */
  let allSelected = $derived(shown.length > 0 && shown.every((t) => selected.includes(keyOf(t))));

  // ---------- Выделение перетаскиванием ----------
  // Как в проводнике: зажал ЛКМ на строке — потянул вверх или вниз — выделился
  // весь ряд. Кнопок-галочек у каждого трека нет, они только мешали.
  /** Список, по которому идёт выделение (нужен для прокрутки) */
  let listEl: HTMLElement | null = $state(null);

  /** Строка, с которой начали выделять */
  let dragFrom = $state<number | null>(null);
  /** Строка, до которой выделили */
  let dragTo = $state<number | null>(null);
  /** Идёт ли перетаскивание (уже сдвинули мышь) */
  let dragging = $state(false);
  /** Опора для Shift+клика — последняя выделенная строка */
  let anchor = $state<number | null>(null);
  /** Куда нажали в начале перетаскивания */
  let grabAt = { x: 0, y: 0 };
  /** Последняя позиция указателя — для автопрокрутки */
  let lastAt = { x: 0, y: 0 };
  /** Номер кадра автопрокрутки */
  let autoRaf = 0;
  /** Направление автопрокрутки: -1 вверх, 1 вниз, 0 — не скроллим */
  let autoDir = 0;
  /** Клик, который случился после перетаскивания, надо заглохнуть */
  let suppressClick = false;

  /** Индекс строки под точкой (по элементу, который там реально лежит) */
  function indexAt(x: number, y: number): number | null {
    const el = document.elementFromPoint(x, y) as HTMLElement | null;
    const row = el?.closest?.(".row") as HTMLElement | null;
    if (!row) return null;
    const raw = row.getAttribute("data-i");
    if (raw == null) return null;
    const n = Number(raw);
    return Number.isFinite(n) ? n : null;
  }

  /** Прокручиваемый контейнер вокруг списка */
  function scrollHost(): HTMLElement | null {
    let n = listEl?.parentElement ?? null;
    while (n) {
      const oy = getComputedStyle(n).overflowY;
      if (oy === "auto" || oy === "scroll") return n;
      n = n.parentElement;
    }
    return null;
  }

  /** Выделить непрерывный отрезок строк */
  function applyRange(a: number, b: number) {
    const lo = Math.max(0, Math.min(a, b));
    const hi = Math.min(shown.length - 1, Math.max(a, b));
    if (hi < lo) {
      selected = [];
      return;
    }
    selected = shown.slice(lo, hi + 1).map(keyOf);
  }

  function onListPointerDown(e: PointerEvent) {
    if (e.button !== 0) return;
    // Кнопки действий (играть, лайк, меню) живут своей жизнью: с них не
    // начинаем выделение, иначе случайное движение мыши съедало бы нажатие
    const btn = (e.target as HTMLElement)?.closest?.("button");
    if (btn && btn.matches(".play, .icon-btn")) return;
    const i = indexAt(e.clientX, e.clientY);
    if (i == null) return;
    dragFrom = i;
    dragTo = i;
    dragging = false;
    grabAt = { x: e.clientX, y: e.clientY };
    lastAt = { x: e.clientX, y: e.clientY };
  }

  function onListPointerMove(e: PointerEvent) {
    if (dragFrom == null) return;
    lastAt = { x: e.clientX, y: e.clientY };
    if (!dragging) {
      // Пока мышь не сдвинулась — это обычный клик, а не выделение
      if (Math.abs(e.clientY - grabAt.y) < 5 && Math.abs(e.clientX - grabAt.x) < 5) return;
      dragging = true;
      // Захват указателя берём только теперь: если взять его сразу на
      // нажатии, браузер отправит click списку, а не кнопке под курсором,
      // и кнопка «Играть» перестанет работать
      try {
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      } catch {
        /* указатель мог уже отпуститься */
      }
    }
    e.preventDefault();
    const i = indexAt(e.clientX, e.clientY);
    if (i != null && i !== dragTo) {
      dragTo = i;
      applyRange(dragFrom, i);
    }
    trackAutoScroll(e.clientY);
  }

  function onListPointerUp(e: PointerEvent) {
    if (dragFrom == null) return;
    const wasDrag = dragging;
    const from = dragFrom;
    dragFrom = null;
    dragTo = null;
    dragging = false;
    stopAutoScroll();
    if (wasDrag) {
      anchor = from;
      // клик, который придёт после отпускания, не должен нажать кнопку под курсором
      suppressClick = true;
      return;
    }
    // Движения не было — это клик по строке
    const i = indexAt(e.clientX, e.clientY);
    if (i == null) return;
    if (e.ctrlKey || e.metaKey) {
      toggleSelect(shown[i]);
      anchor = i;
      return;
    }
    if (e.shiftKey && anchor != null) {
      applyRange(anchor, i);
      return;
    }
  }

  function onListPointerCancel() {
    dragFrom = null;
    dragTo = null;
    dragging = false;
    stopAutoScroll();
  }

  /** Отпустили мышь где угодно — выделение должно закрыться */
  function onWindowPointerUp() {
    if (dragFrom == null) return;
    const wasDrag = dragging;
    const from = dragFrom;
    dragFrom = null;
    dragTo = null;
    dragging = false;
    stopAutoScroll();
    if (wasDrag) {
      anchor = from;
      suppressClick = true;
    }
  }

  /** Клик после перетаскивания заглушаем — иначе нажмётся кнопка под курсором */
  function onListClickCapture(e: MouseEvent) {
    if (!suppressClick) return;
    suppressClick = false;
    e.preventDefault();
    e.stopPropagation();
  }

  /** У края списка — подкручивать, чтобы можно было выделить длинный кусок */
  function trackAutoScroll(y: number) {
    const host = scrollHost();
    if (!host) return;
    const r = host.getBoundingClientRect();
    const edge = 56;
    let dir = 0;
    if (y < r.top + edge) dir = -1;
    else if (y > r.bottom - edge) dir = 1;
    autoDir = dir;
    if (!dir) {
      stopAutoScroll();
      return;
    }
    if (!autoRaf) autoRaf = requestAnimationFrame(autoStep);
  }

  function autoStep() {
    autoRaf = 0;
    if (!dragging || !autoDir) return;
    const host = scrollHost();
    if (host) {
      host.scrollTop += autoDir * 16;
      const i = indexAt(lastAt.x, lastAt.y);
      if (i != null && i !== dragTo && dragFrom != null) {
        dragTo = i;
        applyRange(dragFrom, i);
      }
    }
    autoRaf = requestAnimationFrame(autoStep);
  }

  function stopAutoScroll() {
    autoDir = 0;
    if (autoRaf) {
      cancelAnimationFrame(autoRaf);
      autoRaf = 0;
    }
  }

  /** Играть выбранное */
  function playPicked() {
    if (!picked.length) return;
    player.playList(picked, 0);
    selected = [];
  }

  /** Отметить выбранные как «Мне нравится» */
  async function likePicked() {
    for (const t of picked) {
      if (player.isLiked(t)) continue;
      await player.setLike(t, true);
    }
    selected = [];
  }

  /** Сохранить выбранное для офлайна */
  async function cachePicked() {
    if (!picked.length) return;
    await cache.addMany(picked);
    selected = [];
  }

  /** Добавить выбранное в плейлист (у каждого сервиса — свой плейлист) */
  async function addPickedTo(pl: Playlist) {
    const mine = picked.filter((t) => t.providerId === pl.providerId);
    for (const t of mine) await library.addToPlaylist(pl, t);
    selected = [];
    pickPlaylist = false;
  }

  /** Создать плейлист и положить в него выбранное */
  async function createPickedPlaylist() {
    const name = bulkName.trim();
    if (!name || !picked.length) return;
    // Плейлист создаётся в том сервисе, где больше всего выбранных треков
    const counts = new Map<string, number>();
    for (const t of picked) counts.set(t.providerId, (counts.get(t.providerId) ?? 0) + 1);
    const providerId = [...counts.entries()].sort((a, b) => b[1] - a[1])[0]?.[0] ?? "local";
    const pl = await library.createPlaylist(name, providerId);
    if (pl) await addPickedTo(pl);
    bulkName = "";
  }

  /** Убрать выбранное из плейлиста, в котором мы находимся */
  async function removePickedFromPlaylist() {
    if (!playlist) return;
    for (const t of picked) await library.removeFromPlaylist(playlist, t);
    selected = [];
  }

  /** Убрать выбранное из общей библиотеки */
  function removePickedFromLibrary() {
    if (!picked.length) return;
    const inLibrary = picked.filter((t) => library.tracks.some((x) => x.providerId === t.providerId && x.id === t.id));
    if (inLibrary.length) library.removeTracks(inLibrary);
    selected = [];
  }

  /** Скрыть выбранное из подборки — чтобы больше не предлагалось */
  function hidePicked() {
    if (!picked.length) return;
    mix.hide(picked.map((t) => ({ id: t.id, providerId: t.providerId, title: t.title, artist: t.artist, album: t.album })));
    selected = [];
  }

  /** Часть выбранного лежит в библиотеке */
  let someInLibrary = $derived(
    picked.some((t) => library.tracks.some((x) => x.providerId === t.providerId && x.id === t.id)),
  );
  /** Часть выбранного в подборке, но не в библиотеке */
  let someOnlyMix = $derived(
    picked.some((t) => !library.tracks.some((x) => x.providerId === t.providerId && x.id === t.id)),
  );

  /** Плейлисты, в которые можно положить выбранное */
  let pickLists = $derived(
    library.playlists.filter((p) => picked.some((t) => t.providerId === p.providerId)),
  );


  function sortBy(k: SortKey) {
    if (!sortable) return;
    if (sortKey !== k) {
      sortKey = k;
      sortDir = 1;
    } else if (sortDir === 1) {
      sortDir = -1;
    } else {
      sortKey = "none";
    }
  }

  function isCurrent(t: Track) {
    return player.current?.id === t.id && player.current?.providerId === t.providerId;
  }

  // Меню действий открывается рядом с кнопкой «…», поверх всего (не обрезается прокруткой)
  let menu = $state<{ track: Track; index: number; x: number; y: number } | null>(null);
  let newName = $state("");

  function openMenu(e: MouseEvent, track: Track, index: number) {
    e.stopPropagation();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const h = 360;
    menu = {
      track,
      index,
      x: Math.min(r.right - 240, window.innerWidth - 250),
      y: r.bottom + h > window.innerHeight ? Math.max(8, r.top - h) : r.bottom + 4,
    };
  }

  async function addTo(pl: Playlist, t: Track) {
    await library.addToPlaylist(pl, t);
    menu = null;
  }

  async function newPlaylistWith(t: Track) {
    const name = newName.trim();
    if (!name) return;
    const pl = await library.createPlaylist(name, t.providerId);
    if (pl) await library.addToPlaylist(pl, t);
    newName = "";
    menu = null;
  }

  function act(fn: () => void) {
    fn();
    menu = null;
  }

  // ---------- Подобрать похожие ----------
  /** Меню выбора: эфир из похожих или похожие треки */
  let similarMenu = $state<{ track: Track; x: number; y: number } | null>(null);

  function openSimilar(e: MouseEvent, track: Track) {
    e.stopPropagation();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    similarMenu = {
      track,
      x: Math.max(8, Math.min(r.left - 40, window.innerWidth - 290)),
      y: Math.min(r.bottom + 6, window.innerHeight - 120),
    };
  }

  /** Собрать эфир из похожих на этот трек */
  async function mixSimilar(t: Track) {
    similarMenu = null;
    // Экран эфира открываем сразу: сборка идёт минуту, пусть видно, что он
    // ищет похожих
    nav.go({ kind: "mix" });
    await mix.generateSimilarTo(t);
  }

  /** Показать похожие треки — полный список, без отбора */
  async function showSimilar(t: Track) {
    similarMenu = null;
    nav.go({ kind: "mix" });
    await mix.generateSimilarTo(t, true);
  }
</script>

<svelte:window
  onclick={() => { menu = null; similarMenu = null; }}
  onpointerup={onWindowPointerUp}
  onpointercancel={onWindowPointerUp}
  onkeydown={(e) => {
    if (e.key === "Escape") { menu = null; similarMenu = null; }
    if (e.key === "Escape" && selected.length) selected = [];
  }} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="list"
  bind:this={listEl}
  onpointerdown={onListPointerDown}
  onpointermove={onListPointerMove}
  onpointerup={onListPointerUp}
  onclickcapture={onListClickCapture}
  onpointercancel={onListPointerCancel}>
  <div class="row head">
    <span class="num">#</span>
    <button class="h" class:on={sortKey === "title"} onclick={() => sortBy("title")}>
      Название {#if sortKey === "title"}{sortDir === 1 ? "↑" : "↓"}{/if}
    </button>
    <button class="h album" class:on={sortKey === "album"} onclick={() => sortBy("album")}>
      Альбом {#if sortKey === "album"}{sortDir === 1 ? "↑" : "↓"}{/if}
    </button>
    <button class="h dur" class:on={sortKey === "duration"} onclick={() => sortBy("duration")}>
      Время {#if sortKey === "duration"}{sortDir === 1 ? "↑" : "↓"}{/if}
    </button>
    <span class="selall">
      <button class="h" title={allSelected ? "Снять выделение со всех" : "Выбрать все треки"} onclick={toggleAll}>
        {allSelected ? "Снять всё" : "Выбрать всё"}
      </button>
    </span>
  </div>
  {#each shown as t, i (t.providerId + t.id)}
    {@const liked = player.isLiked(t)}
    {@const canLike =
      (t.providerId === "yandex" && !!yandex.account) ||
      (t.providerId === "ytmusic" && !!ytAccount.account) ||
      (t.providerId === "soundcloud" && !!soundcloud.account) ||
      (t.providerId === "spotify" && spotify.isConnected())}
    {@const why = reasons[`${t.providerId}:${t.id}`]}
    <div
      class="row"
      data-i={i}
      class:current={isCurrent(t)}
      class:picked={selected.includes(`${t.providerId}:${t.id}`)}
      role="button"
      tabindex="0"
      ondblclick={() => player.playList(shown, i)}
      oncontextmenu={(e) => { e.preventDefault(); openMenu(e, t, i); }}
      onkeydown={(e) => e.key === "Enter" && player.playList(shown, i)}>
      <span class="num">
        {#if isCurrent(t) && player.playing}
          <span class="bars"><i></i><i></i><i></i></span>
        {:else}
          <span class="n">{i + 1}</span>
          <button class="play" title="Играть" onclick={() => player.playList(shown, i)}><Icon name="play" size={14} /></button>
        {/if}
      </span>
      <span class="title">
        {#if t.cover}<img class="thumb" src={t.cover} alt="" loading="lazy" />{/if}
        <span class="tt">
          <b>{t.title}</b>
          <small>{#if t.providerId === "yandex"}<span class="ya">Я</span>{/if}<ArtistLink artist={t.artist} artistId={t.artistId} /></small>
          {#if why}<em class="why">{why}</em>{/if}
        </span>
      </span>
      <span class="album muted">
        {#if t.albumId}<button class="alink" onclick={(e) => { e.stopPropagation(); nav.album(t.albumId!); }} ondblclick={(e) => e.stopPropagation()}>{t.album}</button>{:else}{t.album}{/if}
      </span>
      <span class="dur muted">{t.duration ? fmtTime(t.duration) : ""}</span>
      <span class="tools" class:keep={menu?.track === t || liked || cache.has(t)}>
        {#if cache.has(t)}
          <button
            class="icon-btn cached"
            title="Сохранено для офлайна — нажми, чтобы убрать"
            onclick={() => cache.remove(t)}>
            <Icon name="check" size={15} />
          </button>
        {/if}
        {#if canLike}
          <button class="icon-btn" class:liked title={liked ? "Убрать из «Мне нравится»" : "Мне нравится"} onclick={() => player.toggleLike(t)}>
            <Icon name={liked ? "heart-fill" : "heart"} size={15} />
          </button>
        {/if}
        <button class="icon-btn" title="Подобрать похожие" onclick={(e) => openSimilar(e, t)}>
          <Icon name="sparkles" size={15} />
        </button>
        <button class="icon-btn" title="Ещё" onclick={(e) => openMenu(e, t, i)}><Icon name="more" size={16} /></button>
      </span>
    </div>
  {/each}
</div>

<!-- Панель массовых действий: появляется, когда выбраны треки -->
{#if picked.length}
  <div class="bulk">
    <span class="count">{picked.length} выбрано</span>
    <span class="hint" title="Зажми левую кнопку мыши на строке и потяни вверх или вниз — выделится ряд">зажми и потяни</span>
    <button class="b" title="Играть выбранное" onclick={playPicked}><Icon name="play" size={14} /> Играть</button>
    <div class="pick-wrap">
      <button class="b" class:active={pickPlaylist} title="Добавить в плейлист" onclick={() => (pickPlaylist = !pickPlaylist)}>
        <Icon name="list-plus" size={14} /> В плейлист
      </button>
      {#if pickPlaylist}
        <div class="picker glass">
          {#each pickLists as pl (pl.id)}
            <button onclick={() => addPickedTo(pl)}>
              <Icon name={pl.trackIds.some((id) => picked.some((t) => t.id === id && t.providerId === pl.providerId)) ? "check" : "list"} size={14} />
              {pl.name}
            </button>
          {/each}
          <form class="new" onsubmit={(e) => { e.preventDefault(); createPickedPlaylist(); }}>
            <Icon name="plus" size={14} />
            <input class="field" placeholder="Новый плейлист, Enter" bind:value={bulkName} />
          </form>
        </div>
      {/if}
    </div>
    <button class="b" title="Отметить как «Мне нравится»" onclick={likePicked}><Icon name="heart" size={14} /> Нравится</button>
    <button class="b" title="Сохранить для офлайна" onclick={cachePicked}><Icon name="download" size={14} /> Офлайн</button>
    {#if playlist}
      <button class="b" title="Убрать из этого плейлиста" onclick={removePickedFromPlaylist}>
        <Icon name="list" size={14} /> Убрать из плейлиста
      </button>
    {/if}
    {#if someInLibrary}
      <button class="b danger" title="Убрать из общей библиотеки" onclick={removePickedFromLibrary}>
        <Icon name="trash" size={14} /> Убрать из библиотеки
      </button>
    {/if}
    {#if someOnlyMix}
      <button class="b danger" title="Больше не предлагать в подборке" onclick={hidePicked}>
        <Icon name="eye-off" size={14} /> Скрыть из подборки
      </button>
    {/if}
    <button class="b close" title="Снять выделение" onclick={() => (selected = [])}><Icon name="x" size={14} /></button>
  </div>
{/if}

{#if similarMenu}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="menu glass" style="left: {similarMenu.x}px; top: {similarMenu.y}px" onclick={(e) => e.stopPropagation()}>
    <div class="menu-title">Подобрать похожие</div>
    <button onclick={() => mixSimilar(similarMenu!.track)}>
      <Icon name="sparkles" size={14} /> Подобрать эфир из похожих
    </button>
    <button onclick={() => showSimilar(similarMenu!.track)}>
      <Icon name="search" size={14} /> Показать похожие треки
    </button>
  </div>
{/if}

{#if menu}
  {@const t = menu.track}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="menu glass" style="left: {menu.x}px; top: {menu.y}px" onclick={(e) => e.stopPropagation()}>
    <button onclick={() => act(() => player.playList(shown, menu!.index))}><Icon name="play" size={14} /> Играть</button>
    <button onclick={() => act(() => player.playNext(t))}><Icon name="play-next" size={15} /> Играть следующим</button>
    <button onclick={() => act(() => { player.playList(shown, menu!.index); listen.show(); })}>
      <Icon name="expand" size={15} /> Слушать в полном режиме
    </button>
    {#if t.artist}<button onclick={() => act(() => nav.artist(t.artist, t.artistId))}><Icon name="user" size={15} /> К исполнителю</button>{/if}
    {#if t.albumId}<button onclick={() => act(() => nav.album(t.albumId!))}><Icon name="disc" size={15} /> К альбому</button>{/if}
    <button onclick={() => act(() => player.enqueue(t))}><Icon name="queue" size={15} /> В конец очереди</button>
    {#if cache.has(t)}
      <button onclick={() => act(() => cache.remove(t))}><Icon name="trash" size={14} /> Убрать из офлайна</button>
    {:else}
      <button onclick={() => act(() => cache.add(t))}><Icon name="download" size={14} /> Сохранить для офлайна</button>
    {/if}
    {#if playlist}
      <div class="sep"></div>
      <button onclick={() => act(() => library.moveInPlaylist(playlist, menu!.index, menu!.index - 1))}><Icon name="up" size={15} /> Выше</button>
      <button onclick={() => act(() => library.moveInPlaylist(playlist, menu!.index, menu!.index + 1))}><Icon name="down" size={15} /> Ниже</button>
      <button class="danger" onclick={() => act(() => library.removeFromPlaylist(playlist, t))}><Icon name="trash" size={14} /> Убрать из плейлиста</button>
    {/if}
    <div class="sep"></div>
    <button onclick={() => act(() => toggleSelect(t))}>
      <Icon name="check" size={15} /> Выбрать трек
    </button>
    <button class="danger" onclick={() => act(() => library.removeTracks([t]))}>
      <Icon name="trash" size={14} /> Убрать из библиотеки
    </button>
    <div class="sep"></div>
    <div class="menu-title">Добавить в плейлист</div>
    <div class="pls">
      {#each library.playlists.filter((p) => p.providerId === t.providerId && p.id !== playlist?.id) as pl (pl.id)}
        <button onclick={() => addTo(pl, t)}>
          <Icon name={pl.trackIds.includes(t.id) ? "check" : "list"} size={14} />
          {pl.name}
        </button>
      {/each}
    </div>
    <form class="new" onsubmit={(e) => { e.preventDefault(); newPlaylistWith(t); }}>
      <Icon name="plus" size={14} />
      <input class="field" placeholder="Новый плейлист, Enter" bind:value={newName} />
    </form>
  </div>
{/if}

<style>
  .list {
    display: flex;
    flex-direction: column;
    padding-bottom: 24px;
    /* выделяем строки мышью, а не текст */
    user-select: none;
  }
  .row {
    display: grid;
    grid-template-columns: 44px minmax(0, 2fr) minmax(0, 1fr) 64px 116px;
    align-items: center;
    gap: 12px;
    padding: var(--row-pad) 12px;
    border-radius: var(--radius-sm);
    position: relative;
    outline: none;
    transition: background 0.12s;
  }
  .row:not(.head):hover,
  .row:focus-visible {
    background: var(--panel);
  }
  .row.head {
    color: var(--muted);
    font-size: 11.5px;
    text-transform: uppercase;
    letter-spacing: 0.6px;
    border-bottom: 1px solid var(--line-soft);
    border-radius: 0;
    margin-bottom: 6px;
    padding-bottom: 10px;
  }
  .h {
    text-align: left;
    text-transform: inherit;
    letter-spacing: inherit;
    color: inherit;
  }
  .h:hover,
  .h.on {
    color: var(--text);
  }
  .h.dur {
    text-align: right;
  }
  .row.current {
    background: var(--accent-soft);
  }
  .row.current .tt b {
    color: var(--accent);
  }
  .num {
    text-align: center;
    color: var(--muted);
    display: grid;
    place-items: center;
    font-variant-numeric: tabular-nums;
  }
  .play {
    display: none;
    color: var(--text);
  }
  .row:hover .play {
    display: grid;
  }
  .row:hover .n {
    display: none;
  }
  .title {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .thumb {
    width: 38px;
    height: 38px;
    border-radius: 8px;
    object-fit: cover;
    flex-shrink: 0;
  }
  .tt {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .tt b,
  .tt small,
  .album {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tt b {
    font-weight: 600;
  }
  .tt small {
    color: var(--muted);
    font-size: 12.5px;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .ya {
    width: 13px;
    height: 13px;
    flex-shrink: 0;
    border-radius: 50%;
    background: #fc3f1d;
    color: #fff;
    font-size: 8px;
    font-weight: 700;
    display: inline-grid;
    place-items: center;
  }
  .dur {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  /* Почему трек попал в подборку */
  .why {
    font-style: normal;
    font-size: 11.5px;
    color: var(--accent);
    opacity: 0.75;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tools {
    display: flex;
    justify-content: flex-end;
    opacity: 0;
    transition: opacity 0.1s;
  }
  .row:hover .tools,
  .tools.keep {
    opacity: 1;
  }
  .liked {
    color: var(--accent);
  }
  /* Галочка сохранённого трека — в цвет темы */
  .icon-btn.cached {
    color: var(--accent);
  }
  .icon-btn.cached:hover {
    color: var(--danger);
  }
  .menu {
    position: fixed;
    z-index: 50;
    width: 240px;
    max-height: 360px;
    overflow: auto;
    background: var(--glass-strong);
    border-radius: var(--radius);
    padding: 6px;
    box-shadow: 0 18px 50px rgba(0, 0, 0, 0.5);
    animation: pop calc(0.15s * var(--anim)) ease-out;
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: scale(0.97);
    }
  }
  .menu-title {
    font-size: 11.5px;
    color: var(--muted);
    padding: 6px 10px 2px;
  }
  .menu button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    text-align: left;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
  }
  .menu button:hover {
    background: var(--panel-2);
  }
  .menu .danger {
    color: var(--danger);
  }
  .sep {
    height: 1px;
    background: var(--line-soft);
    margin: 4px 6px;
  }
  .new {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 4px 2px 10px;
    color: var(--accent);
  }
  .new input {
    flex: 1;
    min-width: 0;
    padding: 6px 10px;
  }
  .bars {
    display: flex;
    gap: 2px;
    align-items: flex-end;
    height: 14px;
  }
  .bars i {
    width: 3px;
    background: var(--accent);
    border-radius: 2px;
    animation: eq 0.9s ease-in-out infinite;
  }
  .bars i:nth-child(2) { animation-delay: -0.3s; }
  .bars i:nth-child(3) { animation-delay: -0.6s; }
  @keyframes eq {
    0%, 100% { height: 4px; }
    50% { height: 14px; }
  }
  @media (max-width: 1000px) {
    .row {
      grid-template-columns: 44px minmax(0, 1fr) 64px 92px;
    }
    .album {
      display: none;
    }
  }

  /* ---------- Мультивыбор ---------- */
  /* Кнопки-галочки у треков нет: выделяешь строки мышью — зажал и потянул. */
  .selall {
    text-align: right;
  }
  .row.picked {
    background: var(--accent-soft);
    box-shadow: inset 2px 0 0 var(--accent);
  }
  .row.picked .tt b {
    color: var(--accent);
  }

  /* Панель массовых действий */
  .bulk {
    position: sticky;
    bottom: 12px;
    z-index: 20;
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    margin: 10px 0 24px;
    padding: 8px 10px;
    border-radius: var(--radius);
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.55);
    /* плотный фон: под панелью не должны просвечивать строки списка */
    background: color-mix(in srgb, var(--accent) 12%, var(--bg));
    backdrop-filter: blur(16px);
    animation: rise calc(0.18s * var(--anim)) ease-out;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }
  .bulk .count {
    font-size: 12.5px;
    color: var(--accent);
    padding: 0 8px 0 4px;
    white-space: nowrap;
  }
  .bulk .hint {
    font-size: 11.5px;
    color: var(--muted);
    padding-right: 6px;
    white-space: nowrap;
    opacity: 0.75;
  }
  .bulk .b {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 7px 11px;
    border-radius: var(--radius-sm);
    border: 1px solid transparent;
    color: var(--text);
    font-size: 12.5px;
    white-space: nowrap;
  }
  .bulk .b:hover {
    background: var(--panel-2);
  }
  .bulk .b.active {
    border-color: var(--accent);
    color: var(--accent);
  }
  .bulk .b.danger:hover {
    color: var(--danger);
  }
  .bulk .b.close {
    padding: 7px;
    color: var(--muted);
  }
  .pick-wrap {
    position: relative;
  }
  .picker {
    position: absolute;
    bottom: calc(100% + 6px);
    left: 0;
    min-width: 220px;
    max-height: 280px;
    overflow: auto;
    padding: 6px;
    border-radius: var(--radius);
    box-shadow: 0 18px 50px rgba(0, 0, 0, 0.5);
    z-index: 30;
  }
  .picker button {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    text-align: left;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    font-size: 13px;
  }
  .picker button:hover {
    background: var(--panel-2);
  }
  .picker .new {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 4px 2px 10px;
    color: var(--accent);
  }
  .picker input {
    flex: 1;
    min-width: 0;
    padding: 6px 10px;
  }
  .alink {
    font: inherit;
    color: inherit;
    padding: 0;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 100%;
  }
  .alink:hover {
    color: var(--text);
    text-decoration: underline;
  }
</style>
