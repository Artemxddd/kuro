<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { WidgetCorner, WidgetLayout, WidgetStyle } from "../lib/types";
  import { settings, defaultSettings } from "../lib/settings.svelte";
  import { player } from "../lib/player.svelte";
  import { FONTS } from "../lib/theme";
  import WidgetCard from "./WidgetCard.svelte";
  import Slider from "./Slider.svelte";
  import Toggle from "./Toggle.svelte";
  import Chips from "./Chips.svelte";
  import Icon from "./Icon.svelte";

  const w = settings.widget;

  const corners: { id: WidgetCorner; label: string }[] = [
    { id: "top-left", label: "↖" },
    { id: "top-center", label: "↑" },
    { id: "top-right", label: "↗" },
    { id: "bottom-left", label: "↙" },
    { id: "bottom-center", label: "↓" },
    { id: "bottom-right", label: "↘" },
  ];

  const styles: { id: WidgetStyle; label: string }[] = [
    { id: "glass", label: "Стекло" },
    { id: "aurora", label: "Перелив" },
    { id: "solid", label: "Плотный" },
    { id: "light", label: "Светлый" },
    { id: "minimal", label: "Минимал" },
  ];

  const layouts: { id: WidgetLayout; label: string; hint: string; sizes: { label: string; width: number; height: number }[] }[] = [
    {
      id: "classic",
      label: "Классика",
      hint: "обложка слева, всё в строку",
      sizes: [
        { label: "Маленький", width: 300, height: 64 },
        { label: "Средний", width: 380, height: 124 },
        { label: "Большой", width: 460, height: 150 },
      ],
    },
    {
      id: "cover",
      label: "Обложка",
      hint: "арт во всю карточку",
      sizes: [
        { label: "Маленький", width: 200, height: 200 },
        { label: "Средний", width: 260, height: 260 },
        { label: "Большой", width: 340, height: 340 },
      ],
    },
    {
      id: "pill",
      label: "Капсула",
      hint: "узкая, с крутящейся пластинкой",
      sizes: [
        { label: "Маленький", width: 260, height: 52 },
        { label: "Средний", width: 330, height: 60 },
        { label: "Большой", width: 420, height: 72 },
      ],
    },
    {
      id: "vertical",
      label: "Вертикальный",
      hint: "карточка: обложка сверху",
      sizes: [
        { label: "Маленький", width: 210, height: 300 },
        { label: "Средний", width: 250, height: 350 },
        { label: "Большой", width: 300, height: 420 },
      ],
    },
  ];
  let sizes = $derived(layouts.find((l) => l.id === (w.layout ?? "classic"))!.sizes);

  function pickLayout(id: WidgetLayout) {
    if (w.layout === id) return;
    w.layout = id;
    const m = layouts.find((l) => l.id === id)!.sizes[1];
    w.width = m.width;
    w.height = m.height;
  }

  function reset() {
    Object.assign(w, defaultSettings().widget);
  }
</script>

<section class="block">
  <div class="head">
    <h3><Icon name="widget" size={16} /> Мини-виджет</h3>
    <div class="row-btns">
      <button class="btn" disabled={!w.enabled} onclick={() => invoke("show_widget")}>Показать</button>
      <button class="btn" onclick={reset}>Сбросить</button>
    </div>
  </div>

  <Toggle
    label="Виджет включён"
    hint="Выключенный виджет не появляется сам: ни при наведении, ни при смене трека. Вернуть его можно здесь, кнопкой в заголовке окна, из трея или горячей клавишей"
    bind:checked={w.enabled} />

  <div class="layout" class:off={!w.enabled}>
    <div class="controls">
      <span class="label">Вид</span>
      <div class="layouts">
        {#each layouts as l (l.id)}
          <button class="lay" class:sel={(w.layout ?? "classic") === l.id} onclick={() => pickLayout(l.id)}>
            <span class="mini m-{l.id}"><i></i><i></i><i></i></span>
            <b>{l.label}</b>
            <small>{l.hint}</small>
          </button>
        {/each}
      </div>

      <span class="label">Положение на экране</span>
      <div class="pos">
        <div class="corners">
          {#each corners as c (c.id)}
            <button class:sel={w.corner === c.id} onclick={() => (w.corner = c.id)}>{c.label}</button>
          {/each}
        </div>
        <button class="free" class:sel={w.corner === "free"} onclick={() => (w.corner = "free")}>
          Свободно<small>там, куда перетащишь</small>
        </button>
      </div>

      <span class="label">Размер</span>
      <div class="chips-row">
        {#each sizes as s (s.label)}
          <button class="chip" class:sel={w.width === s.width && w.height === s.height} onclick={() => { w.width = s.width; w.height = s.height; }}>{s.label}</button>
        {/each}
      </div>
      <Slider label="Ширина" bind:value={w.width} min={180} max={640} step={4} />
      <Slider label="Высота" bind:value={w.height} min={48} max={480} step={2} />
      <Slider label="Отступ от края" bind:value={w.margin} min={0} max={80} step={2} />

      <span class="label">Внешний вид</span>
      <Chips options={styles} bind:value={w.style} />
      <Slider label="Непрозрачность" bind:value={w.opacity} min={0.3} max={1} step={0.02} format={(v) => `${Math.round(v * 100)}%`} />
      <Slider label="Скругление" bind:value={w.radius} min={0} max={40} />
      <Toggle label="Обложка" bind:checked={w.showCover} />
      <Toggle label="Громкость" bind:checked={w.showVolume} />
      <Toggle label="Строка текста песни" hint="Вместо исполнителя, когда у трека есть синхронизированный текст" bind:checked={w.showLyrics} />
    </div>

    <div class="preview-wrap">
      <span class="label">Превью</span>
      <div class="screen" style="--k: {Math.min(0.7, 230 / Math.max(w.height, 1), 300 / Math.max(w.width, 1))}">
        <div
          class="preview"
          class:tl={w.corner === "top-left"}
          class:tc={w.corner === "top-center"}
          class:tr={w.corner === "top-right"}
          class:bl={w.corner === "bottom-left"}
          class:bc={w.corner === "bottom-center"}
          class:br={w.corner === "bottom-right"}
          class:fr={w.corner === "free"}
          style="width: {w.width}px; height: {w.height}px">
          <WidgetCard
            state={player.snapshot()}
            ws={w}
            accent={settings.appearance.accent}
            accent2={settings.appearance.accent2}
            font={FONTS[settings.appearance.font].css}
            oncommand={(c) => player.handle(c)}
            onclose={() => {}}
            onpin={() => {}}
            ondisable={() => (w.enabled = false)} />
        </div>
      </div>
      <small class="muted">Колесо мыши над виджетом меняет громкость. Тянуть можно за свободное место.</small>
    </div>
  </div>
</section>

<section class="block">
  <h3>Как появляется</h3>
  <div class="row">
    <span class="text">
      При наведении курсора
      <small>Задержи курсор на месте виджета (или в углу экрана), и он выедет; уведёшь курсор, и он спрячется</small>
    </span>
    <Chips options={[{ id: "off", label: "Выкл" }, { id: "spot", label: "На месте виджета" }, { id: "corner", label: "В углу экрана" }]} bind:value={w.hover} />
  </div>
  {#if w.hover !== "off"}
    <Slider label="Задержка" bind:value={w.hoverDelay} min={100} max={1500} step={50} format={(v) => `${(v / 1000).toFixed(2)} с`} />
    <Toggle
      label="Только когда играет музыка"
      hint="На паузе виджет не выезжает при наведении"
      bind:checked={w.hoverOnlyWhenPlaying} />
    <Toggle
      label="Не вылезать, пока открыто приложение"
      hint="Пока вы в самом плеере, виджет из угла не появляется. Закроете окно (оно прячется в трей) — снова появится"
      bind:checked={w.hideWhenAppOpen} />
  {/if}
  <Toggle label="При наведении на значок в трее" bind:checked={w.trayHover} />
  <div class="row">
    <span class="text">Клик по значку в трее</span>
    <Chips options={[{ id: "main", label: "Открывает плеер" }, { id: "widget", label: "Показывает виджет" }]} bind:value={w.trayClick} />
  </div>
  <Toggle label="При смене трека" bind:checked={w.showOnTrackChange} />
  <Toggle label="При управлении горячими клавишами" bind:checked={w.showOnHotkey} />
  <Slider label="Автоскрытие" bind:value={w.autoHide} min={0} max={30} format={(v) => (v ? `${v} с` : "выкл")} />
  <Toggle label="Закрепить" hint="Виджет не прячется сам. То же делает кнопка-булавка на виджете" bind:checked={w.pinned} />
</section>

<style>
  .block {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 20px 22px;
    border-radius: calc(var(--radius) + 2px);
    background: var(--panel);
    border: 1px solid var(--line);
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  h3 {
    margin: 0;
    font-family: var(--font-head);
    font-size: 15px;
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .label {
    font-size: 11.5px;
    text-transform: uppercase;
    letter-spacing: 0.6px;
    color: var(--muted);
    margin-top: 6px;
  }
  .row-btns {
    display: flex;
    gap: 8px;
  }
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.05fr);
    gap: 28px;
  }
  .controls {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .off {
    opacity: 0.45;
    pointer-events: none;
    filter: grayscale(0.6);
  }
  .layouts {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }
  .lay {
    display: grid;
    grid-template-columns: 54px 1fr;
    grid-template-rows: auto auto;
    column-gap: 10px;
    align-items: center;
    text-align: left;
    padding: 10px;
    border-radius: var(--radius-sm);
    background: var(--panel-2);
    border: 1px solid transparent;
  }
  .lay b {
    font-size: 13px;
    font-weight: 600;
  }
  .lay small {
    grid-column: 2;
    font-size: 11px;
    color: var(--muted);
  }
  .mini {
    grid-row: span 2;
    width: 54px;
    height: 38px;
    border-radius: 6px;
    background: var(--panel-3);
    position: relative;
    overflow: hidden;
  }
  .mini i {
    position: absolute;
    background: var(--accent);
    border-radius: 2px;
    opacity: 0.85;
  }
  .m-classic i:nth-child(1) { left: 4px; top: 6px; width: 16px; height: 26px; }
  .m-classic i:nth-child(2) { left: 24px; top: 9px; width: 24px; height: 4px; opacity: 0.6; }
  .m-classic i:nth-child(3) { left: 24px; top: 22px; width: 18px; height: 6px; border-radius: 3px; }
  .m-cover i:nth-child(1) { left: 13px; top: 2px; width: 28px; height: 34px; opacity: 0.5; }
  .m-cover i:nth-child(2) { left: 16px; top: 22px; width: 20px; height: 3px; }
  .m-cover i:nth-child(3) { left: 20px; top: 28px; width: 14px; height: 5px; border-radius: 3px; }
  .m-pill i:nth-child(1) { left: 5px; top: 13px; width: 12px; height: 12px; border-radius: 50%; }
  .m-pill i:nth-child(2) { left: 20px; top: 17px; width: 18px; height: 4px; opacity: 0.6; }
  .m-pill i:nth-child(3) { left: 40px; top: 15px; width: 9px; height: 8px; border-radius: 4px; }
  .m-pill { background: linear-gradient(var(--panel-3), var(--panel-3)) center / 50px 18px no-repeat, var(--panel-2); }
  .m-vertical i:nth-child(1) { left: 19px; top: 3px; width: 16px; height: 16px; }
  .m-vertical i:nth-child(2) { left: 18px; top: 23px; width: 18px; height: 3px; opacity: 0.6; }
  .m-vertical i:nth-child(3) { left: 21px; top: 29px; width: 12px; height: 5px; border-radius: 3px; }
  .pos {
    display: flex;
    gap: 10px;
    align-items: stretch;
  }
  .corners {
    display: grid;
    grid-template-columns: repeat(3, 44px);
    gap: 6px;
  }
  .corners button,
  .chip,
  .free {
    height: 38px;
    border-radius: var(--radius-sm);
    background: var(--panel-2);
    border: 1px solid transparent;
    font-size: 16px;
  }
  .free {
    height: auto;
    padding: 6px 14px;
    font-size: 13px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 2px;
  }
  .free small {
    color: var(--muted);
    font-size: 11px;
  }
  .chip {
    font-size: 13px;
    padding: 0 14px;
  }
  .chips-row {
    display: flex;
    gap: 6px;
  }
  .sel {
    border-color: var(--accent) !important;
    background: var(--accent-soft) !important;
    color: var(--accent);
  }
  .preview-wrap {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .screen {
    position: relative;
    aspect-ratio: 16 / 10;
    border-radius: var(--radius);
    background:
      radial-gradient(80% 80% at 30% 20%, color-mix(in srgb, var(--accent) 35%, transparent), transparent 60%),
      radial-gradient(70% 70% at 80% 80%, color-mix(in srgb, var(--accent2) 25%, transparent), transparent 60%),
      #1a1a28;
    overflow: hidden;
  }
  .preview {
    position: absolute;
    transform: scale(var(--k));
  }
  .tl { left: 10px; top: 10px; transform-origin: top left; }
  .tc { left: 50%; top: 10px; transform: translateX(-50%) scale(var(--k)); transform-origin: top center; }
  .tr { right: 10px; top: 10px; transform-origin: top right; }
  .bl { left: 10px; bottom: 10px; transform-origin: bottom left; }
  .bc { left: 50%; bottom: 10px; transform: translateX(-50%) scale(var(--k)); transform-origin: bottom center; }
  .br { right: 10px; bottom: 10px; transform-origin: bottom right; }
  .fr { left: 50%; top: 50%; transform: translate(-50%, -50%) scale(var(--k)); }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .text small {
    color: var(--muted);
    font-size: 12px;
    max-width: 380px;
  }
  @media (max-width: 1100px) {
    .layout {
      grid-template-columns: 1fr;
    }
  }
</style>
