<script lang="ts">
  import { appInfo } from "./lib/api";
  import { store, type Tab } from "./lib/store.svelte";
  import BottomNav from "./components/BottomNav.svelte";
  import HomeScreen from "./components/HomeScreen.svelte";
  import MiniPlayer from "./components/MiniPlayer.svelte";
  import NowPlaying from "./components/NowPlaying.svelte";
  import PlaylistsScreen from "./components/PlaylistsScreen.svelte";
  import SearchScreen from "./components/SearchScreen.svelte";
  import ServicesScreen from "./components/ServicesScreen.svelte";

  /** Открыт ли полноэкранный плеер */
  let nowOpen = $state(false);
  /** Сколько записей истории мы добавили — столько же раз вернётся кнопка «Назад» */
  let pushed = 0;
  /** Следующий переход по истории нужно пропустить: мы сами его сделали */
  let ignorePop = false;

  $effect(() => {
    appInfo()
      .then((i) => (store.version = i.version))
      .catch(() => {});
  });

  /** Добавляет запись в историю, чтобы кнопка «Назад» на телефоне работала */
  function push() {
    try {
      history.pushState({ kuro: true }, "");
      pushed++;
    } catch {
      /* история недоступна — кнопка «Назад» просто закроет приложение */
    }
  }

  function openPlayer() {
    if (nowOpen) return;
    nowOpen = true;
    push();
  }

  function closePlayer() {
    if (!nowOpen) return;
    nowOpen = false;
    if (pushed > 0) {
      pushed--;
      ignorePop = true;
      history.back();
    }
  }

  /** Переход между вкладками тоже кладётся в историю */
  function goto(tab: Tab) {
    store.tab = tab;
  }

  /** Уход с главной на другую вкладку — тоже запись в истории */
  let lastTab: Tab = "home";
  $effect(() => {
    const t = store.tab;
    if (t === lastTab) return;
    lastTab = t;
    if (t !== "home") push();
  });

  function onPop() {
    if (ignorePop) {
      ignorePop = false;
      return;
    }
    pushed = Math.max(0, pushed - 1);
    if (nowOpen) nowOpen = false;
    else if (store.tab !== "home") store.tab = "home";
  }
</script>

<svelte:window onpopstate={onPop} onkeydown={(e) => e.key === "Escape" && closePlayer()} />

<div class="app">
  <main class="screen">
    {#if store.tab === "home"}
      <HomeScreen />
    {:else if store.tab === "search"}
      <SearchScreen />
    {:else if store.tab === "playlists"}
      <PlaylistsScreen />
    {:else}
      <ServicesScreen />
    {/if}
  </main>

  <MiniPlayer onopen={openPlayer} />
  <BottomNav onchange={goto} />

  {#if nowOpen}
    <NowPlaying onclose={closePlayer} />
  {/if}
</div>

<style>
  .app {
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--bg);
  }
  .screen {
    flex: 1;
    overflow-y: auto;
    -webkit-overflow-scrolling: touch;
  }
</style>
