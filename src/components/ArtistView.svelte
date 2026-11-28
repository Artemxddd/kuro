<script lang="ts">
  import { library } from "../lib/library.svelte";
  import { player } from "../lib/player.svelte";
  import { nav } from "../lib/nav.svelte";
  import { artistPage, findArtistId, catalogReady, fmtCount, type ArtistPage } from "../lib/catalog";
  import type { Track } from "../lib/types";
  import TrackList from "./TrackList.svelte";
  import MediaCard from "./MediaCard.svelte";
  import Icon from "./Icon.svelte";

  let { name, id }: { name: string; id?: string } = $props();

  const norm = (s: string) => s.trim().toLowerCase().replace(/ё/g, "е");

  // Треки исполнителя из своей библиотеки (локальные и Яндекс)
  let mine = $derived.by(() => {
    const n = norm(name);
    const seen = new Set<string>();
    return library.tracks.filter((t) => {
      const k = `${t.providerId}:${t.id}`;
      const match = (id && t.artistId === id) || t.artist.split(/,\s*/).some((a) => norm(a) === n);
      if (!match || seen.has(k)) return false;
      seen.add(k);
      return true;
    });
  });

  let page = $state<ArtistPage | null>(null);
  let loading = $state(false);
  let error = $state("");
  let showAll = $state(false);
  let descOpen = $state(false);

  $effect(() => {
    const want = { name, id };
    page = null;
    error = "";
    if (!catalogReady()) return;
    loading = true;
    (async () => {
      try {
        const aid = want.id ?? (await findArtistId(want.name));
        if (!aid) return;
        const p = await artistPage(aid);
        if (want.name === name) page = p;
      } catch (e) {
        error = String(e);
      } finally {
        loading = false;
      }
    })();
  });

  let cover = $derived(page?.artist.cover ?? mine.find((t) => t.cover)?.cover ?? null);
  let popular = $derived(page?.popular ?? []);
  let playable = $derived<Track[]>(popular.length ? popular : mine);

  function playAll(shuffle = false) {
    if (!playable.length) return;
    if (shuffle !== player.shuffle) player.toggleShuffle();
    player.playList(playable, shuffle ? Math.floor(Math.random() * playable.length) : 0);
  }
</script>

<section class="view">
  <header class="hero">
    {#if cover}<div class="bg" style="background-image: url({cover})"></div>{/if}
    <div class="hero-in">
      <div class="avatar">
        {#if cover}<img src={cover} alt="" />{:else}<Icon name="user" size={56} />{/if}
      </div>
      <div class="info">
        <small class="kicker">Исполнитель</small>
        <h1>{page?.artist.name ?? name}</h1>
        <div class="stats">
          {#if page?.artist.genres.length}<span>{page.artist.genres.slice(0, 3).join(" · ")}</span>{/if}
          {#if page?.listeners}<span>{fmtCount(page.listeners)} слушателей за месяц</span>{/if}
          {#if page?.likes}<span>♥ {fmtCount(page.likes)}</span>{/if}
          {#if mine.length}<span>{mine.length} в моей библиотеке</span>{/if}
        </div>
        <div class="actions">
          <button class="btn primary" disabled={!playable.length} onclick={() => playAll()}><Icon name="play" size={15} /> Слушать</button>
          <button class="btn" disabled={!playable.length} onclick={() => playAll(true)}><Icon name="shuffle" size={15} /> Перемешать</button>
        </div>
      </div>
    </div>
  </header>

  {#if loading && !page}
    <p class="muted">Загружаю карточку из Яндекс Музыки…</p>
  {:else if error}
    <p class="err">{error}</p>
  {:else if !catalogReady() && !mine.length}
    <p class="muted">Подключи Яндекс Музыку, чтобы видеть полные карточки исполнителей.</p>
  {/if}

  {#if page?.description}
    <div class="about glass" class:open={descOpen}>
      <p>{page.description}</p>
      <button onclick={() => (descOpen = !descOpen)}>{descOpen ? "Свернуть" : "Читать полностью"}</button>
    </div>
  {/if}

  {#if popular.length}
    <h2>Популярные треки</h2>
    <TrackList tracks={showAll ? popular : popular.slice(0, 5)} sortable={false} />
    {#if popular.length > 5}
      <button class="more" onclick={() => (showAll = !showAll)}>{showAll ? "Свернуть" : `Ещё ${popular.length - 5}`}</button>
    {/if}
  {/if}

  {#if mine.length}
    <h2>В моей библиотеке</h2>
    <TrackList tracks={mine} />
  {/if}

  {#if page?.albums.length}
    <h2>Альбомы и синглы</h2>
    <div class="grid">
      {#each page.albums as a (a.id)}
        <MediaCard title={a.title} sub="{a.year ?? ''} · {a.kind}" cover={a.cover} onclick={() => nav.album(a.id)} />
      {/each}
    </div>
  {/if}

  {#if page?.also.length}
    <h2>Участвует</h2>
    <div class="grid">
      {#each page.also as a (a.id)}
        <MediaCard title={a.title} sub={a.artist} cover={a.cover} onclick={() => nav.album(a.id)} />
      {/each}
    </div>
  {/if}

  {#if page?.similar.length}
    <h2>Похожие исполнители</h2>
    <div class="grid">
      {#each page.similar as a (a.id)}
        <MediaCard round title={a.name} sub={a.genres[0] ?? ""} cover={a.cover} onclick={() => nav.artist(a.name, a.id)} />
      {/each}
    </div>
  {/if}
</section>

<style>
  .view {
    padding: 0 32px 48px;
  }
  .hero {
    position: relative;
    overflow: hidden;
    padding: 48px 32px 28px;
    margin: 0 -32px 8px;
  }
  .bg {
    position: absolute;
    inset: -40px;
    background-size: cover;
    background-position: center 30%;
    filter: blur(40px) saturate(1.3);
    opacity: 0.45;
    mask-image: linear-gradient(to bottom, #000 30%, transparent);
  }
  .hero-in {
    position: relative;
    display: flex;
    align-items: flex-end;
    gap: 28px;
  }
  .avatar {
    width: 190px;
    height: 190px;
    flex-shrink: 0;
    border-radius: 50%;
    overflow: hidden;
    background: var(--panel-2);
    display: grid;
    place-items: center;
    color: var(--muted);
    box-shadow: 0 18px 50px rgba(0, 0, 0, 0.45), 0 0 0 4px color-mix(in srgb, var(--accent) calc(var(--glow) * 40%), transparent);
  }
  .avatar img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .info {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }
  .kicker {
    text-transform: uppercase;
    letter-spacing: 0.12em;
    font-size: 11px;
    color: var(--accent);
  }
  h1 {
    margin: 0;
    font-size: clamp(34px, 5vw, 64px);
    line-height: 1;
    font-family: var(--font-head);
    overflow-wrap: anywhere;
  }
  .stats {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
    color: var(--muted);
    font-size: 13px;
  }
  .actions {
    display: flex;
    gap: 8px;
    margin-top: 6px;
  }
  .btn.primary {
    background: var(--grad);
    background-size: 200% 100%;
    animation: shimmer calc(6s * var(--anim)) linear infinite;
    color: #fff;
  }
  h2 {
    font-size: 19px;
    margin: 28px 0 10px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 4px;
  }
  .about {
    margin-top: 12px;
    padding: 14px 18px;
    border-radius: var(--radius);
    max-width: 900px;
  }
  .about p {
    margin: 0;
    white-space: pre-line;
    line-height: 1.55;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .about.open p {
    display: block;
  }
  .about button,
  .more {
    margin-top: 6px;
    color: var(--accent);
    font-size: 13px;
  }
  .err {
    color: var(--danger);
  }
</style>
