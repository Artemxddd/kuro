<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { invoke } from "@tauri-apps/api/core";
  import Icon from "./Icon.svelte";
  import ServiceBadges from "./ServiceBadges.svelte";
  import { nav } from "../lib/nav.svelte";
  import logo from "../assets/logo.png";

  const win = getCurrentWindow();

  let text = $state("");
  // Поле показывает текст текущего поиска; уйдя со страницы поиска, его можно не очищать
  $effect(() => {
    if (nav.view.kind === "search") text = nav.view.query;
  });

  function onInput() {
    nav.search(text);
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      text = "";
      (e.currentTarget as HTMLInputElement).blur();
      if (nav.view.kind === "search") nav.goBack();
    } else if (e.key === "Enter") nav.search(text);
  }
</script>

<header class="titlebar" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>
    <span class="logo"><img src={logo} alt="" /></span>
    KURO
  </div>
  <div class="nav">
    <button class="nbtn" title="Назад (Alt+←)" disabled={!nav.canBack} onclick={() => nav.goBack()}><Icon name="back" size={16} /></button>
    <button class="nbtn" title="Вперёд (Alt+→)" disabled={!nav.canForward} onclick={() => nav.goForward()}><Icon name="forward" size={16} /></button>
    <label class="search" class:on={nav.view.kind === "search"}>
      <Icon name="search" size={15} />
      <input
        id="global-search"
        placeholder="Треки, исполнители, альбомы (Ctrl+F)"
        bind:value={text}
        oninput={onInput}
        onfocus={() => text.trim() && nav.search(text)}
        onkeydown={onKey}
        spellcheck="false" />
      {#if text}<button class="clear" title="Очистить" onclick={() => { text = ""; nav.search(""); }}><Icon name="x" size={13} /></button>{/if}
    </label>
  </div>
  <div class="actions">
    <ServiceBadges />
    <button class="wbtn" title="Показать/скрыть виджет (если выключен, включит снова)" onclick={() => invoke("toggle_widget")}>
      <Icon name="widget" size={15} />
    </button>
    <button class="wbtn" title="Свернуть" onclick={() => win.minimize()}><Icon name="minus" size={15} /></button>
    <button class="wbtn" title="Развернуть" onclick={() => win.toggleMaximize()}><Icon name="square" size={13} /></button>
    <button class="wbtn close" title="Спрятать в трей (музыка продолжит играть)" onclick={() => win.hide()}>
      <Icon name="x" size={15} />
    </button>
  </div>
</header>

<style>
  .titlebar {
    height: 42px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-left: 18px;
    flex-shrink: 0;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    font-family: var(--font-head);
    font-weight: 600;
    font-size: 13px;
    letter-spacing: 0.02em;
  }
  .logo {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 7px;
    overflow: hidden;
    flex-shrink: 0;
  }
  .logo img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .actions {
    display: flex;
    height: 100%;
  }
  .nav {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 4px;
    max-width: 560px;
    margin: 0 20px 0 40px;
  }
  .nbtn {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--text);
    background: var(--panel);
  }
  .nbtn:disabled {
    opacity: 0.35;
  }
  .nbtn:not(:disabled):hover {
    background: var(--panel-2);
  }
  .search {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 30px;
    margin-left: 6px;
    padding: 0 10px 0 12px;
    border-radius: 99px;
    background: var(--panel);
    color: var(--muted);
    border: 1px solid transparent;
    transition: border-color 0.15s, background 0.15s;
  }
  .search:focus-within,
  .search.on {
    border-color: color-mix(in srgb, var(--accent) 60%, transparent);
    background: var(--panel-2);
  }
  .search input {
    flex: 1;
    min-width: 0;
    background: none;
    border: 0;
    outline: none;
    color: var(--text);
    font: inherit;
    font-size: 13px;
  }
  .clear {
    display: grid;
    place-items: center;
    color: var(--muted);
  }
  .wbtn {
    width: 46px;
    height: 100%;
    display: grid;
    place-items: center;
    color: var(--muted);
  }
  .wbtn:hover {
    background: var(--panel-2);
    color: var(--text);
  }
  .wbtn.close:hover {
    background: #e81123;
    color: #fff;
  }
</style>
