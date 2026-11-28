<script lang="ts">
  import { layout, setVisible, resetLayout, setEditing, PANEL_TITLES, ZONE_TITLES, type PanelId } from "../lib/layout.svelte";
  import Icon from "./Icon.svelte";

  const ids: PanelId[] = ["nav", "player", "queue", "lyrics", "eq"];
</script>

<div class="bar glass">
  <span class="lbl"><Icon name="layout" size={15} /> Режим редактирования</span>
  <span class="hint muted">Перетаскивай панели за ручку, тяни границы, чтобы изменить размер. Esc — выйти.</span>

  <div class="chips">
    {#each ids as id (id)}
      {@const p = layout.panels.find((x) => x.id === id)}
      {#if p}
        <button
          class="chip"
          class:on={p.visible}
          title={p.visible ? "Скрыть панель" : "Показать панель"}
          onclick={() => setVisible(id, !p.visible)}>
          <Icon name={p.visible ? "eye" : "eye-off"} size={13} />
          {PANEL_TITLES[id]}
          <small>{ZONE_TITLES[p.zone]}</small>
        </button>
      {/if}
    {/each}
  </div>

  <div class="right">
    <button class="btn" onclick={resetLayout}><Icon name="refresh" size={14} /> Сбросить раскладку</button>
    <button class="btn primary" onclick={() => setEditing(false)}><Icon name="check" size={14} /> Готово</button>
  </div>
</div>

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 0 8px 8px;
    padding: 8px 12px;
    border-radius: var(--radius);
    flex-shrink: 0;
    border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
  }
  .lbl {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 13px;
    font-weight: 700;
    color: var(--accent);
    white-space: nowrap;
  }
  .hint {
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .chips {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    flex: 1;
    min-width: 0;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 10px;
    border-radius: 99px;
    background: var(--panel);
    border: 1px solid var(--line-soft);
    font-size: 12px;
    color: var(--muted);
    transition: background 0.15s, color 0.15s, border-color 0.15s;
    white-space: nowrap;
  }
  .chip:hover {
    color: var(--text);
    background: var(--panel-2);
  }
  .chip.on {
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 55%, transparent);
    background: var(--accent-soft);
  }
  .chip small {
    font-size: 10.5px;
    opacity: 0.7;
  }
  .right {
    display: flex;
    gap: 8px;
    flex-shrink: 0;
  }
  .right .btn {
    padding: 7px 12px;
    font-size: 12.5px;
  }
  @media (max-width: 1200px) {
    .hint {
      display: none;
    }
  }
</style>
