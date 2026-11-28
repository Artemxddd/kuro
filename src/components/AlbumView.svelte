<script lang="ts">
  import { player } from "../lib/player.svelte";
  import { nav } from "../lib/nav.svelte";
  import { albumPage, type AlbumPage } from "../lib/catalog";
  import { fmtTime } from "../lib/format";
  import TrackList from "./TrackList.svelte";
  import Icon from "./Icon.svelte";

  let { id }: { id: string } = $props();

  let page = $state<AlbumPage | null>(null);
  let error = $state("");

  $effect(() => {
    const want = id;
    page = null;
    error = "";
    albumPage(want)
      .then((p) => want === id && (page = p))
      .catch((e) => (error = String(e)));
  });

  let total = $derived(page ? page.tracks.reduce((s, t) => s + t.duration, 0) : 0);
</script>

<section class="view">
  {#if error}
    <p class="err">{error}</p>
  {:else if !page}
    <p class="muted">Загружаю альбом…</p>
  {:else}
    {@const a = page.album}
    <header class="hero">
      {#if a.cover}<div class="bg" style="background-image: url({a.cover})"></div>{/if}
      <div class="hero-in">
        <div class="cover">{#if a.cover}<img src={a.cover} alt="" />{:else}<Icon name="disc" size={56} />{/if}</div>
        <div class="info">
          <small class="kicker">{a.kind}</small>
          <h1>{a.title}</h1>
          <div class="stats">
            <button class="artist" onclick={() => nav.artist(a.artist, a.artistId ?? undefined)}>{a.artist}</button>
            {#if a.year}<span>{a.year}</span>{/if}
            {#if page.genre}<span>{page.genre}</span>{/if}
            <span>{page.tracks.length} треков · {fmtTime(total)}</span>
          </div>
          <div class="actions">
            <button class="btn primary" disabled={!page.tracks.length} onclick={() => player.playList(page!.tracks, 0)}><Icon name="play" size={15} /> Слушать</button>
          </div>
        </div>
      </div>
    </header>
    <div class="list"><TrackList tracks={page.tracks} sortable={false} /></div>
  {/if}
</section>

<style>
  .view {
    padding: 0 0 48px;
  }
  .view > p {
    padding: 28px 32px;
  }
  .hero {
    position: relative;
    overflow: hidden;
    padding: 48px 32px 24px;
  }
  .bg {
    position: absolute;
    inset: -40px;
    background-size: cover;
    background-position: center;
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
  .cover {
    width: 210px;
    height: 210px;
    flex-shrink: 0;
    border-radius: var(--radius);
    overflow: hidden;
    background: var(--panel-2);
    display: grid;
    place-items: center;
    box-shadow: 0 18px 50px rgba(0, 0, 0, 0.45);
  }
  .cover img {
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
    font-size: clamp(30px, 4vw, 52px);
    line-height: 1.05;
    font-family: var(--font-head);
  }
  .stats {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
    color: var(--muted);
    font-size: 13px;
    align-items: center;
  }
  .artist {
    font-weight: 700;
    color: var(--text);
    font-size: 14px;
  }
  .artist:hover {
    text-decoration: underline;
  }
  .actions {
    margin-top: 6px;
  }
  .btn.primary {
    background: var(--grad);
    background-size: 200% 100%;
    animation: shimmer calc(6s * var(--anim)) linear infinite;
    color: #fff;
  }
  .list {
    padding: 0 32px;
  }
  .err {
    color: var(--danger);
  }
</style>
