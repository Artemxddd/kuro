<script lang="ts">
  import { fromSc, fromSp, fromYt, scPlaylistTracks, spotifyPlaylistTracks, ytPlaylist } from "../lib/api";
  import { store } from "../lib/store.svelte";
  import { player } from "../lib/player.svelte";
  import type { Playlist, Track } from "../lib/types";
  import TrackRow from "./TrackRow.svelte";
  import Icon from "./Icon.svelte";

  /** Открытый плейлист и его треки */
  let open = $state<Playlist | null>(null);
  let tracks = $state<Track[]>([]);
  let loading = $state(false);
  let error = $state("");

  const PROVIDERS: { id: string; name: string; logo: string }[] = [
    { id: "soundcloud", name: "SoundCloud", logo: "sc" },
    { id: "ytmusic", name: "YouTube Music", logo: "yt" },
    { id: "yandex", name: "Яндекс Музыка", logo: "ya" },
    { id: "spotify", name: "Spotify", logo: "sp" },
  ];

  /** Треки плейлиста: у Яндекса они уже есть, остальные надо загрузить */
  async function openPlaylist(pl: Playlist) {
    open = pl;
    tracks = pl.tracks ?? [];
    loading = false;
    error = "";
    if (pl.tracks?.length) return;

    loading = true;
    try {
      let list: Track[] = [];
      if (pl.providerId === "soundcloud") {
        list = (await scPlaylistTracks(pl.id)).map(fromSc);
      } else if (pl.providerId === "ytmusic") {
        list = (await ytPlaylist(pl.id)).map(fromYt);
      } else if (pl.providerId === "spotify") {
        list = (await spotifyPlaylistTracks(pl.id)).map(fromSp);
      }
      tracks = list;
      if (!list.length) error = "Плейлист пуст или сервис не отдал треки";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  function playAll() {
    if (!tracks.length) return;
    player.playNow(tracks[0], tracks);
  }
</script>

<div class="page">
  {#if open}
    <header class="head">
      <button class="mbtn" onclick={() => (open = null)} aria-label="Назад">
        <Icon name="back" size={22} />
      </button>
      <div class="grow">
        <h1>{open.name}</h1>
        <small class="muted">{tracks.length ? `${tracks.length} треков` : "Загружаю…"}</small>
      </div>
      {#if tracks.length}
        <button class="mbtn play" onclick={playAll} aria-label="Играть">
          <Icon name="play" size={22} />
        </button>
      {/if}
    </header>

    {#if loading}
      <div class="card center"><span class="muted">Загружаю треки…</span></div>
    {:else if error}
      <div class="card center"><span class="muted">{error}</span></div>
    {:else}
      <div class="list">
        {#each tracks as t (t.providerId + t.id)}
          <TrackRow track={t} list={tracks} />
        {/each}
      </div>
    {/if}
  {:else}
    <header class="head">
      <h1>Плейлисты</h1>
    </header>

    {#if store.liked.length}
      <section class="block">
        <div class="title">
          <h2>Любимое</h2>
          <span class="muted count">{store.liked.length}</span>
        </div>
        <div class="list">
          {#each store.liked.slice(0, 30) as t (t.providerId + t.id)}
            <TrackRow track={t} list={store.liked} />
          {/each}
        </div>
      </section>
    {/if}

    {#each PROVIDERS as p (p.id)}
      {@const list = store.playlists.filter((x) => x.providerId === p.id)}
      {#if list.length}
        <section class="block">
          <div class="title">
            <h2>{p.name}</h2>
            <span class="muted count">{list.length}</span>
          </div>
          <div class="grid">
            {#each list as pl (pl.id)}
              <button class="pl" onclick={() => openPlaylist(pl)}>
                <span class="cover">
                  {#if pl.cover}
                    <img src={pl.cover} alt="" loading="lazy" />
                  {:else}
                    <span class="logo {p.logo}">{p.logo.toUpperCase()}</span>
                  {/if}
                </span>
                <b>{pl.name}</b>
                <small class="muted">{p.name}</small>
              </button>
            {/each}
          </div>
        </section>
      {/if}
    {/each}

    {#if !store.playlists.length && !store.liked.length}
      <div class="card center">
        <span class="muted">Плейлисты появятся, когда подключите сервис</span>
      </div>
    {/if}
  {/if}
</div>

<style>
  .page {
    padding: 16px 14px 28px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .head h1 {
    font-size: 22px;
    line-height: 1.2;
  }
  .head small {
    display: block;
    margin-top: 2px;
    font-size: 12px;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .block {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .title {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .title h2 {
    font-size: 16px;
  }
  .count {
    font-size: 12.5px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .pl {
    display: flex;
    flex-direction: column;
    gap: 4px;
    text-align: left;
    min-width: 0;
  }
  .cover {
    aspect-ratio: 1;
    width: 100%;
    border-radius: var(--radius-sm);
    overflow: hidden;
    background: var(--surface-2);
    display: grid;
    place-items: center;
    margin-bottom: 4px;
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .pl b {
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pl small {
    font-size: 11px;
  }
  .logo {
    width: 42%;
    height: 42%;
    border-radius: 12px;
    display: grid;
    place-items: center;
    font-size: 12px;
    font-weight: 800;
    color: #05050a;
  }
  .sc { background: linear-gradient(135deg, #ff5c39, #ff9b3d); color: #fff; }
  .ya { background: linear-gradient(135deg, #ffdb4d, #ff8f3d); }
  .yt { background: linear-gradient(135deg, #ff0033, #ff5b3d); color: #fff; }
  .sp { background: linear-gradient(135deg, #1ed760, #14b84a); color: #04140a; }
  .center {
    text-align: center;
    padding: 22px 14px;
    font-size: 13px;
  }
</style>
