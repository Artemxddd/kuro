<script lang="ts">
  import { searchAll, store } from "../lib/store.svelte";
  import TrackRow from "./TrackRow.svelte";
  import Icon from "./Icon.svelte";

  let input = $state("");

  const QUICK = ["Эммиу", "Ruslan", "Земфира", "Daft Punk", "Монеточка"];

  async function go(q = input) {
    input = q;
    await searchAll(q);
  }

  $effect(() => {
    const q = store.query;
    if (q && q !== input) input = q;
  });
</script>

<div class="page">
  <header class="head">
    <h1>Поиск</h1>
  </header>

  <div class="bar">
    <input
      class="mfield"
      type="search"
      placeholder="Название или исполнитель"
      bind:value={input}
      onkeydown={(e) => e.key === "Enter" && go()}
      enterkeyhint="search" />
    <button class="mbtn solid" onclick={() => go()} aria-label="Найти" disabled={store.searching}>
      <Icon name="search" size={20} />
    </button>
  </div>

  {#if !store.query}
    <section class="block">
      <h2 class="muted small">Популярные запросы</h2>
      <div class="quick">
        {#each QUICK as q (q)}
          <button class="pill" onclick={() => go(q)}>{q}</button>
        {/each}
      </div>
    </section>

    <section class="card note">
      <b>Где искать</b>
      <p class="muted">
        YouTube Music и SoundCloud — полные треки без подписки. Яндекс и Spotify подключаются в разделе
        «Сервисы»; у Spotify без подписки доступны только 30-секундные отрывки.
      </p>
    </section>
  {:else if store.searching}
    <div class="card center"><span class="muted">Ищу…</span></div>
  {:else if store.searchError}
    <div class="card center"><span class="muted">{store.searchError}</span></div>
  {:else}
    {#each store.results as group (group.id)}
      {#if group.tracks.length}
        <section class="block">
          <div class="title">
            <h2>{group.name}</h2>
            <span class="muted count">{group.tracks.length}</span>
          </div>
          <div class="list">
            {#each group.tracks as t (t.providerId + t.id)}
              <TrackRow track={t} list={group.tracks} />
            {/each}
          </div>
        </section>
      {/if}
    {/each}
    {#if !store.results.some((g) => g.tracks.length)}
      <div class="card center"><span class="muted">Ничего не нашлось</span></div>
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
  .head h1 {
    font-size: 26px;
  }
  .bar {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .bar .mfield {
    flex: 1;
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
  .center {
    text-align: center;
    padding: 22px 14px;
    font-size: 13px;
  }
  .quick {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .pill {
    padding: 8px 14px;
    border-radius: 999px;
    background: var(--surface);
    border: 1px solid var(--line);
    font-size: 13px;
  }
  .small {
    font-size: 12px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .note b {
    font-size: 13.5px;
  }
  .note p {
    margin: 6px 0 0;
    font-size: 12.5px;
    line-height: 1.5;
  }
</style>
