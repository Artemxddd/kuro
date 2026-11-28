<script lang="ts">
  import type { Playlist } from "../lib/types";
  import { library } from "../lib/library.svelte";
  import { player } from "../lib/player.svelte";
  import { providers } from "../lib/providers/registry";
  import { cache } from "../lib/cache.svelte";
  import TrackList from "./TrackList.svelte";
  import Icon from "./Icon.svelte";

  let { playlist, ondeleted }: { playlist: Playlist; ondeleted: () => void } = $props();

  let tracks = $derived(library.playlistTracks(playlist));
  let service = $derived(providers.find((p) => p.id === playlist.providerId)?.name ?? playlist.providerId);
  let renaming = $state(false);
  let name = $state("");
  let confirmDelete = $state(false);

  function startRename() {
    name = playlist.name;
    renaming = true;
  }

  async function saveName() {
    if (name.trim()) await library.renamePlaylist(playlist, name.trim());
    renaming = false;
  }

  async function remove() {
    await library.deletePlaylist(playlist);
    ondeleted();
  }
</script>

<section class="view">
  <div class="head">
    <div class="art"><Icon name="list" size={44} /></div>
    <div class="info">
      <small class="muted">Плейлист · {service}</small>
      {#if renaming}
        <form onsubmit={(e) => { e.preventDefault(); saveName(); }}>
          <!-- svelte-ignore a11y_autofocus -->
          <input class="field title-input" bind:value={name} autofocus onblur={saveName} />
        </form>
      {:else}
        <h1>{playlist.name}</h1>
      {/if}
      <p class="muted">{tracks.length} треков</p>
      <div class="actions">
        <button class="btn primary" disabled={!tracks.length} onclick={() => player.playList(tracks, 0)}>
          <Icon name="play" size={14} /> Играть
        </button>
        <button class="btn" onclick={startRename}><Icon name="pencil" size={14} /> Переименовать</button>
        <button
          class="btn"
          disabled={!tracks.length || cache.busy}
          onclick={() => cache.addMany(tracks)}>
          <Icon name="download" size={14} />
          {cache.busy ? "Сохраняю…" : "Сохранить офлайн"}
        </button>
        {#if confirmDelete}
          <button class="btn danger" onclick={remove}>Точно удалить?</button>
          <button class="btn" onclick={() => (confirmDelete = false)}>Отмена</button>
        {:else}
          <button class="btn" onclick={() => (confirmDelete = true)}><Icon name="trash" size={14} /> Удалить</button>
        {/if}
      </div>
    </div>
  </div>

  {#if library.error}
    <p class="err">{library.error}</p>
  {/if}
  {#if tracks.length}
    <TrackList {tracks} {playlist} sortable={false} />
  {:else}
    <p class="muted empty">
      Плейлист пуст. Открой «Библиотеку», наведи на трек и нажми
      <Icon name="list-plus" size={14} />, чтобы добавить его сюда.
    </p>
  {/if}
</section>

<style>
  .view {
    padding: 28px 32px 0;
  }
  .head {
    display: flex;
    gap: 24px;
    align-items: flex-end;
    margin-bottom: 24px;
  }
  .art {
    width: 140px;
    height: 140px;
    border-radius: 18px;
    background: var(--grad);
    background-size: 200% 100%;
    animation: shimmer calc(6s * var(--anim)) linear infinite;
    display: grid;
    place-items: center;
    color: #fff;
    flex-shrink: 0;
    box-shadow: 0 20px 50px color-mix(in srgb, var(--accent) 35%, transparent);
  }
  h1 {
    margin: 4px 0;
    font-size: 34px;
    letter-spacing: -0.5px;
  }
  .title-input {
    font-size: 24px;
    margin: 4px 0;
    width: 360px;
  }
  .info p {
    margin: 0 0 14px;
  }
  .actions {
    display: flex;
    gap: 8px;
  }
  .err {
    color: var(--danger);
    white-space: pre-wrap;
  }
  .btn.danger {
    background: var(--danger);
    color: #fff;
  }
  .empty {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
</style>
