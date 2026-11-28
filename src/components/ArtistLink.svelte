<script lang="ts">
  import { nav } from "../lib/nav.svelte";

  /** Имена исполнителей, каждое кликабельно и открывает карточку */
  let { artist, artistId }: { artist: string; artistId?: string } = $props();
  let names = $derived(artist ? artist.split(/,\s*/).filter(Boolean) : []);
</script>

{#if names.length}
  {#each names as n, i (i)}
    {#if i > 0}<span class="sep">, </span>{/if}<button
      class="a"
      title="Карточка исполнителя"
      onclick={(e) => { e.stopPropagation(); nav.artist(n, i === 0 ? artistId : undefined); }}
      ondblclick={(e) => e.stopPropagation()}>{n}</button>
  {/each}
{:else}
  <span>Неизвестный исполнитель</span>
{/if}

<style>
  .a {
    display: inline;
    padding: 0;
    font: inherit;
    color: inherit;
    background: none;
    border: 0;
    cursor: pointer;
  }
  .a:hover {
    color: var(--text);
    text-decoration: underline;
    text-underline-offset: 2px;
  }
</style>
