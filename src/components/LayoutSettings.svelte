<script lang="ts">
  import { layout, isEditing, setEditing, setVisible, resetLayout, saveLayout, PANEL_TITLES, ZONE_TITLES, LIMITS, type PanelId } from "../lib/layout.svelte";
  import Slider from "./Slider.svelte";
  import Icon from "./Icon.svelte";

  const ids: PanelId[] = ["nav", "player", "queue", "lyrics", "eq"];

  // Размеры зон меняем ползунками — сразу сохраняем
  let ready = false;
  $effect(() => {
    JSON.stringify([layout.leftWidth, layout.rightWidth, layout.bottomHeight]);
    if (!ready) {
      ready = true;
      return;
    }
    saveLayout();
  });
</script>

<section class="block">
  <h3><Icon name="layout" size={16} /> Режим редактирования</h3>
  <p class="muted">
    В этом режиме панели можно таскать мышью между зонами, менять их порядок и размер, а также прятать. Тот же режим включается сочетанием
    Ctrl&nbsp;+&nbsp;E.
  </p>
  <div class="row-btns">
    <button class="btn" class:primary={isEditing()} onclick={() => setEditing(!isEditing())}>
      <Icon name="layout" size={15} />
      {isEditing() ? "Выйти из режима редактирования" : "Включить режим редактирования"}
    </button>
    <button class="btn" onclick={resetLayout}><Icon name="refresh" size={14} /> Сбросить раскладку</button>
  </div>
</section>

<section class="block">
  <h3><Icon name="eye" size={16} /> Панели</h3>
  <div class="panels">
    {#each ids as id (id)}
      {@const p = layout.panels.find((x) => x.id === id)}
      {#if p}
        <button class="ptog" class:on={p.visible} onclick={() => setVisible(id, !p.visible)}>
          <Icon name={p.visible ? "eye" : "eye-off"} size={14} />
          <span class="pname">{PANEL_TITLES[id]}</span>
          <small>{ZONE_TITLES[p.zone]}</small>
        </button>
      {/if}
    {/each}
  </div>
</section>

<section class="block">
  <h3><Icon name="square" size={16} /> Размеры зон</h3>
  <Slider label="Левая зона" bind:value={layout.leftWidth} min={LIMITS.leftWidth.min} max={LIMITS.leftWidth.max} step={5} format={(v) => `${v}px`} />
  <Slider label="Правая зона" bind:value={layout.rightWidth} min={LIMITS.rightWidth.min} max={LIMITS.rightWidth.max} step={5} format={(v) => `${v}px`} />
  <Slider label="Нижняя зона" bind:value={layout.bottomHeight} min={LIMITS.bottomHeight.min} max={LIMITS.bottomHeight.max} step={5} format={(v) => `${v}px`} />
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
  h3 {
    margin: 0;
    font-family: var(--font-head);
    font-size: 15px;
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  p {
    margin: 0;
    line-height: 1.5;
  }
  .row-btns {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .panels {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .ptog {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 8px 14px;
    border-radius: var(--radius-sm);
    background: var(--panel-2);
    border: 1px solid transparent;
    font-size: 13px;
    color: var(--muted);
    transition: background 0.15s, color 0.15s, border-color 0.15s;
  }
  .ptog:hover {
    color: var(--text);
  }
  .ptog.on {
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 55%, transparent);
    background: var(--accent-soft);
  }
  .ptog small {
    font-size: 11px;
    opacity: 0.75;
  }
</style>
