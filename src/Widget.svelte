<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { emit, listen } from "@tauri-apps/api/event";
  import type { PlayerCommand, PlayerState, WidgetAppearance } from "./lib/types";
  import { defaultSettings } from "./lib/settings.svelte";
  import WidgetCard from "./components/WidgetCard.svelte";

  let ps = $state<PlayerState | null>(null);
  let look = $state<WidgetAppearance>({
    widget: defaultSettings().widget,
    accent: "#7c5cff",
    accent2: "#22d3ee",
    font: "'Manrope Variable', 'Segoe UI', sans-serif",
    animations: true,
  });
  // Анимация появления: откуда выезжает виджет, зависит от угла экрана
  let phase = $state<"in" | "out" | "">("");
  let from = $derived.by(() => {
    const c = look.widget.corner;
    if (c.endsWith("right")) return "right";
    if (c.endsWith("left")) return "left";
    if (c.startsWith("top")) return "top";
    if (c.startsWith("bottom")) return "bottom";
    return "fade";
  });

  let hovering = false;
  let shownBy = "manual";
  let timer: ReturnType<typeof setTimeout> | undefined;

  // Автоскрытие: таймер сбрасывается при любом действии и не идёт, пока курсор над виджетом.
  // Если виджет вызван наведением, его прячет само ядро, когда курсор уходит.
  function restartTimer() {
    clearTimeout(timer);
    const sec = look.widget.autoHide;
    if (sec > 0 && !hovering && !look.widget.pinned && shownBy !== "hover") {
      timer = setTimeout(hide, sec * 1000);
    }
  }

  async function hide() {
    phase = "out";
    await new Promise((r) => setTimeout(r, look.animations ? 160 : 0));
    invoke("hide_widget");
  }

  function command(c: PlayerCommand) {
    emit("player-command", c);
    restartTimer();
  }

  function togglePin() {
    emit("widget-pin", !look.widget.pinned);
  }

  onMount(() => {
    const unlisten = [
      listen<PlayerState>("player-state", (e) => (ps = e.payload)),
      listen<WidgetAppearance>("widget-settings", (e) => {
        look = e.payload;
        restartTimer();
      }),
      listen<{ reason: string }>("widget-shown", (e) => {
        shownBy = e.payload?.reason ?? "manual";
        phase = "";
        requestAnimationFrame(() => (phase = "in"));
        restartTimer();
      }),
      listen("widget-hiding", () => (phase = "out")),
    ];
    emit("widget-ready");
    return () => unlisten.forEach((p) => p.then((f) => f()));
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="root from-{from} {phase}"
  class:anim={look.animations}
  onmouseenter={() => { hovering = true; clearTimeout(timer); }}
  onmouseleave={() => { hovering = false; restartTimer(); }}>
  <WidgetCard
    state={ps}
    ws={look.widget}
    accent={look.accent}
    accent2={look.accent2}
    font={look.font}
    oncommand={command}
    onopen={() => invoke("show_main")}
    onclose={hide}
    onpin={togglePin}
    ondisable={async () => {
      phase = "out";
      await new Promise((r) => setTimeout(r, look.animations ? 160 : 0));
      invoke("disable_widget");
    }}
    draggable />
</div>

<style>
  :global(html),
  :global(body.widget-body) {
    margin: 0;
    height: 100%;
    overflow: hidden;
    background: transparent;
  }
  :global(#widget) {
    height: 100%;
  }
  :global(*) {
    box-sizing: border-box;
  }
  .root {
    height: 100%;
  }
  .anim.in {
    animation: enter 0.32s cubic-bezier(0.2, 0.9, 0.25, 1.15) both;
  }
  .anim.out {
    animation: leave 0.16s ease-in both;
  }
  .from-right { --dx: 40px; --dy: 0; }
  .from-left { --dx: -40px; --dy: 0; }
  .from-top { --dx: 0; --dy: -30px; }
  .from-bottom { --dx: 0; --dy: 30px; }
  .from-fade { --dx: 0; --dy: 0; }
  @keyframes enter {
    from {
      opacity: 0;
      transform: translate(var(--dx), var(--dy)) scale(0.96);
    }
  }
  @keyframes leave {
    to {
      opacity: 0;
      transform: translate(var(--dx), var(--dy)) scale(0.97);
    }
  }
</style>
