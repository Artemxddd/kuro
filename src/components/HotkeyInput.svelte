<script lang="ts">
  import { prettyHotkey } from "../lib/format";
  import Icon from "./Icon.svelte";

  let { value, onchange }: { value: string; onchange: (v: string) => void } = $props();
  let recording = $state(false);

  const MODIFIER_CODES = ["ControlLeft", "ControlRight", "AltLeft", "AltRight", "ShiftLeft", "ShiftRight", "MetaLeft", "MetaRight"];

  // Записывает сочетание в формате, который понимает Rust-ядро: "ctrl+alt+KeyM"
  function onKey(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    if (e.code === "Escape") {
      recording = false;
      return;
    }
    if (MODIFIER_CODES.includes(e.code)) return;
    const mods: string[] = [];
    if (e.ctrlKey) mods.push("ctrl");
    if (e.altKey) mods.push("alt");
    if (e.shiftKey) mods.push("shift");
    if (e.metaKey) mods.push("super");
    if (!mods.length && !/^F\d+$/.test(e.code)) return; // без модификаторов разрешаем только F1–F24
    onchange([...mods, e.code].join("+"));
    recording = false;
  }
</script>

<div class="hk">
  <button
    class="field key"
    class:rec={recording}
    onclick={() => (recording = true)}
    onkeydown={onKey}
    onblur={() => (recording = false)}>
    {recording ? "Нажми сочетание… (Esc — отмена)" : prettyHotkey(value) || "Не задано"}
  </button>
  {#if value}
    <button class="icon-btn" title="Очистить" onclick={() => onchange("")}><Icon name="x" size={15} /></button>
  {/if}
</div>

<style>
  .hk {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .key {
    min-width: 220px;
    text-align: left;
    font-variant-numeric: tabular-nums;
  }
  .key.rec {
    border-color: var(--accent);
    color: var(--accent);
  }
</style>
