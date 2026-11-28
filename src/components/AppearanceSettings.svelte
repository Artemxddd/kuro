<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { settings } from "../lib/settings.svelte";
  import { THEMES, FONTS, defaultAppearance, type ThemeId, type FontId, type Appearance } from "../lib/theme";
  import Background from "./Background.svelte";
  import Slider from "./Slider.svelte";
  import Toggle from "./Toggle.svelte";
  import Chips from "./Chips.svelte";
  import Icon from "./Icon.svelte";

  const a = settings.appearance;

  const themeIds = Object.keys(THEMES) as ThemeId[];
  const fontIds = Object.keys(FONTS) as FontId[];

  const swatches = ["#7c5cff", "#a78bfa", "#22d3ee", "#38bdf8", "#34d399", "#a3e635", "#fbbf24", "#ff7a45", "#ef4444", "#ff2bd6", "#f472b6", "#f8fafc"];
  const pairs: [string, string][] = [
    ["#7c5cff", "#22d3ee"],
    ["#ff2bd6", "#00e5ff"],
    ["#ff7a45", "#ff3d81"],
    ["#34d399", "#a78bfa"],
    ["#fbbf24", "#f472b6"],
    ["#38bdf8", "#2dd4bf"],
    ["#e4e4e7", "#71717a"],
  ];

  function pickTheme(id: ThemeId) {
    const t = THEMES[id];
    a.theme = id;
    a.accent = t.accent;
    a.accent2 = t.accent2;
    if (a.background.kind === "color") a.background.color = t.bg;
  }

  async function pickMedia(kind: "image" | "video") {
    const file = await open({
      multiple: false,
      title: kind === "image" ? "Картинка для фона" : "Видео для фона",
      filters:
        kind === "image"
          ? [{ name: "Изображения", extensions: ["png", "jpg", "jpeg", "webp", "gif", "bmp", "avif"] }]
          : [{ name: "Видео", extensions: ["mp4", "webm", "mov", "m4v"] }],
    });
    if (typeof file !== "string") return;
    a.background.path = file;
    a.background.kind = kind;
  }

  let fileName = $derived(a.background.path.split(/[\\/]/).pop() ?? "");

  // Экспорт и импорт оформления текстом: можно делиться темами
  let exchange = $state("");
  let exchangeMsg = $state("");

  async function exportTheme() {
    const json = JSON.stringify($state.snapshot(a), null, 2);
    exchange = json;
    try {
      await navigator.clipboard.writeText(json);
      exchangeMsg = "Тема скопирована в буфер обмена";
    } catch {
      exchangeMsg = "Скопируй текст из поля ниже";
    }
  }

  function importTheme() {
    try {
      const data = JSON.parse(exchange) as Partial<Appearance>;
      const def = defaultAppearance(data.theme && data.theme in THEMES ? data.theme : "midnight");
      Object.assign(a, { ...def, ...data, background: { ...def.background, ...(data.background ?? {}) } });
      exchangeMsg = "Тема применена";
    } catch {
      exchangeMsg = "Не получилось разобрать текст темы";
    }
  }

  function reset() {
    Object.assign(a, defaultAppearance(a.theme));
  }
</script>

<section class="block">
  <h3><Icon name="sparkles" size={16} /> Тема</h3>
  <div class="themes">
    {#each themeIds as id (id)}
      <button class="theme" class:sel={a.theme === id} onclick={() => pickTheme(id)}>
        <div class="preview">
          <Background appearance={a} themeOverride={id} mini />
          <div class="fake">
            <i style="background: {THEMES[id].accent}"></i>
            <i style="background: {THEMES[id].accent2}"></i>
          </div>
        </div>
        <span>{THEMES[id].name}</span>
      </button>
    {/each}
  </div>
</section>

<section class="block">
  <h3><Icon name="image" size={16} /> Фон</h3>
  <Chips
    options={[
      { id: "theme", label: "Анимация темы" },
      { id: "color", label: "Цвет" },
      { id: "image", label: "Фото" },
      { id: "video", label: "Видео" },
    ]}
    bind:value={a.background.kind} />

  {#if a.background.kind === "color"}
    <label class="color-row">Цвет фона <input type="color" bind:value={a.background.color} /></label>
  {/if}
  {#if a.background.kind === "image" || a.background.kind === "video"}
    <div class="file-row">
      <button class="btn" onclick={() => pickMedia(a.background.kind as "image" | "video")}>
        <Icon name={a.background.kind === "image" ? "image" : "video"} size={15} />
        {a.background.path ? "Заменить файл" : "Выбрать файл"}
      </button>
      {#if a.background.path}<span class="muted file" title={a.background.path}>{fileName}</span>{/if}
    </div>
    <Chips options={[{ id: "cover", label: "Заполнить окно" }, { id: "contain", label: "Целиком" }]} bind:value={a.background.fit} />
    <Slider label="Размытие фона" bind:value={a.background.blur} min={0} max={40} format={(v) => `${v}px`} />
  {/if}
  <Slider label="Затемнение" bind:value={a.background.dim} min={0} max={0.9} step={0.05} format={(v) => `${Math.round(v * 100)}%`} />
</section>

<section class="block">
  <h3><Icon name="palette" size={16} /> Цвета</h3>
  <div class="colors">
    <div>
      <span class="label">Основной акцент</span>
      <div class="swatches">
        {#each swatches as c (c)}
          <button class="sw" class:sel={a.accent === c} style="background: {c}" aria-label={c} onclick={() => (a.accent = c)}></button>
        {/each}
        <label class="sw custom" title="Свой цвет"><input type="color" bind:value={a.accent} /></label>
      </div>
    </div>
    <div>
      <span class="label">Второй цвет (для переливов)</span>
      <div class="swatches">
        {#each swatches as c (c)}
          <button class="sw" class:sel={a.accent2 === c} style="background: {c}" aria-label={c} onclick={() => (a.accent2 = c)}></button>
        {/each}
        <label class="sw custom" title="Свой цвет"><input type="color" bind:value={a.accent2} /></label>
      </div>
    </div>
  </div>
  <span class="label">Готовые пары</span>
  <div class="pairs">
    {#each pairs as [c1, c2] (c1 + c2)}
      <button
        class="pair"
        class:sel={a.accent === c1 && a.accent2 === c2}
        style="background: linear-gradient(120deg, {c1}, {c2})"
        aria-label="{c1} {c2}"
        onclick={() => { a.accent = c1; a.accent2 = c2; }}></button>
    {/each}
  </div>
</section>

<section class="block">
  <h3>Аа Шрифты</h3>
  <span class="label">Основной текст</span>
  <div class="fonts">
    {#each fontIds as id (id)}
      <button class="font" class:sel={a.font === id} style="font-family: {FONTS[id].css}" onclick={() => (a.font = id)}>
        <b>Аа Музыка</b>
        <small>{FONTS[id].name}</small>
      </button>
    {/each}
  </div>
  <span class="label">Заголовки</span>
  <div class="fonts">
    {#each fontIds as id (id)}
      <button class="font small" class:sel={a.headingFont === id} style="font-family: {FONTS[id].css}" onclick={() => (a.headingFont = id)}>
        <b>Плейлист</b>
      </button>
    {/each}
  </div>
  <Slider label="Размер текста" bind:value={a.fontScale} min={0.85} max={1.3} step={0.05} format={(v) => `${Math.round(v * 100)}%`} />
</section>

<section class="block">
  <h3>Форма и стекло</h3>
  <Slider label="Скругление" bind:value={a.radius} min={0} max={28} format={(v) => `${v}px`} />
  <Slider label="Плотность панелей" bind:value={a.panelOpacity} min={0} max={1} step={0.05} format={(v) => `${Math.round(v * 100)}%`} />
  <Slider label="Размытие стекла" bind:value={a.glassBlur} min={0} max={48} format={(v) => `${v}px`} />
  <div class="row">
    <span class="muted">Плотность списка</span>
    <Chips options={[{ id: "compact", label: "Плотно" }, { id: "normal", label: "Обычно" }, { id: "comfy", label: "Просторно" }]} bind:value={a.density} />
  </div>
  <Toggle label="Рамки" hint="Тонкая обводка у панелей и кнопок" bind:checked={a.borders} />
  <div class="row">
    <span class="muted">Рамка окна</span>
    <Chips
      options={[
        { id: "none", label: "Без рамки" },
        { id: "thin", label: "Тонкая" },
        { id: "accent", label: "Цветная" },
      ]}
      bind:value={a.windowFrame} />
  </div>
  <Toggle label="Свечение" hint="Мягкий цветной ореол у обложки, кнопок и заголовков" bind:checked={a.glow} />
</section>

<section class="block">
  <h3>Анимации</h3>
  <Toggle label="Анимации и переливы" hint="Движущийся фон, переливающиеся кнопки, плавные переходы" bind:checked={a.animations} />
  {#if a.animations}
    <Slider label="Скорость" bind:value={a.animSpeed} min={0.25} max={3} step={0.25} format={(v) => `×${v}`} />
  {/if}
</section>

<section class="block">
  <h3>Поделиться темой</h3>
  <p class="muted">Скопируй оформление текстом, чтобы сохранить его или отправить другу, или вставь чужую тему.</p>
  <div class="row-btns">
    <button class="btn" onclick={exportTheme}><Icon name="copy" size={14} /> Скопировать тему</button>
    <button class="btn" disabled={!exchange.trim()} onclick={importTheme}>Применить из текста</button>
    <button class="btn" onclick={reset}>Сбросить оформление</button>
  </div>
  <textarea class="field" rows="4" placeholder="Сюда можно вставить текст темы" bind:value={exchange}></textarea>
  {#if exchangeMsg}<small class="muted">{exchangeMsg}</small>{/if}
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
  .label {
    font-size: 11.5px;
    text-transform: uppercase;
    letter-spacing: 0.6px;
    color: var(--muted);
  }
  p {
    margin: 0;
  }
  .themes {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 12px;
  }
  .theme {
    display: flex;
    flex-direction: column;
    gap: 8px;
    text-align: left;
    padding: 6px;
    border-radius: calc(var(--radius) + 2px);
    border: 2px solid transparent;
    transition: border-color 0.2s, transform 0.2s;
  }
  .theme:hover {
    transform: translateY(-2px);
  }
  .theme.sel {
    border-color: var(--accent);
  }
  .theme span {
    padding: 0 4px 2px;
    font-size: 13px;
    font-weight: 600;
  }
  .preview {
    position: relative;
    height: 86px;
    border-radius: var(--radius);
    overflow: hidden;
    isolation: isolate;
  }
  .fake {
    position: absolute;
    left: 10px;
    bottom: 10px;
    display: flex;
    gap: 4px;
    z-index: 1;
  }
  .fake i {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    box-shadow: 0 0 0 2px rgba(0, 0, 0, 0.25);
  }
  .color-row {
    display: flex;
    align-items: center;
    gap: 12px;
    color: var(--muted);
  }
  .color-row input {
    width: 44px;
    height: 32px;
    border: none;
    background: none;
    cursor: pointer;
  }
  .file-row {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .file {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .colors {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 18px;
  }
  .colors > div {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .swatches,
  .pairs {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .sw {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    outline: 2px solid transparent;
    outline-offset: 2px;
    transition: transform 0.15s;
  }
  .sw:hover {
    transform: scale(1.12);
  }
  .sw.sel {
    outline-color: var(--text);
  }
  .sw.custom {
    background: conic-gradient(red, yellow, lime, cyan, blue, magenta, red);
    position: relative;
    cursor: pointer;
  }
  .sw.custom input {
    position: absolute;
    inset: 0;
    opacity: 0;
    cursor: pointer;
  }
  .pair {
    width: 64px;
    height: 28px;
    border-radius: 14px;
    outline: 2px solid transparent;
    outline-offset: 2px;
  }
  .pair.sel {
    outline-color: var(--text);
  }
  .fonts {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
    gap: 8px;
  }
  .font {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px;
    border-radius: var(--radius-sm);
    background: var(--panel);
    border: 2px solid transparent;
    text-align: left;
  }
  .font.small {
    padding: 10px 12px;
  }
  .font b {
    font-size: 17px;
    font-weight: 600;
  }
  .font small {
    color: var(--muted);
    font-size: 11.5px;
  }
  .font.sel {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }
  .row-btns {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  textarea {
    resize: vertical;
    font-family: "JetBrains Mono Variable", Consolas, monospace;
    font-size: 12px;
  }
  @media (max-width: 1000px) {
    .colors {
      grid-template-columns: 1fr;
    }
  }
</style>
