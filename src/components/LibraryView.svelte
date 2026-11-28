<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { library } from "../lib/library.svelte";
  import { player } from "../lib/player.svelte";
  import { settings, saveSettings } from "../lib/settings.svelte";
  import { providers, yandex, ytmusic, soundcloud } from "../lib/providers/registry";
  import { nav } from "../lib/nav.svelte";
  import TrackList from "./TrackList.svelte";
  import Icon from "./Icon.svelte";

  let query = $state("");
  let source = $state<string>("all");

  // Треки каждого сервиса: у Яндекса и YouTube Music вкладка «Мне нравится», у остальных — всё, что нашлось
  let bySource = $derived.by(() => {
    if (source === "all") return library.tracks;
    if (source === "yandex") {
      void library.tracks;
      return yandex.likedIds().map((id) => library.find("yandex", id)).filter((t): t is NonNullable<typeof t> => !!t);
    }
    if (source === "ytmusic") {
      void library.tracks;
      return ytmusic.likedIds().map((id) => library.find("ytmusic", id)).filter((t): t is NonNullable<typeof t> => !!t);
    }
    if (source === "soundcloud") {
      void library.tracks;
      return soundcloud.likedIds().map((id) => library.find("soundcloud", id)).filter((t): t is NonNullable<typeof t> => !!t);
    }
    return library.tracks.filter((t) => t.providerId === source);
  });

  // Вкладки источников: показываем те, где что-то есть
  let tabs = $derived([
    { id: "all", name: "Все", count: library.tracks.length },
    ...providers
      .map((p) => ({
        id: p.id,
        name: p.id === "yandex" || p.id === "ytmusic" || p.id === "soundcloud" ? "Мне нравится" : p.name,
        count:
          p.id === "yandex"
            ? yandex.likedIds().length
            : p.id === "ytmusic"
              ? ytmusic.likedIds().length
              : p.id === "soundcloud"
                ? soundcloud.likedIds().length
                : library.tracks.filter((t) => t.providerId === p.id).length,
      }))
      .filter((t) => t.count > 0),
  ]);

  let filtered = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return bySource;
    return bySource.filter((t) => `${t.title} ${t.artist} ${t.album}`.toLowerCase().includes(q));
  });

  async function addFolder() {
    const dir = await open({ directory: true, multiple: false, title: "Папка с музыкой" });
    if (typeof dir !== "string" || settings.folders.includes(dir)) return;
    settings.folders.push(dir);
    saveSettings();
    await library.refresh();
  }

  async function removeFolder(dir: string) {
    settings.folders = settings.folders.filter((f) => f !== dir);
    saveSettings();
    await library.refresh();
  }
</script>

<section class="view">
  <div class="head">
    <div>
      <h1>Библиотека</h1>
      <p class="muted">{filtered.length} треков</p>
    </div>
    <div class="tools">
      <label class="search">
        <Icon name="search" size={16} />
        <input id="search" placeholder="Поиск: название, исполнитель, альбом (Ctrl+F)" bind:value={query} />
      </label>
      <button class="btn primary" disabled={!filtered.length} onclick={() => player.playList(filtered, 0)}>
        <Icon name="play" size={14} /> Играть всё
      </button>
    </div>
  </div>

  {#if tabs.length > 1}
    <div class="tabs">
      {#each tabs as t (t.id)}
        <button class:sel={source === t.id} onclick={() => (source = t.id)}>
          {#if t.id === "yandex"}<span class="ya">Я</span>{/if}
          {#if t.id === "ytmusic"}<span class="yt">YT</span>{/if}
          {#if t.id === "soundcloud"}<span class="sc">SC</span>{/if}
          {t.name} · {t.count}
        </button>
      {/each}
      {#if yandex.busy}<span class="muted sync">Синхронизация с Яндексом…</span>{/if}
    </div>
  {/if}

  <div class="folders" class:hidden={source === "yandex" || source === "ytmusic" || source === "soundcloud"}>
    {#each settings.folders as dir (dir)}
      <span class="chip" title={dir}>
        <Icon name="folder" size={14} />
        <span class="path">{dir}</span>
        <button title="Убрать папку" onclick={() => removeFolder(dir)}><Icon name="x" size={13} /></button>
      </span>
    {/each}
    <button class="btn" onclick={addFolder}><Icon name="plus" size={14} /> Добавить папку</button>
    {#if settings.folders.length}
      <button class="btn" disabled={library.scanning} onclick={() => library.refresh()}>
        <Icon name="refresh" size={14} /> {library.scanning ? "Сканирую…" : "Обновить"}
      </button>
    {/if}
  </div>

  {#if library.error}
    <p class="err">{library.error}</p>
  {/if}

  {#if !library.tracks.length && !library.scanning && !yandex.busy}
    <div class="empty">
      <Icon name="music" size={40} />
      <h2>Здесь пока пусто</h2>
      <p class="muted">
        Добавь папку с музыкой — плеер найдёт файлы во всех вложенных папках. Или подключи сервисы в разделе
        «Сервисы»: Яндекс Музыка, SoundCloud, YouTube Music и Spotify.
      </p>
      <div class="empty-actions">
        <button class="btn primary" onclick={addFolder}><Icon name="folder" size={15} /> Выбрать папку</button>
        <button class="btn" onclick={() => nav.go({ kind: "services" })}><Icon name="plug" size={15} /> Сервисы</button>
      </div>
    </div>
  {:else}
    <TrackList tracks={filtered} />
  {/if}
</section>

<style>
  .view {
    padding: 28px 32px 0;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: 16px;
    flex-wrap: wrap;
  }
  h1 {
    margin: 0;
    font-size: 30px;
    letter-spacing: -0.5px;
  }
  .head p {
    margin: 4px 0 0;
  }
  .tools {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 0 12px;
    color: var(--muted);
    width: 320px;
  }
  .search:focus-within {
    border-color: var(--accent);
  }
  .search input {
    flex: 1;
    background: none;
    border: none;
    outline: none;
    padding: 9px 0;
  }
  .folders {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 20px 0 18px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    max-width: 340px;
    padding: 6px 8px 6px 12px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 10px;
    color: var(--muted);
  }
  .chip .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text);
  }
  .chip button {
    display: grid;
    place-items: center;
    color: var(--muted);
    padding: 2px;
    border-radius: 6px;
  }
  .chip button:hover {
    color: var(--text);
    background: var(--panel-2);
  }
  .err {
    color: var(--danger);
    white-space: pre-wrap;
  }
  .hidden {
    display: none;
  }
  .tabs {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 18px;
  }
  .tabs button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 7px 14px;
    border-radius: 20px;
    background: var(--panel);
    border: 1px solid var(--line);
    color: var(--muted);
  }
  .tabs button.sel {
    background: var(--text);
    color: var(--bg);
    border-color: transparent;
  }
  .tabs .sync {
    margin-left: 8px;
    font-size: 13px;
  }
  .ya {
    width: 15px;
    height: 15px;
    border-radius: 50%;
    background: #fc3f1d;
    color: #fff;
    font-size: 9px;
    font-weight: 700;
    display: grid;
    place-items: center;
  }
  .yt {
    padding: 0 4px;
    border-radius: 4px;
    background: #ff0033;
    color: #fff;
    font-size: 8px;
    font-weight: 700;
    display: grid;
    place-items: center;
  }
  .sc {
    padding: 0 4px;
    border-radius: 4px;
    background: #ff5500;
    color: #fff;
    font-size: 8px;
    font-weight: 700;
    display: grid;
    place-items: center;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    padding: 60px 0;
    color: var(--muted);
  }
  .empty h2 {
    color: var(--text);
    margin: 14px 0 4px;
  }
  .empty p {
    max-width: 360px;
    margin: 0 0 18px;
  }
</style>
