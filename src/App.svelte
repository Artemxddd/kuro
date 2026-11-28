<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { viewKey } from "./lib/view";
  import { nav } from "./lib/nav.svelte";
  import { library } from "./lib/library.svelte";
  import { player } from "./lib/player.svelte";
  import { yandex, spotify, ytAccount, soundcloud } from "./lib/providers/registry";
  import { applyHotkeys, applyNative, saveSettings, settings } from "./lib/settings.svelte";
  import { applyAppearance, syncWindowBackground } from "./lib/theme";
  import { initNetwork } from "./lib/net.svelte";
  import { migrateLegacyScope } from "./lib/storage";
  import { cache } from "./lib/cache.svelte";
  import { listen } from "./lib/listen.svelte";
  import { isEditing, drag, togglePanel, setEditing, PANEL_TITLES } from "./lib/layout.svelte";
  import Background from "./components/Background.svelte";
  import TitleBar from "./components/TitleBar.svelte";
  import DockZone from "./components/DockZone.svelte";
  import LayoutEditBar from "./components/LayoutEditBar.svelte";
  import ListenView from "./components/ListenView.svelte";
  import LibraryView from "./components/LibraryView.svelte";
  import MixView from "./components/MixView.svelte";
  import PlaylistView from "./components/PlaylistView.svelte";
  import ServicesView from "./components/ServicesView.svelte";
  import SettingsView from "./components/SettingsView.svelte";
  import ImportView from "./components/ImportView.svelte";
  import SearchView from "./components/SearchView.svelte";
  import ArtistView from "./components/ArtistView.svelte";
  import AlbumView from "./components/AlbumView.svelte";

  let view = $derived(nav.view);
  let currentPlaylist = $derived.by(() => {
    const v = view;
    return v.kind === "playlist"
      ? library.playlists.find((p) => p.id === v.id && p.providerId === v.providerId)
      : undefined;
  });

  // Оформление применяется сразу при любом изменении и передаётся виджету (шрифт, цвета)
  let ready = false;
  /** Внешний вид + цвет фона окна (по краям не должно быть белой полосы) */
  function refreshAppearance() {
    applyAppearance(settings.appearance);
    syncWindowBackground(settings.appearance);
  }
  $effect(() => {
    refreshAppearance();
    JSON.stringify(settings.appearance);
    if (!ready) {
      ready = true;
      return;
    }
    saveSettings();
    applyNative();
  });

  // Анимации фона не тратят ресурсы, пока окно спрятано
  function onVisibility() {
    document.documentElement.classList.toggle("paused", document.hidden);
  }

  // Клавиши внутри окна (не срабатывают, когда курсор в поле ввода)
  function onKey(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (e.ctrlKey && e.code === "KeyF") {
      e.preventDefault();
      document.getElementById("global-search")?.focus();
      return;
    }
    if (e.altKey && (e.code === "ArrowLeft" || e.code === "ArrowRight")) {
      e.preventDefault();
      e.code === "ArrowLeft" ? nav.goBack() : nav.goForward();
      return;
    }
    // Отдельный режим редактирования интерфейса
    if (e.ctrlKey && e.code === "KeyE") {
      e.preventDefault();
      setEditing(!isEditing());
      return;
    }
    if (t.closest("input, textarea, select, [contenteditable]")) return;
    const ctrl = e.ctrlKey || e.metaKey;
    switch (e.code) {
      case "Space": player.togglePlay(); break;
      case "ArrowRight": ctrl ? player.next(true) : player.seek(player.position + 5); break;
      case "ArrowLeft": ctrl ? player.prev() : player.seek(player.position - 5); break;
      case "ArrowUp": player.setVolume(player.volume + 0.05); break;
      case "ArrowDown": player.setVolume(player.volume - 0.05); break;
      case "KeyM": if (!ctrl) player.toggleMute(); else return; break;
      case "KeyS": if (!ctrl) player.toggleShuffle(); else return; break;
      case "KeyR": if (!ctrl) player.cycleRepeat(); else return; break;
      case "KeyL": if (!ctrl) player.toggleLike(); else return; break;
      case "KeyQ": if (!ctrl) togglePanel("queue"); else return; break;
      case "KeyT": if (!ctrl) togglePanel("lyrics"); else return; break;
      case "KeyE": if (!ctrl) togglePanel("eq"); else return; break;
      case "KeyF":
        if (!ctrl) {
          listen.toggle();
          break;
        }
        document.getElementById("global-search")?.focus();
        break;
      case "Backspace": nav.goBack(); break;
      case "Escape":
        if (isEditing()) setEditing(false);
        break;
      default: return;
    }
    e.preventDefault();
  }

  onMount(async () => {
    // Данные старых локальных профилей переезжают в общие ключи
    migrateLegacyScope();
    await initNetwork();
    await ytAccount.load();
    await soundcloud.load();
    await library.init();
    await player.init();
    await cache.init();
    await applyHotkeys();
    // Окно снова на экране — мягкое появление вместо резкого показа
    getCurrentWindow()
      .onFocusChanged(({ payload }) => {
        if (!payload) return;
        wake = false;
        requestAnimationFrame(() => (wake = true));
      })
      .then((un) => (unlisten = un))
      .catch(() => {});
  });

  onDestroy(() => unlisten?.());

  /** Окно только что вернулось на экран: проиграть анимацию появления */
  let wake = $state(false);
  let unlisten: (() => void) | undefined;
</script>

<svelte:window onkeydown={onKey} onmouseup={(e) => { if (e.button === 3) nav.goBack(); else if (e.button === 4) nav.goForward(); }} />
<svelte:document onvisibilitychange={onVisibility} />

<Background appearance={settings.appearance} />

<div class="app" class:wake>
  <TitleBar />
  {#if isEditing()}
    <LayoutEditBar />
  {/if}
  <div class="main">
    <DockZone zone="left" />
    <main class="content glass">
      {#key viewKey(view)}
        <div class="page" class:fwd={nav.direction > 0} class:back={nav.direction < 0}>
          {#if view.kind === "library"}
            <LibraryView />
          {:else if view.kind === "mix"}
            <MixView />
          {:else if view.kind === "playlist" && currentPlaylist}
            <PlaylistView playlist={currentPlaylist} ondeleted={() => nav.go({ kind: "library" })} />
          {:else if view.kind === "services"}
            <ServicesView onimport={() => nav.go({ kind: "import" })} />
          {:else if view.kind === "search"}
            <SearchView query={view.query} />
          {:else if view.kind === "artist"}
            <ArtistView name={view.name} id={view.id} />
          {:else if view.kind === "album"}
            <AlbumView id={view.id} />
          {:else if view.kind === "import"}
            <ImportView />
          {:else if view.kind === "settings"}
            <SettingsView />
          {/if}
        </div>
      {/key}
    </main>
    <DockZone zone="right" />
  </div>
  <DockZone zone="bottom" />
</div>

<!-- Панель, которую тянут мышью: показывает, куда она встанет -->
{#if drag.id}
  <div class="ghost" style="left: {drag.x + 14}px; top: {drag.y + 14}px">{PANEL_TITLES[drag.id]}</div>
{/if}

<!-- Полноэкранный режим слушания трека -->
{#if listen.open}
  <ListenView />
{/if}

<!-- Тонкая рамка по краю окна -->
<div class="window-frame" aria-hidden="true"></div>

<style>
  .app {
    position: relative;
    z-index: 1;
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  /* Корневой блок нельзя прятать через display:none: у скрытых блоков пропадает
     размер, из-за чего графика ломается и интерфейс не рисуется */
  .main {
    flex: 1;
    display: flex;
    min-height: 0;
    gap: 8px;
    padding: 0 8px;
  }
  .content {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    border-radius: calc(var(--radius) + 4px);
    position: relative;
  }
  .content::before {
    content: "";
    position: absolute;
    inset: 0 0 auto;
    height: 280px;
    background: radial-gradient(120% 100% at 0% 0%, color-mix(in srgb, var(--accent) calc(var(--glow) * 22%), transparent), transparent 70%);
    pointer-events: none;
  }
  .page {
    position: relative;
  }
  /* Переход между экранами: вперёд — вправо, назад — влево */
  .page.fwd {
    animation: page-fwd calc(0.34s * var(--anim)) cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .page.back {
    animation: page-back calc(0.34s * var(--anim)) cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  @keyframes page-fwd {
    from {
      opacity: 0;
      transform: translate3d(28px, 0, 0) scale(0.99);
      filter: blur(7px);
    }
    to {
      opacity: 1;
      transform: none;
      filter: blur(0);
    }
  }
  @keyframes page-back {
    from {
      opacity: 0;
      transform: translate3d(-28px, 0, 0) scale(0.99);
      filter: blur(7px);
    }
    to {
      opacity: 1;
      transform: none;
      filter: blur(0);
    }
  }
  /* Окно вернулось на экран: мягкое появление */
  .app.wake {
    animation: wake calc(0.34s * var(--anim)) cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  @keyframes wake {
    from {
      opacity: 0;
      transform: scale(0.985) translate3d(0, 8px, 0);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  /* Подпись под курсором, пока тянут панель */
  .ghost {
    position: fixed;
    z-index: 800;
    pointer-events: none;
    padding: 6px 12px;
    border-radius: var(--radius-sm);
    background: var(--glass-strong);
    border: 1px solid color-mix(in srgb, var(--accent) 55%, transparent);
    color: var(--text);
    font-size: 12.5px;
    font-weight: 600;
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45);
  }
</style>
