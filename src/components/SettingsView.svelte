<script lang="ts">
  import { enable as enableAutostart, disable as disableAutostart, isEnabled as autostartEnabled } from "@tauri-apps/plugin-autostart";
  import type { HotkeyAction } from "../lib/types";
  import { settings, saveSettings, applyNative, applyHotkeys, hotkeyStatus } from "../lib/settings.svelte";
  import AppearanceSettings from "./AppearanceSettings.svelte";
  import LayoutSettings from "./LayoutSettings.svelte";
  import WidgetSettings from "./WidgetSettings.svelte";
  import HotkeyInput from "./HotkeyInput.svelte";
  import Toggle from "./Toggle.svelte";
  import NetworkSettings from "./NetworkSettings.svelte";
  import CacheSettings from "./CacheSettings.svelte";
  import SpeechSettings from "./SpeechSettings.svelte";
  import AboutSettings from "./AboutSettings.svelte";
  import Icon from "./Icon.svelte";

  type Tab = "look" | "ui" | "widget" | "keys" | "play" | "offline" | "text" | "net" | "about";
  let tab = $state<Tab>("look");

  const tabs: { id: Tab; label: string; icon: string }[] = [
    { id: "look", label: "Оформление", icon: "palette" },
    { id: "ui", label: "Интерфейс", icon: "layout" },
    { id: "widget", label: "Виджет", icon: "widget" },
    { id: "keys", label: "Клавиши", icon: "keyboard" },
    { id: "play", label: "Плеер", icon: "music" },
    { id: "offline", label: "Офлайн", icon: "disk" },
    { id: "text", label: "Текст песни", icon: "mic" },
    { id: "net", label: "Сеть", icon: "globe" },
    { id: "about", label: "О программе", icon: "info" },
  ];

  const actions: { id: HotkeyAction; label: string }[] = [
    { id: "toggle-widget", label: "Показать / скрыть виджет" },
    { id: "play-pause", label: "Пауза / играть" },
    { id: "next", label: "Следующий трек" },
    { id: "prev", label: "Предыдущий трек" },
    { id: "volume-up", label: "Громче" },
    { id: "volume-down", label: "Тише" },
    { id: "toggle-mute", label: "Без звука" },
    { id: "toggle-repeat", label: "Режим повтора" },
    { id: "toggle-shuffle", label: "Перемешать" },
    { id: "toggle-like", label: "Мне нравится (Яндекс)" },
  ];

  const inApp = [
    ["Пробел", "пауза / играть"],
    ["← →", "перемотка на 5 секунд"],
    ["Ctrl + ← →", "предыдущий / следующий трек"],
    ["↑ ↓", "громкость"],
    ["M", "без звука"],
    ["S", "перемешать"],
    ["R", "режим повтора"],
    ["L", "мне нравится"],
    ["Q", "очередь"],
    ["T", "текст песни"],
    ["E", "эквалайзер"],
    ["F", "режим слушания"],
    ["Ctrl + F", "поиск"],
    ["Ctrl + E", "режим редактирования интерфейса"],
  ];

  // Любое изменение настроек виджета и плеера сразу сохраняется и применяется
  let ready = false;
  $effect(() => {
    JSON.stringify(settings.widget);
    JSON.stringify(settings.playback);
    if (!ready) {
      ready = true;
      return;
    }
    saveSettings();
    applyNative();
  });

  // Автозапуск хранится в реестре Windows, поэтому читаем его оттуда, а не из настроек
  let autostart = $state(false);
  let autostartError = $state("");
  autostartEnabled().then((v) => (autostart = v)).catch(() => {});

  async function toggleAutostart() {
    autostartError = "";
    try {
      if (autostart) await enableAutostart();
      else await disableAutostart();
    } catch (e) {
      autostartError = String(e);
      autostart = await autostartEnabled().catch(() => false);
    }
  }

  function setHotkey(action: HotkeyAction, accel: string) {
    settings.hotkeys[action] = accel;
    saveSettings();
    applyHotkeys();
  }
</script>

<section class="view">
  <h1>Настройки</h1>

  <div class="tabs">
    {#each tabs as t (t.id)}
      <button class:sel={tab === t.id} onclick={() => (tab = t.id)}><Icon name={t.icon} size={16} /> {t.label}</button>
    {/each}
  </div>

  {#key tab}
    <div class="pane">
      {#if tab === "look"}
        <AppearanceSettings />
      {:else if tab === "ui"}
        <LayoutSettings />
      {:else if tab === "widget"}
        <WidgetSettings />
      {:else if tab === "keys"}
        <section class="block">
          <h3>Глобальные горячие клавиши</h3>
          <p class="muted">Работают во всей системе, даже когда плеер свёрнут. Нажми на поле, а затем нужное сочетание.</p>
          <div class="hotkeys">
            {#each actions as a (a.id)}
              <div class="hk-row">
                <span>{a.label}</span>
                <HotkeyInput value={settings.hotkeys[a.id]} onchange={(v) => setHotkey(a.id, v)} />
              </div>
            {/each}
          </div>
          <Toggle
            label="Медиаклавиши клавиатуры"
            hint="Play/Pause, Next, Previous"
            bind:checked={settings.mediaKeys}
            onchange={() => { saveSettings(); applyHotkeys(); }} />
          {#if hotkeyStatus.errors.length}
            <div class="errors">
              <b>Не удалось назначить:</b>
              {#each hotkeyStatus.errors as e (e)}<div>{e}</div>{/each}
              <small>Скорее всего, это сочетание уже занято другой программой. Выбери другое.</small>
            </div>
          {/if}
        </section>
        <section class="block">
          <h3>Клавиши внутри окна плеера</h3>
          <div class="keys">
            {#each inApp as [k, d] (k)}
              <div><kbd>{k}</kbd><span class="muted">{d}</span></div>
            {/each}
          </div>
        </section>
      {:else if tab === "play"}
        <section class="block">
          <h3>Воспроизведение</h3>
          <Toggle label="Плавная пауза" hint="Звук мягко затихает и нарастает при паузе" bind:checked={settings.playback.smoothPause} />
          <Toggle label="Продолжать с того же места" hint="После перезапуска плеер помнит очередь, трек и позицию" bind:checked={settings.playback.resume} />
        </section>
        <section class="block">
          <h3>Система</h3>
          <Toggle
            label="Запускать вместе с Windows"
            hint="Плеер стартует незаметно, сразу в трей: виджет и горячие клавиши работают с самого начала"
            bind:checked={autostart}
            onchange={toggleAutostart} />
          {#if autostartError}<small class="err">{autostartError}</small>{/if}
          <p class="muted">Крестик в окне прячет плеер в трей. Полностью закрыть его можно правым кликом по значку в трее → «Выход».</p>
        </section>
      {:else if tab === "offline"}
        <CacheSettings />
      {:else if tab === "text"}
        <SpeechSettings />
      {:else if tab === "net"}
        <NetworkSettings />
      {:else if tab === "about"}
        <AboutSettings />
      {/if}
    </div>
  {/key}
</section>

<style>
  .view {
    padding: 28px 32px 48px;
    max-width: 1180px;
  }
  h1 {
    margin: 0 0 18px;
    font-size: 30px;
  }
  .tabs {
    display: inline-flex;
    gap: 4px;
    padding: 4px;
    border-radius: calc(var(--radius) + 4px);
    background: var(--panel);
    margin-bottom: 18px;
  }
  .tabs button {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 9px 16px;
    border-radius: var(--radius);
    color: var(--muted);
    transition: background 0.15s, color 0.15s;
  }
  .tabs button:hover {
    color: var(--text);
  }
  .tabs button.sel {
    background: var(--grad);
    background-size: 200% 100%;
    animation: shimmer calc(6s * var(--anim)) linear infinite;
    color: #fff;
  }
  .pane {
    display: flex;
    flex-direction: column;
    gap: 16px;
    animation: in calc(0.3s * var(--anim)) ease-out;
  }
  @keyframes in {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  .block {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 20px 22px;
    border-radius: calc(var(--radius) + 2px);
    background: var(--panel);
    border: 1px solid var(--line);
  }
  h3 {
    margin: 0;
    font-family: var(--font-head);
    font-size: 15px;
    font-weight: 600;
  }
  p {
    margin: 0;
  }
  .hotkeys {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(420px, 1fr));
    gap: 8px 28px;
  }
  .hk-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .err {
    color: var(--danger);
  }
  .errors {
    padding: 12px 14px;
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--danger) 14%, transparent);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .keys {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 10px 24px;
  }
  .keys div {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  kbd {
    min-width: 92px;
    padding: 5px 10px;
    border-radius: 8px;
    background: var(--panel-2);
    font-family: inherit;
    font-size: 12.5px;
    text-align: center;
    box-shadow: inset 0 -2px 0 var(--panel-3);
  }
</style>
