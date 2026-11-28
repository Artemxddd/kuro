<script lang="ts">
  import type { Track } from "../lib/types";
  import { library } from "../lib/library.svelte";
  import { nav } from "../lib/nav.svelte";
  import { searchCatalog, catalogReady, type CatalogSearch } from "../lib/catalog";
  import { searchAll, type RemoteResults } from "../lib/remote";
  import TrackList from "./TrackList.svelte";
  import MediaCard from "./MediaCard.svelte";
  import Icon from "./Icon.svelte";

  let { query }: { query: string } = $props();

  const norm = (s: string) => s.toLowerCase().replace(/ё/g, "е");

  // В своей библиотеке ищем сразу, по каждому слову запроса
  let local = $derived.by(() => {
    const words = norm(query).split(/\s+/).filter(Boolean);
    if (!words.length) return [] as Track[];
    const seen = new Set<string>();
    return library.tracks.filter((t) => {
      const hay = norm(`${t.title} ${t.artist} ${t.album}`);
      const k = `${t.providerId}:${t.id}`;
      if (seen.has(k) || !words.every((w) => hay.includes(w))) return false;
      seen.add(k);
      return true;
    });
  });

  // Исполнители из своей библиотеки, чьё имя совпало с запросом
  let localArtists = $derived.by(() => {
    const q = norm(query.trim());
    if (q.length < 2) return [] as { name: string; count: number; cover?: string }[];
    const m = new Map<string, { name: string; count: number; cover?: string }>();
    for (const t of library.tracks) {
      for (const a of t.artist.split(/,\s*/)) {
        if (!norm(a).includes(q)) continue;
        const e = m.get(norm(a)) ?? { name: a, count: 0, cover: t.cover };
        e.count++;
        e.cover ??= t.cover;
        m.set(norm(a), e);
      }
    }
    return [...m.values()].sort((a, b) => b.count - a.count).slice(0, 6);
  });

  // Каталог Яндекса запрашиваем с небольшой задержкой, пока человек печатает
  let remote = $state<CatalogSearch | null>(null);
  let loading = $state(false);
  let error = $state("");
  $effect(() => {
    const q = query.trim();
    remote = null;
    error = "";
    if (q.length < 2 || !catalogReady()) return;
    loading = true;
    const t = setTimeout(async () => {
      try {
        const r = await searchCatalog(q);
        if (q === query.trim()) remote = r;
      } catch (e) {
        if (q === query.trim()) error = String(e);
      } finally {
        if (q === query.trim()) loading = false;
      }
    }, 350);
    return () => {
      clearTimeout(t);
      loading = false;
    };
  });

  let best = $derived.by(() => {
    const r = remote;
    if (!r?.bestType || !r.bestId) return null;
    if (r.bestType === "artist") {
      const a = r.artists.find((x) => x.id === r.bestId);
      return a ? { kind: "artist" as const, title: a.name, sub: a.genres.slice(0, 2).join(", ") || "Исполнитель", cover: a.cover, go: () => nav.artist(a.name, a.id) } : null;
    }
    if (r.bestType === "album") {
      const a = r.albums.find((x) => x.id === r.bestId);
      return a ? { kind: "album" as const, title: a.title, sub: `${a.kind} · ${a.artist}`, cover: a.cover, go: () => nav.album(a.id) } : null;
    }
    return null;
  });

  let tab = $state<"all" | "tracks" | "artists" | "albums">("all");

  // Каталоги сервисов ищем с задержкой, пока человек печатает
  let others = $state<RemoteResults[]>([]);
  let othersLoading = $state(false);
  $effect(() => {
    const q = query.trim();
    others = [];
    othersLoading = false;
    if (q.length < 2) return;
    othersLoading = true;
    const t = setTimeout(async () => {
      try {
        const r = await searchAll(q);
        if (q === query.trim()) others = r;
      } finally {
        if (q === query.trim()) othersLoading = false;
      }
    }, 400);
    return () => {
      clearTimeout(t);
      othersLoading = false;
    };
  });
</script>

<section class="view">
  <h1>{query.trim() ? `«${query.trim()}»` : "Поиск"}</h1>

  {#if !query.trim()}
    <p class="muted">Начни печатать в поле поиска сверху: ищу в твоей библиотеке и во всём каталоге Яндекс Музыки.</p>
  {:else}
    <div class="tabs">
      {#each [["all", "Всё"], ["tracks", "Треки"], ["artists", "Исполнители"], ["albums", "Альбомы"]] as [id, label] (id)}
        <button class:sel={tab === id} onclick={() => (tab = id as typeof tab)}>{label}</button>
      {/each}
    </div>

    {#if tab === "all" && best}
      <button class="best glass" onclick={best.go}>
        <span class="best-img" class:round={best.kind === "artist"}>
          {#if best.cover}<img src={best.cover} alt="" />{:else}<Icon name="user" size={40} />{/if}
        </span>
        <span class="best-text">
          <small class="muted">Лучшее совпадение</small>
          <b>{best.title}</b>
          <span class="muted">{best.sub}</span>
        </span>
        <Icon name="forward" size={22} />
      </button>
    {/if}

    {#if (tab === "all" || tab === "tracks") && local.length}
      <h2>В моей библиотеке <span class="count">{local.length}</span></h2>
      <TrackList tracks={tab === "all" ? local.slice(0, 8) : local} sortable={tab !== "all"} />
      {#if tab === "all" && local.length > 8}
        <button class="more" onclick={() => (tab = "tracks")}>Показать все {local.length}</button>
      {/if}
    {/if}

    {#if (tab === "all" || tab === "artists") && localArtists.length && !remote?.artists.length}
      <h2>Исполнители в библиотеке</h2>
      <div class="grid">
        {#each localArtists as a (a.name)}
          <MediaCard round title={a.name} sub="{a.count} треков" cover={a.cover} onclick={() => nav.artist(a.name)} />
        {/each}
      </div>
    {/if}

    {#if !catalogReady()}
      <p class="hint muted"><Icon name="plug" size={14} /> Подключи Яндекс Музыку в «Сервисах», чтобы искать по всему каталогу. SoundCloud работает и без подписки.</p>
    {:else if loading && !remote}
      <p class="muted">Ищу в Яндекс Музыке…</p>
    {:else if error}
      <p class="err">Яндекс Музыка: {error}</p>
    {:else if remote}
      {#if (tab === "all" || tab === "artists") && remote.artists.length}
        <h2>Исполнители</h2>
        <div class="grid">
          {#each (tab === "all" ? remote.artists.slice(0, 6) : remote.artists) as a (a.id)}
            <MediaCard round title={a.name} sub={a.genres.slice(0, 2).join(", ")} cover={a.cover} onclick={() => nav.artist(a.name, a.id)} />
          {/each}
        </div>
      {/if}
      {#if (tab === "all" || tab === "tracks") && remote.tracks.length}
        <h2>Треки в Яндекс Музыке</h2>
        <TrackList tracks={remote.tracks} sortable={false} />
      {/if}
      {#if (tab === "all" || tab === "albums") && remote.albums.length}
        <h2>Альбомы</h2>
        <div class="grid">
          {#each (tab === "all" ? remote.albums.slice(0, 6) : remote.albums) as a (a.id)}
            <MediaCard title={a.title} sub="{a.year ?? a.kind} · {a.artist}" cover={a.cover} onclick={() => nav.album(a.id)} />
          {/each}
        </div>
      {/if}
      {#if !remote.tracks.length && !remote.artists.length && !remote.albums.length && !local.length}
        <p class="muted">Ничего не нашлось. Попробуй написать иначе.</p>
      {/if}
    {/if}

    {#if (tab === "all" || tab === "tracks") && (others.length || othersLoading)}
      {#if othersLoading}
        <h2>В каталогах сервисов</h2>
        <p class="muted">Ищу…</p>
      {:else}
        {#each others as res (res.source.id)}
          {#if res.tracks.length}
            <h2>В {res.source.name}</h2>
            <TrackList tracks={res.tracks} sortable={false} />
          {:else if res.error}
            <h2>{res.source.name}</h2>
            <p class="err">{res.source.name}: {res.error}</p>
          {/if}
        {/each}
      {/if}
    {/if}
  {/if}
</section>

<style>
  .view {
    padding: 28px 32px 48px;
  }
  h1 {
    margin: 0 0 16px;
    font-size: 30px;
  }
  h2 {
    font-size: 18px;
    margin: 26px 0 10px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .count {
    font-size: 12px;
    padding: 2px 8px;
    border-radius: 99px;
    background: var(--panel-2);
    color: var(--muted);
  }
  .tabs {
    display: inline-flex;
    gap: 4px;
    padding: 4px;
    border-radius: calc(var(--radius) + 4px);
    background: var(--panel);
    margin-bottom: 8px;
  }
  .tabs button {
    padding: 7px 14px;
    border-radius: var(--radius);
    color: var(--muted);
  }
  .tabs button.sel {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 4px;
  }
  .best {
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 16px 20px;
    margin-top: 12px;
    border-radius: calc(var(--radius) + 4px);
    max-width: 560px;
    width: 100%;
    text-align: left;
    transition: transform 0.15s;
  }
  .best:hover {
    transform: translateY(-2px);
  }
  .best-img {
    width: 96px;
    height: 96px;
    flex-shrink: 0;
    border-radius: var(--radius-sm);
    overflow: hidden;
    background: var(--panel-2);
    display: grid;
    place-items: center;
  }
  .best-img.round {
    border-radius: 50%;
  }
  .best-img img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .best-text {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .best-text b {
    font-size: 24px;
    font-family: var(--font-head);
  }
  .more {
    margin-top: 6px;
    color: var(--accent);
    font-size: 13px;
  }
  .hint {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 24px;
  }
  .err {
    color: var(--danger);
  }
</style>
