<script lang="ts">
  import { store, type Tab } from "../lib/store.svelte";
  import Icon from "./Icon.svelte";

  let { onchange }: { onchange?: (tab: Tab) => void } = $props();

  const TABS: { id: Tab; label: string; icon: string }[] = [
    { id: "home", label: "Главная", icon: "home" },
    { id: "search", label: "Поиск", icon: "search" },
    { id: "playlists", label: "Плейлисты", icon: "list" },
    { id: "services", label: "Сервисы", icon: "globe" },
  ];

  function pick(tab: Tab) {
    if (onchange) onchange(tab);
    else store.tab = tab;
  }
</script>

<nav class="nav">
  {#each TABS as t (t.id)}
    <button class="item" class:active={store.tab === t.id} onclick={() => pick(t.id)}>
      <span class="ic"><Icon name={t.icon} size={21} /></span>
      <span class="label">{t.label}</span>
    </button>
  {/each}
</nav>

<style>
  .nav {
    display: flex;
    align-items: stretch;
    background: rgba(10, 10, 17, 0.92);
    backdrop-filter: blur(18px);
    border-top: 1px solid var(--line);
    padding-bottom: env(safe-area-inset-bottom);
    position: relative;
    z-index: 20;
  }
  .item {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 3px;
    padding: 7px 0 6px;
    color: var(--muted);
    transition: color 0.15s;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 46px;
    height: 28px;
    border-radius: 999px;
    transition: background 0.18s, color 0.15s;
  }
  .label {
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.01em;
  }
  .item.active {
    color: var(--text);
  }
  .item.active .ic {
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    color: var(--accent);
  }
</style>
