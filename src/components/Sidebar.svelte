<script lang="ts">
  import type { View } from "../lib/view";
  import { library } from "../lib/library.svelte";
  import { providers, yandex, spotify } from "../lib/providers/registry";
  import { settings, saveSettings } from "../lib/settings.svelte";
  import Icon from "./Icon.svelte";

  let { view, onnavigate, horizontal = false }: { view: View; onnavigate: (v: View) => void; horizontal?: boolean } = $props();

  let creating = $state(false);
  let name = $state("");
  let target = $state<string>("local");

  // Плейлисты сгруппированы по сервисам; каждую группу можно свернуть
  let groups = $derived([
    { id: "local", title: "Мои плейлисты", items: library.playlists.filter((p) => p.providerId === "local") },
    ...providers
      .filter((p) => p.id !== "local" && library.playlists.some((pl) => pl.providerId === p.id))
      .map((p) => ({
        id: p.id,
        title: p.name,
        items: library.playlists.filter((pl) => pl.providerId === p.id),
      })),
  ]);

  /** Куда можно создать плейлист: в плеер и в сервисы, где есть вход */
  let targets = $derived([
    { id: "local", name: "В плеере" },
    ...(yandex.account ? [{ id: "yandex", name: "В Яндексе" }] : []),
    ...(spotify.account ? [{ id: "spotify", name: "В Spotify" }] : []),
  ]);

  function toggleGroup(id: string) {
    settings.ui.collapsed[id] = !settings.ui.collapsed[id];
    saveSettings();
  }

  function startCreate(group = "local") {
    target = group === "local" ? "local" : group;
    settings.ui.collapsed[group] = false;
    creating = true;
  }

  async function create() {
    const n = name.trim();
    if (!creating) return;
    creating = false;
    name = "";
    if (!n) return;
    const pl = await library.createPlaylist(n, target);
    if (pl) onnavigate({ kind: "playlist", id: pl.id, providerId: pl.providerId });
  }
</script>

<nav class="side" class:h={horizontal}>
  <div class="nav">
    <button class="item" class:sel={view.kind === "library"} onclick={() => onnavigate({ kind: "library" })}>
      <Icon name="music" /> Библиотека
    </button>
    <button class="item" class:sel={view.kind === "mix"} onclick={() => onnavigate({ kind: "mix" })}>
      <Icon name="sparkles" /> Мой эфир
    </button>
    <button class="item" class:sel={view.kind === "services"} onclick={() => onnavigate({ kind: "services" })}>
      <Icon name="plug" /> Сервисы
    </button>
    <button class="item" class:sel={view.kind === "settings"} onclick={() => onnavigate({ kind: "settings" })}>
      <Icon name="settings" /> Настройки
    </button>
  </div>

  <div class="head">
    <span>Плейлисты</span>
    <button class="icon-btn" title="Новый плейлист" onclick={() => startCreate()}><Icon name="plus" size={16} /></button>
  </div>

  {#if creating}
    <form class="create" onsubmit={(e) => { e.preventDefault(); create(); }}>
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" placeholder="Название, Enter" bind:value={name} autofocus onkeydown={(e) => e.key === "Escape" && (creating = false)} />
      {#if targets.length > 1}
        <div class="where">
          {#each targets as t (t.id)}
            <button type="button" class:sel={target === t.id} onclick={() => (target = t.id)}>{t.name}</button>
          {/each}
        </div>
      {/if}
      <div class="where">
        <button type="submit" class="ok">Создать</button>
        <button type="button" onclick={() => (creating = false)}>Отмена</button>
      </div>
    </form>
  {/if}

  <div class="playlists">
    {#each groups as g (g.id)}
      {@const closed = !!settings.ui.collapsed[g.id]}
      <div class="group">
        <button class="group-head" onclick={() => toggleGroup(g.id)} title={closed ? "Развернуть" : "Свернуть"}>
          <span class="chev" class:open={!closed}><Icon name="chevron" size={14} /></span>
          {#if g.id !== "local"}<span class="ya">{g.title.slice(0, 1)}</span>{/if}
          <span class="gt">{g.title}</span>
          <small>{g.items.length}</small>
        </button>
        <button class="icon-btn add" title="Новый плейлист здесь" onclick={() => startCreate(g.id)}><Icon name="plus" size={14} /></button>
      </div>
      {#if !closed}
        <div class="items">
          {#each g.items as pl (pl.providerId + pl.id)}
            <button
              class="item pl"
              class:sel={view.kind === "playlist" && view.id === pl.id && view.providerId === pl.providerId}
              onclick={() => onnavigate({ kind: "playlist", id: pl.id, providerId: pl.providerId })}>
              <Icon name="list" size={16} />
              <span>{pl.name}</span>
              <small>{pl.trackIds.length}</small>
            </button>
          {:else}
            <p class="muted hint">Пока нет плейлистов</p>
          {/each}
        </div>
      {/if}
    {/each}
  </div>
</nav>

<style>
  .side {
    width: 100%;
    height: 100%;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 4px 4px 4px 6px;
    overflow: hidden;
  }
  /* В нижней зоне панель лежит горизонтально */
  .side.h {
    flex-direction: row;
    align-items: flex-start;
    gap: 12px;
    padding: 6px 8px;
    overflow-x: auto;
    overflow-y: hidden;
  }
  .side.h .nav {
    flex-direction: row;
    flex-shrink: 0;
  }
  .side.h .head {
    margin: 0 0 0 8px;
    padding-left: 0;
    align-self: center;
  }
  .side.h .playlists {
    overflow-x: auto;
    overflow-y: hidden;
    flex-direction: row;
    align-items: flex-start;
    gap: 8px;
  }
  .side.h .group {
    flex-direction: column;
    align-items: flex-start;
  }
  .side.h .items {
    flex-direction: row;
  }
  .nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    color: var(--muted);
    text-align: left;
    transition: background 0.15s, color 0.15s, transform 0.15s;
  }
  .item:hover {
    color: var(--text);
    background: var(--panel);
  }
  .item.sel {
    color: var(--text);
    background: var(--panel-2);
    box-shadow: inset 3px 0 0 var(--accent);
  }
  .item.sel :global(svg) {
    color: var(--accent);
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin: 18px 0 2px;
    padding-left: 12px;
    font-size: 11.5px;
    text-transform: uppercase;
    letter-spacing: 0.7px;
    color: var(--muted);
  }
  .group {
    display: flex;
    align-items: center;
    margin-top: 6px;
  }
  .group-head {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    font-size: 12.5px;
    font-weight: 600;
    color: var(--muted);
  }
  .group-head:hover {
    color: var(--text);
    background: var(--panel);
  }
  .gt {
    flex: 1;
    text-align: left;
  }
  .group-head small {
    font-weight: 500;
    font-size: 11px;
  }
  .chev {
    display: grid;
    transition: transform 0.2s;
  }
  .chev.open {
    transform: rotate(90deg);
  }
  .add {
    width: 28px;
    height: 28px;
    opacity: 0;
  }
  .group:hover .add {
    opacity: 1;
  }
  .items {
    display: flex;
    flex-direction: column;
    gap: 1px;
    animation: open calc(0.25s * var(--anim)) ease-out;
  }
  @keyframes open {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }
  .create {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 4px 0 6px;
  }
  .where {
    display: flex;
    gap: 4px;
  }
  .where button {
    flex: 1;
    padding: 6px;
    border-radius: var(--radius-sm);
    background: var(--panel);
    font-size: 12.5px;
    border: 1px solid transparent;
  }
  .where button.sel {
    border-color: var(--accent);
    color: var(--accent);
  }
  .where button.ok {
    background: var(--accent);
    color: #fff;
  }
  .playlists {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }
  .pl {
    padding: 8px 12px 8px 16px;
  }
  .pl span {
    flex: 1;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .pl small {
    font-size: 11px;
    color: var(--muted);
  }
  .ya {
    width: 16px;
    height: 16px;
    flex-shrink: 0;
    border-radius: 50%;
    background: #fc3f1d;
    color: #fff;
    font-size: 10px;
    font-weight: 700;
    display: grid;
    place-items: center;
  }
  .hint {
    padding: 4px 16px;
    font-size: 13px;
    margin: 0;
  }
</style>
