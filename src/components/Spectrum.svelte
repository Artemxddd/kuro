<script lang="ts">
  import { onMount } from "svelte";
  import { engine } from "../lib/audio";

  // Живой спектр: столбики, окрашенные градиентом из акцентных цветов темы
  let { bars = 48, height = 90, mirror = false }: { bars?: number; height?: number; mirror?: boolean } = $props();
  let canvas: HTMLCanvasElement;

  onMount(() => {
    let raf = 0;
    const peaks = new Array(bars).fill(0);
    const draw = () => {
      raf = requestAnimationFrame(draw);
      if (document.hidden) return;
      try {
        const c = canvas;
        const dpr = devicePixelRatio || 1;
        const w = c.clientWidth;
        const h = c.clientHeight;
        // Блок может быть скрыт (например, окно входа) — тогда рисовать нечего.
        // Без этой проверки размер столбиков становится отрицательным,
        // и браузер бросает ошибку, которая обрывает запуск интерфейса.
        if (w <= 0 || h <= 0) return;
        if (c.width !== w * dpr || c.height !== h * dpr) {
          c.width = w * dpr;
          c.height = h * dpr;
        }
        const g = c.getContext("2d")!;
        g.setTransform(dpr, 0, 0, dpr, 0, 0);
        g.clearRect(0, 0, w, h);
        const css = getComputedStyle(document.documentElement);
        const grad = g.createLinearGradient(0, h, w, 0);
        grad.addColorStop(0, css.getPropertyValue("--accent").trim() || "#7c5cff");
        grad.addColorStop(1, css.getPropertyValue("--accent2").trim() || "#22d3ee");
        g.fillStyle = grad;
        const data = engine.spectrum(bars);
        const gap = 3;
        const bw = Math.max(1, (w - gap * (bars - 1)) / bars);
        data.forEach((v, i) => {
          const val = (v / 255) ** 1.4;
          peaks[i] = Math.max(val, peaks[i] - 0.015);
          const bh = Math.max(2, val * (mirror ? h / 2 : h));
          const x = i * (bw + gap);
          // Радиус скругления не может быть отрицательным
          const r = Math.max(0, Math.min(bw / 2, 3));
          g.beginPath();
          if (mirror) g.roundRect(x, h / 2 - bh, bw, bh * 2, r);
          else g.roundRect(x, h - bh, bw, bh, r);
          g.fill();
          if (!mirror) {
            g.globalAlpha = 0.5;
            g.fillRect(x, h - peaks[i] * h - 3, bw, 2);
            g.globalAlpha = 1;
          }
        });
      } catch {
        // Ошибка рисования не должна ронять интерфейс
      }
    };
    draw();
    return () => cancelAnimationFrame(raf);
  });
</script>

<canvas bind:this={canvas} style="height: {height}px"></canvas>

<style>
  canvas {
    width: 100%;
    display: block;
  }
</style>
