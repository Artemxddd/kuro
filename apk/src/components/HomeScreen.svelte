<script lang="ts">
  import { anyConnected, buildMix, loadLibrary, loadServices, store } from "../lib/store.svelte";
  import { player } from "../lib/player.svelte";
  import TrackRow from "./TrackRow.svelte";
  import Icon from "./Icon.svelte";

  let ready = $state(false);

  $effect(() => {
    void (async () => {
      await loadServices();
      await loadLibrary();
      ready = true;
      // Подборка строится, только когда есть любимые треки
      if (store.liked.length) void buildMix();
    })();
  });

  function playMix() {
    if (!store.mix.length) return;
    player.playNow(store.mix[0], store.mix);
  }
</script>

<div class="page">
  <header class="head">
    <div>
      <h1>KURO</h1>
      <p class="muted">Музыка с телефона — из своих сервисов и без подписки</p>
    </div>
    <button class="mbtn solid" onclick={() => (store.tab = "search")} aria-label="Поиск">
      <Icon name="search" size={20} />
    </button>
  </header>

  <!-- Первый запуск -->
  {#if !ready}
    <div class="card center"><span class="muted">Загружаю…</span></div>
  {:else if !anyConnected()}
    <section class="card hello">
      <div class="hello-ic"><Icon name="sparkles" size={22} /></div>
      <h2>Слушайте без подписки</h2>
      <p class="muted">
        YouTube Music и SoundCloud отдают полные треки без платной подписки — ищите и слушайте прямо сейчас.
        Вход в аккаунт нужен только для своей библиотеки.
      </p>
      <button class="mbtn-text primary" onclick={() => (store.tab = "search")}>Найти музыку</button>
    </section>
  {/if}

  <!-- Мой эфир -->
  {#if ready}
    <section class="block">
      <div class="title">
        <h2>Мой эфир</h2>
        {#if store.mix.length}
          <button class="mbtn-text" onclick={playMix}>
            <Icon name="play" size={14} /> Играть
          </button>
        {:else}
          <button class="mbtn-text" onclick={() => buildMix()} disabled={store.mixState === "loading"}>
            <Icon name="refresh" size={14} />
            {store.mixState === "loading" ? "Собираю…" : "Собрать"}
          </button>
        {/if}
      </div>

      {#if store.mixState === "loading"}
        <div class="card center"><span class="muted">Ищу похожих…</span></div>
      {:else if store.mixError}
        <div class="card center"><span class="muted">{store.mixError}</span></div>
      {:else if store.mix.length}
        <div class="list">
          {#each store.mix as t (t.providerId + t.id)}
            <TrackRow track={t} list={store.mix} />
          {/each}
        </div>
      {:else}
        <div class="card center">
          <span class="muted">Подборка появится, когда будут любимые треки</span>
        </div>
      {/if}
    </section>
  {/if}

  <!-- Любимое -->
  {#if ready && store.liked.length}
    <section class="block">
      <div class="title">
        <h2>Любимое</h2>
        <span class="muted count">{store.liked.length}</span>
      </div>
      <div class="list">
        {#each store.liked.slice(0, 50) as t (t.providerId + t.id)}
          <TrackRow track={t} list={store.liked} />
        {/each}
      </div>
    </section>
  {/if}

  <!-- Сервисы -->
  {#if ready}
    <section class="block">
      <div class="title">
        <h2>Сервисы</h2>
        <button class="mbtn-text" onclick={() => (store.tab = "services")}>Все</button>
      </div>
      <div class="chips">
        <button class="chip" onclick={() => (store.tab = "services")}>
          <span class="logo sc">SC</span>
          <span>{store.sc.connected ? store.sc.name : "SoundCloud"}</span>
          {#if store.sc.connected}<Icon name="check" size={15} />{/if}
        </button>
        <button class="chip" onclick={() => (store.tab = "services")}>
          <span class="logo yt">YT</span>
          <span>{store.yt.connected ? store.yt.name : "YouTube Music"}</span>
          {#if store.yt.connected}<Icon name="check" size={15} />{/if}
        </button>
        <button class="chip" onclick={() => (store.tab = "services")}>
          <span class="logo ya">Я</span>
          <span>{store.yandex.connected ? store.yandex.name : "Яндекс"}</span>
          {#if store.yandex.connected}<Icon name="check" size={15} />{/if}
        </button>
        <button class="chip" onclick={() => (store.tab = "services")}>
          <span class="logo sp">SP</span>
          <span>{store.spotify.connected ? store.spotify.name : "Spotify"}</span>
          {#if store.spotify.connected}<Icon name="check" size={15} />{/if}
        </button>
      </div>
      <p class="muted hint">
        Spotify без подписки даёт только 30-секундные отрывки — это ограничение сервиса.
      </p>
    </section>
  {/if}
</div>

<style>
  .page {
    padding: 16px 14px 28px;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .head h1 {
    font-size: 28px;
    letter-spacing: -0.03em;
  }
  .head p {
    margin: 4px 0 0;
    font-size: 12.5px;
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
    gap: 10px;
  }
  .title h2 {
    font-size: 17px;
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
    padding: 20px 14px;
    font-size: 13px;
  }
  .hello {
    display: flex;
    flex-direction: column;
    gap: 10px;
    align-items: flex-start;
    background: linear-gradient(140deg, color-mix(in srgb, var(--accent) 13%, transparent), transparent 70%);
  }
  .hello h2 {
    font-size: 17px;
  }
  .hello p {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.5;
  }
  .hello-ic {
    width: 42px;
    height: 42px;
    border-radius: 14px;
    display: grid;
    place-items: center;
    background: var(--grad);
    color: #04120e;
  }
  .chips {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .chip {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--line);
    font-size: 12.5px;
    text-align: left;
    min-width: 0;
  }
  .chip span:not(.logo) {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .logo {
    width: 26px;
    height: 26px;
    flex-shrink: 0;
    border-radius: 8px;
    display: grid;
    place-items: center;
    font-size: 9.5px;
    font-weight: 800;
    color: #05050a;
  }
  .sc { background: linear-gradient(135deg, #ff5c39, #ff9b3d); color: #fff; }
  .ya { background: linear-gradient(135deg, #ffdb4d, #ff8f3d); }
  .yt { background: linear-gradient(135deg, #ff0033, #ff5b3d); color: #fff; }
  .sp { background: linear-gradient(135deg, #1ed760, #14b84a); color: #04140a; }
  .hint {
    margin: 0;
    font-size: 11.5px;
    line-height: 1.45;
  }
</style>
