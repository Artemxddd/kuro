<script lang="ts">
  import { onMount } from "svelte";
  import { settings, saveSettings } from "../lib/settings.svelte";
  import { engine, EQ_FREQS, EQ_LABELS, EQ_PRESETS } from "../lib/audio";
  import Spectrum from "./Spectrum.svelte";
  import Toggle from "./Toggle.svelte";
  import Icon from "./Icon.svelte";
  import { panelIn, panelOut } from "../lib/anim";

  let { onclose }: { onclose: () => void } = $props();
  const eq = settings.eq;

  // Любое изменение сразу слышно и сохраняется
  $effect(() => {
    JSON.stringify(eq);
    engine.apply(eq);
    saveSettings();
  });

  function preset(id: string) {
    const p = EQ_PRESETS[id];
    eq.preset = id;
    eq.bands = [...p.bands];
    eq.preamp = p.preamp ?? 0;
    eq.enabled = true;
  }

  function setBand(i: number, v: number) {
    eq.bands[i] = v;
    eq.preset = "custom";
  }

  // Кривая частотной характеристики
  let curve: SVGPathElement;
  const W = 280;
  const H = 90;
  onMount(() => {
    const n = 120;
    const freqs = new Float32Array(new ArrayBuffer(n * 4)).map((_, i) => 20 * Math.pow(20000 / 20, i / (n - 1)));
    let raf = 0;
    const draw = () => {
      raf = requestAnimationFrame(draw);
      const r = engine.response(freqs);
      const pts = Array.from(r, (db, i) => `${((i / (n - 1)) * W).toFixed(1)},${(H / 2 - (eq.enabled ? db : 0) * (H / 2 / 15)).toFixed(1)}`);
      curve?.setAttribute("d", "M" + pts.join(" L"));
    };
    draw();
    return () => cancelAnimationFrame(raf);
  });
</script>

<aside class="panel glass" in:panelIn out:panelOut>
  <header>
    <h2>Эквалайзер</h2>
    <button class="icon-btn" title="Закрыть (E)" onclick={onclose}><Icon name="x" size={16} /></button>
  </header>

  <Toggle label="Включён" bind:checked={eq.enabled} />

  <div class="viz">
    <Spectrum bars={40} height={70} />
    <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none">
      <line x1="0" x2={W} y1={H / 2} y2={H / 2} />
      <path bind:this={curve} />
    </svg>
  </div>

  <div class="presets">
    {#each Object.entries(EQ_PRESETS) as [id, p] (id)}
      <button class:sel={eq.preset === id} onclick={() => preset(id)}>{p.name}</button>
    {/each}
    {#if eq.preset === "custom"}<button class="sel">Свой</button>{/if}
  </div>

  <div class="bands" class:off={!eq.enabled}>
    <div class="band pre">
      <span class="val">{eq.preamp > 0 ? "+" : ""}{eq.preamp}</span>
      <input type="range" min="-12" max="12" step="0.5" bind:value={eq.preamp} oninput={() => (eq.preset = "custom")} aria-label="Предусиление" />
      <span class="f">Пред</span>
    </div>
    {#each EQ_FREQS as _f, i (i)}
      <div class="band">
        <span class="val">{eq.bands[i] > 0 ? "+" : ""}{eq.bands[i]}</span>
        <input
          type="range"
          min="-12"
          max="12"
          step="0.5"
          value={eq.bands[i]}
          oninput={(e) => setBand(i, +e.currentTarget.value)}
          ondblclick={() => setBand(i, 0)}
          aria-label="{EQ_LABELS[i]} Гц" />
        <span class="f">{EQ_LABELS[i]}</span>
      </div>
    {/each}
  </div>
  <p class="hint muted">Двойной клик по ползунку сбрасывает полосу в 0. Если звук хрипит, убавь «Пред».</p>
</aside>

<style>
  .panel {
    width: 100%;
    height: 100%;
    border-radius: calc(var(--radius) + 4px);
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px 16px;
    min-height: 0;
    overflow-y: auto;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  h2 {
    margin: 0;
    font-size: 17px;
  }
  .viz {
    position: relative;
    border-radius: var(--radius-sm);
    background: var(--panel);
    padding: 8px;
    overflow: hidden;
  }
  .viz svg {
    position: absolute;
    inset: 8px;
    width: calc(100% - 16px);
    height: calc(100% - 16px);
    pointer-events: none;
  }
  .viz line {
    stroke: var(--line-soft);
    stroke-dasharray: 3 4;
  }
  .viz path {
    fill: none;
    stroke: #fff;
    stroke-width: 2;
    opacity: 0.85;
    vector-effect: non-scaling-stroke;
    filter: drop-shadow(0 0 4px var(--accent));
  }
  .presets {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .presets button {
    padding: 6px 11px;
    border-radius: 20px;
    background: var(--panel);
    font-size: 12.5px;
    color: var(--muted);
    border: 1px solid transparent;
    transition: background 0.15s, color 0.15s;
  }
  .presets button:hover {
    color: var(--text);
  }
  .presets button.sel {
    background: var(--accent-soft);
    color: var(--accent);
    border-color: var(--accent);
  }
  .bands {
    display: flex;
    justify-content: space-between;
    gap: 2px;
    padding: 6px 0;
    transition: opacity 0.2s;
  }
  .bands.off {
    opacity: 0.4;
  }
  .band {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    width: 24px;
  }
  .band.pre {
    margin-right: 6px;
  }
  .band input {
    writing-mode: vertical-lr;
    direction: rtl;
    width: 4px;
    height: 150px;
    background: linear-gradient(to top, var(--accent), var(--accent2));
    opacity: 0.85;
  }
  .band input::-webkit-slider-thumb {
    opacity: 1;
    width: 14px;
    height: 14px;
  }
  .val {
    font-size: 10px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    height: 12px;
  }
  .f {
    font-size: 10.5px;
    color: var(--muted);
  }
  .pre .f {
    color: var(--accent);
  }
  .hint {
    font-size: 12px;
    margin: 0;
    line-height: 1.4;
  }
</style>
