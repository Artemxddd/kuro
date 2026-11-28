<script lang="ts">
  import { THEMES, mediaSrc, type Appearance, type ThemeId } from "../lib/theme";

  // mini: маленькое превью темы в настройках (без своего фото/видео)
  let { appearance, themeOverride, mini = false }: { appearance: Appearance; themeOverride?: ThemeId; mini?: boolean } = $props();

  let theme = $derived(THEMES[themeOverride ?? appearance.theme] ?? THEMES.midnight);
  let bg = $derived(mini ? { kind: "theme" as const, color: theme.bg, path: "", dim: 0, blur: 0, fit: "cover" as const } : appearance.background);
  let src = $derived(bg.kind === "image" || bg.kind === "video" ? mediaSrc(bg.path) : "");
  let accents = $derived(themeOverride ? [theme.accent, theme.accent2] : [appearance.accent, appearance.accent2]);
  let colors = $derived(theme.blobs.length ? [...theme.blobs, ...accents] : accents);
</script>

<div class="bg" class:mini style="--base: {bg.kind === 'color' ? bg.color : theme.bg}">
  {#if bg.kind === "theme"}
    {#if theme.anim === "blobs" || theme.anim === "neon"}
      <div class="blobs">
        {#each colors.slice(0, 5) as c, i (i)}
          <i class="blob b{i}" style="background: {c}"></i>
        {/each}
      </div>
    {/if}
    {#if theme.anim === "neon"}
      <div class="grid"></div>
      <div class="sun" style="--a: {accents[0]}; --b: {accents[1]}"></div>
    {/if}
    {#if theme.anim === "holo"}
      <div class="holo-wrap">
        <div class="holo" style="--c1: {colors[0]}; --c2: {colors[1]}; --c3: {colors[2]}; --c4: {colors[3]}"></div>
      </div>
      <div class="sheen"></div>
    {/if}
    {#if theme.anim === "waves"}
      <div class="blobs">
        {#each colors.slice(0, 3) as c, i (i)}
          <i class="blob b{i}" style="background: {c}"></i>
        {/each}
      </div>
      <div class="wave w1" style="--c: {accents[0]}"></div>
      <div class="wave w2" style="--c: {accents[1]}"></div>
    {/if}
    <div class="grain"></div>
  {:else if bg.kind === "image" && src}
    <img class="media" src={src} alt="" style="object-fit: {bg.fit}; filter: blur({bg.blur}px)" />
  {:else if bg.kind === "video" && src}
    <!-- svelte-ignore a11y_media_has_caption -->
    <video class="media" src={src} autoplay muted loop playsinline style="object-fit: {bg.fit}; filter: blur({bg.blur}px)"></video>
  {/if}
  {#if !mini && bg.dim > 0}
    <div class="dim" style="background: {theme.dark ? `rgba(0,0,0,${bg.dim})` : `rgba(255,255,255,${bg.dim})`}"></div>
  {/if}
</div>

<style>
  .bg {
    position: fixed;
    inset: 0;
    z-index: 0;
    overflow: hidden;
    background: var(--base);
    pointer-events: none;
  }
  .bg.mini {
    position: absolute;
    border-radius: inherit;
  }
  .media {
    position: absolute;
    inset: -40px;
    width: calc(100% + 80px);
    height: calc(100% + 80px);
  }
  .dim {
    position: absolute;
    inset: 0;
  }

  /* Пятна: большие размытые круги, медленно плывущие по экрану */
  .blobs {
    position: absolute;
    inset: -20%;
    filter: blur(90px) saturate(1.2);
  }
  .mini .blobs {
    filter: blur(22px) saturate(1.2);
  }
  .blob {
    position: absolute;
    width: 46%;
    aspect-ratio: 1;
    border-radius: 50%;
    opacity: 0.55;
    will-change: transform;
    animation: drift calc(28s * var(--anim, 1)) ease-in-out infinite alternate;
  }
  .b0 { left: 0%; top: 5%; }
  .b1 { right: 0%; top: 20%; animation-duration: calc(34s * var(--anim, 1)); animation-direction: alternate-reverse; }
  .b2 { left: 25%; bottom: 0%; animation-duration: calc(40s * var(--anim, 1)); }
  .b3 { right: 20%; bottom: 10%; width: 32%; animation-duration: calc(24s * var(--anim, 1)); animation-direction: alternate-reverse; opacity: 0.35; }
  .b4 { left: 40%; top: 30%; width: 26%; animation-duration: calc(31s * var(--anim, 1)); opacity: 0.3; }
  @keyframes drift {
    0% { transform: translate(0, 0) scale(1) rotate(0deg); }
    33% { transform: translate(18%, 12%) scale(1.15) rotate(40deg); }
    66% { transform: translate(-12%, 20%) scale(0.9) rotate(-30deg); }
    100% { transform: translate(10%, -14%) scale(1.1) rotate(15deg); }
  }

  /* Голограмма: вращающийся радужный конус и бегущий блик */
  .holo {
    position: absolute;
    inset: -50%;
    background: conic-gradient(from 0deg, var(--c1), var(--c2), var(--c3), var(--c4), var(--c1));
    filter: blur(70px);
    opacity: 0.45;
    animation: spin calc(30s * var(--anim, 1)) linear infinite;
  }
  .holo-wrap {
    position: absolute;
    inset: 0;
    animation: hue calc(14s * var(--anim, 1)) linear infinite;
  }
  .mini .holo {
    filter: blur(14px);
  }
  .sheen {
    position: absolute;
    inset: 0;
    background: linear-gradient(115deg, transparent 30%, rgba(255, 255, 255, 0.08) 45%, transparent 60%);
    background-size: 300% 100%;
    animation: sheen calc(9s * var(--anim, 1)) ease-in-out infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }
  @keyframes hue { to { filter: hue-rotate(360deg); } }
  @keyframes sheen { 0% { background-position: 100% 0; } 100% { background-position: -100% 0; } }

  /* Неон: перспективная сетка и солнце в стиле synthwave */
  .grid {
    position: absolute;
    left: -50%;
    right: -50%;
    bottom: -10%;
    height: 55%;
    background-image:
      linear-gradient(rgba(255, 43, 214, 0.35) 1px, transparent 1px),
      linear-gradient(90deg, rgba(0, 229, 255, 0.3) 1px, transparent 1px);
    background-size: 60px 60px;
    transform: perspective(500px) rotateX(62deg);
    transform-origin: bottom;
    mask-image: linear-gradient(to top, black 10%, transparent 90%);
    animation: grid calc(4s * var(--anim, 1)) linear infinite;
  }
  .mini .grid {
    background-size: 14px 14px;
  }
  .sun {
    position: absolute;
    left: 50%;
    bottom: 34%;
    width: 26%;
    aspect-ratio: 1;
    transform: translateX(-50%);
    border-radius: 50%;
    background: linear-gradient(var(--a), var(--b));
    opacity: 0.35;
    filter: blur(2px);
    mask-image: repeating-linear-gradient(to bottom, black 0 9%, transparent 9% 12%);
    animation: pulse calc(6s * var(--anim, 1)) ease-in-out infinite;
  }
  @keyframes grid { to { background-position: 0 60px, 0 0; } }
  @keyframes pulse { 50% { opacity: 0.55; } }

  /* Волны */
  .wave {
    position: absolute;
    left: -50%;
    width: 200%;
    height: 60%;
    bottom: -30%;
    border-radius: 45%;
    background: radial-gradient(closest-side, var(--c), transparent);
    opacity: 0.22;
    animation: wave calc(18s * var(--anim, 1)) ease-in-out infinite alternate;
  }
  .w2 {
    bottom: -38%;
    opacity: 0.16;
    animation-duration: calc(24s * var(--anim, 1));
    animation-direction: alternate-reverse;
  }
  @keyframes wave {
    0% { transform: translateX(-10%) rotate(0deg); }
    100% { transform: translateX(10%) rotate(8deg); }
  }

  /* Лёгкое зерно, чтобы градиенты не «полосили» */
  .grain {
    position: absolute;
    inset: 0;
    opacity: 0.05;
    background-image: url("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='160' height='160'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='.9' numOctaves='2' stitchTiles='stitch'/></filter><rect width='100%' height='100%' filter='url(%23n)'/></svg>");
  }

  :global(.no-anim) .bg *,
  :global(.paused) .bg * {
    animation-play-state: paused !important;
  }
</style>
