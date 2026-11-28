<script lang="ts">
  import { layout, isEditing, drag, panelsIn, movePanel, setVisible, togglePanel, PANEL_TITLES, ZONE_TITLES, type PanelId, type ZoneId } from "../lib/layout.svelte";
  import { nav } from "../lib/nav.svelte";
  import Sidebar from "./Sidebar.svelte";
  import PlayerBar from "./PlayerBar.svelte";
  import QueuePanel from "./QueuePanel.svelte";
  import LyricsPanel from "./LyricsPanel.svelte";
  import EqualizerPanel from "./EqualizerPanel.svelte";
  import Splitter from "./Splitter.svelte";
  import Icon from "./Icon.svelte";

  let { zone }: { zone: ZoneId } = $props();

  let panels = $derived(panelsIn(zone));
  /** Нижняя зона растянута по горизонтали, боковые — по вертикали */
  let horizontal = $derived(zone === "bottom");
  /** Пустая зона в обычном режиме не занимает место */
  let empty = $derived(panels.length === 0);
  let size = $derived(
    zone === "left"
      ? `width:${layout.leftWidth}px`
      : zone === "right"
        ? `width:${layout.rightWidth}px`
        : `height:${layout.bottomHeight}px`,
  );

  function startDrag(e: PointerEvent, id: PanelId) {
    if (!isEditing()) return;
    e.preventDefault();
    e.stopPropagation();
    drag.id = id;
    drag.x = e.clientX;
    drag.y = e.clientY;
    drag.zone = zone;
    drag.index = panels.findIndex((p) => p.id === id);
    const el = e.currentTarget as HTMLElement;
    try {
      el.setPointerCapture(e.pointerId);
    } catch {
      /* захват не нужен, если окно потеряло фокус */
    }
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
  }

  /** Какая зона под курсором */
  function zoneAt(x: number, y: number): ZoneId | null {
    const zones = document.querySelectorAll<HTMLElement>("[data-zone]");
    for (const z of zones) {
      const r = z.getBoundingClientRect();
      if (r.width < 4 || r.height < 4) continue;
      if (x >= r.left && x <= r.right && y >= r.top && y <= r.bottom) return z.dataset.zone as ZoneId;
    }
    return null;
  }

  /** На какое место в зоне встанет панель */
  function indexAt(target: ZoneId, x: number, y: number): number {
    const list = panelsIn(target).filter((p) => p.id !== drag.id);
    for (let i = 0; i < list.length; i++) {
      const el = document.querySelector<HTMLElement>(`[data-panel="${list[i].id}"]`);
      if (!el) continue;
      const r = el.getBoundingClientRect();
      if (x < r.left || x > r.right || y < r.top || y > r.bottom) continue;
      const before = target === "bottom" ? x < r.left + r.width / 2 : y < r.top + r.height / 2;
      return before ? i : i + 1;
    }
    return list.length;
  }

  function onMove(e: PointerEvent) {
    drag.x = e.clientX;
    drag.y = e.clientY;
    const z = zoneAt(e.clientX, e.clientY);
    if (!z) return;
    drag.zone = z;
    drag.index = indexAt(z, e.clientX, e.clientY);
  }

  function onUp() {
    if (drag.id && drag.zone) movePanel(drag.id, drag.zone, drag.index);
    drag.id = null;
    drag.zone = null;
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onUp);
    window.removeEventListener("pointercancel", onUp);
  }
</script>

<div
  class="zone"
  class:horz={horizontal}
  class:over={drag.zone === zone}
  class:empty={empty}
  class:editing={isEditing()}
  style={size}
  data-zone={zone}>
  {#if isEditing()}
    <span class="zname">{ZONE_TITLES[zone]}</span>
    <Splitter side={zone} edge={zone === "bottom" ? "top" : zone === "left" ? "right" : "left"} />
  {/if}

  {#each panels as p (p.id)}
    <div class="frame" data-panel={p.id}>
      {#if isEditing()}
        <div class="phead">
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <span class="grip" title="Перетащи панель" onpointerdown={(e) => startDrag(e, p.id)}>
            <Icon name="grip" size={14} />
          </span>
          <span class="ptitle">{PANEL_TITLES[p.id]}</span>
          <button class="icon-btn" title="Скрыть панель" onclick={() => setVisible(p.id, false)}>
            <Icon name="eye-off" size={14} />
          </button>
        </div>
      {/if}
      <div class="body">
        {#if p.id === "nav"}
          <Sidebar view={nav.view} onnavigate={(v) => nav.go(v)} horizontal={horizontal} />
        {:else if p.id === "player"}
          <PlayerBar ontoggle={togglePanel} vertical={!horizontal} />
        {:else if p.id === "queue"}
          <QueuePanel onclose={() => setVisible("queue", false)} />
        {:else if p.id === "lyrics"}
          <LyricsPanel onclose={() => setVisible("lyrics", false)} />
        {:else if p.id === "eq"}
          <EqualizerPanel onclose={() => setVisible("eq", false)} />
        {/if}
      </div>
    </div>
  {/each}
</div>

<style>
  .zone {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
    min-width: 0;
  }
  .zone.horz {
    flex-direction: row;
  }
  /* Нижняя зона: отступы от краёв окна, как у панели плеера */
  .zone[data-zone="bottom"] {
    padding: 8px;
  }
  /* Пустая зона в обычном режиме ничего не занимает */
  .zone.empty {
    display: none;
  }
  /* В режиме редактирования зоны нарисованы пунктиром */
  .zone.editing {
    outline: 1px dashed color-mix(in srgb, var(--accent) 45%, transparent);
    outline-offset: 3px;
    border-radius: var(--radius-sm);
  }
  .zone.editing.empty {
    display: flex;
    min-width: 90px;
    min-height: 70px;
    align-items: center;
    justify-content: center;
  }
  .zone.editing.empty.horz {
    min-height: 0;
  }
  .zone.over {
    outline: 2px solid var(--accent);
    outline-offset: 3px;
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }
  .zname {
    position: absolute;
    top: -6px;
    left: 8px;
    z-index: 5;
    font-size: 10.5px;
    letter-spacing: 0.6px;
    text-transform: uppercase;
    color: var(--accent);
    background: var(--bg);
    padding: 0 6px;
    border-radius: 6px;
    pointer-events: none;
  }
  .frame {
    display: flex;
    flex-direction: column;
    flex: 1 1 0;
    min-width: 0;
    min-height: 0;
  }
  .phead {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    flex-shrink: 0;
    padding: 0 4px 0 2px;
    border-radius: var(--radius-sm) var(--radius-sm) 0 0;
    background: color-mix(in srgb, var(--accent) 16%, var(--panel-2));
    border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
    border-bottom: none;
  }
  .grip {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    color: var(--text);
    cursor: grab;
    touch-action: none;
  }
  .grip:active {
    cursor: grabbing;
  }
  .ptitle {
    flex: 1;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .phead .icon-btn {
    width: 24px;
    height: 24px;
  }
  .body {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
  }
  .body > :global(*) {
    min-width: 0;
    min-height: 0;
  }
</style>
