<script lang="ts">
  import { layout, setZoneSize, type ZoneId } from "../lib/layout.svelte";

  /** Зона, размер которой тянем, и сторона, за которую цепляем */
  let { side, edge }: { side: ZoneId; edge: "left" | "right" | "top" } = $props();

  let startPos = 0;
  let startSize = 0;

  function onDown(e: PointerEvent) {
    e.preventDefault();
    e.stopPropagation();
    startPos = side === "bottom" ? e.clientY : e.clientX;
    startSize = side === "left" ? layout.leftWidth : side === "right" ? layout.rightWidth : layout.bottomHeight;
    const el = e.currentTarget as HTMLElement;
    try {
      el.setPointerCapture(e.pointerId);
    } catch {
      /* окно могло потерять фокус */
    }
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
  }

  function onMove(e: PointerEvent) {
    const pos = side === "bottom" ? e.clientY : e.clientX;
    const delta = pos - startPos;
    // У правой зоны и у нижней граница находится слева/сверху, поэтому знак обратный
    if (side === "left") setZoneSize("left", startSize + delta);
    else if (side === "right") setZoneSize("right", startSize - delta);
    else setZoneSize("bottom", startSize - delta);
  }

  function onUp() {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onUp);
    window.removeEventListener("pointercancel", onUp);
  }
</script>

<div
  class="split"
  class:vert={edge !== "top"}
  class:edge-left={edge === "left"}
  class:edge-right={edge === "right"}
  class:edge-top={edge === "top"}
  role="separator"
  aria-orientation={edge === "top" ? "horizontal" : "vertical"}
  aria-label="Размер зоны"
  onpointerdown={onDown}
  title="Потяни, чтобы изменить размер"></div>

<style>
  .split {
    position: absolute;
    z-index: 6;
  }
  .split.vert {
    top: 0;
    bottom: 0;
    width: 12px;
    cursor: col-resize;
  }
  .split.edge-left {
    left: -6px;
  }
  .split.edge-right {
    right: -6px;
  }
  .split.edge-top {
    left: 0;
    right: 0;
    top: -6px;
    height: 12px;
    cursor: row-resize;
  }
  .split::after {
    content: "";
    position: absolute;
    inset: 0;
    margin: auto;
    border-radius: 99px;
    background: transparent;
    transition: background 0.15s;
  }
  .split.vert::after {
    width: 3px;
    height: 46px;
  }
  .split.edge-top::after {
    height: 3px;
    width: 46px;
  }
  .split:hover::after {
    background: var(--accent);
  }
</style>
