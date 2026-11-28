<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { Track } from "../lib/types";
  import { parseTrackList, similarity, statusOf, type MatchStatus, type ParsedTrack } from "../lib/importer";
  import { yandex } from "../lib/providers/registry";
  import { library } from "../lib/library.svelte";
  import Chips from "./Chips.svelte";
  import Icon from "./Icon.svelte";

  interface YTrack { id: string; title: string; artist: string; album: string; duration: number; cover: string | null }
  interface Row {
    src: ParsedTrack;
    options: Track[];
    pick: number;
    score: number;
    status: MatchStatus;
    use: boolean;
  }

  let text = $state("");
  let parsed = $derived(parseTrackList(text));

  let phase = $state<"paste" | "search" | "review" | "transfer" | "done">("paste");
  let rows = $state<Row[]>([]);
  let progress = $state(0);
  let cancel = false;
  let error = $state("");

  let filter = $state<"all" | MatchStatus>("all");
  let target = $state<"likes" | "playlist">("likes");
  let playlistName = $state("Из ВКонтакте");
  let result = $state({ added: 0, missing: [] as string[] });

  let counts = $derived({
    found: rows.filter((r) => r.status === "found").length,
    maybe: rows.filter((r) => r.status === "maybe").length,
    missing: rows.filter((r) => r.status === "missing").length,
  });
  let chosen = $derived(rows.filter((r) => r.use && r.options[r.pick]));
  let visible = $derived(filter === "all" ? rows : rows.filter((r) => r.status === filter));

  const toTrack = (t: YTrack): Track => ({ id: t.id, providerId: "yandex", title: t.title, artist: t.artist, album: t.album, duration: t.duration, cover: t.cover ?? undefined });

  async function search() {
    error = "";
    cancel = false;
    phase = "search";
    progress = 0;
    rows = [];
    const list = parsed;
    try {
      for (let i = 0; i < list.length && !cancel; i += 15) {
        const chunk = list.slice(i, i + 15);
        const hits = await invoke<{ query: string; tracks: YTrack[] }[]>("yandex_search_many", { queries: chunk.map((p) => p.query) });
        hits.forEach((h, j) => {
          const src = chunk[j];
          const options = h.tracks.map(toTrack);
          // Выбираем самое похожее из первых пяти результатов, а не просто первое
          let pick = 0;
          let score = 0;
          options.forEach((t, k) => {
            const s = similarity(src, t);
            if (s > score) { score = s; pick = k; }
          });
          const status = statusOf(score);
          rows.push({ src, options, pick, score, status, use: status !== "missing" });
        });
        progress = Math.min(list.length, i + chunk.length);
      }
      phase = "review";
    } catch (e) {
      error = String(e);
      phase = rows.length ? "review" : "paste";
    }
  }

  async function transfer() {
    error = "";
    phase = "transfer";
    progress = 0;
    const tracks = chosen.map((r) => r.options[r.pick]);
    const unique = [...new Map(tracks.map((t) => [t.id, t])).values()];
    try {
      if (target === "likes") {
        // В «Мне нравится» новые треки встают наверх, поэтому добавляем с конца списка: порядок сохранится
        const order = [...unique].reverse();
        for (let i = 0; i < order.length; i += 100) {
          const part = order.slice(i, i + 100);
          await invoke("yandex_like", { id: part.map((t) => t.id).join(","), like: true });
          progress = Math.min(order.length, i + part.length);
        }
      } else {
        const pl = await yandex.createPlaylist(playlistName.trim() || "Из ВКонтакте");
        let ids: string[] = [];
        for (let i = 0; i < unique.length; i += 100) {
          ids = [...ids, ...unique.slice(i, i + 100).map((t) => t.id)];
          await yandex.setPlaylistTracks(pl.id, ids);
          progress = ids.length;
        }
      }
      result = {
        added: unique.length,
        missing: rows.filter((r) => !r.use || !r.options[r.pick]).map((r) => `${r.src.b} — ${r.src.a}`),
      };
      phase = "done";
      await library.refresh("yandex");
    } catch (e) {
      error = `Перенос остановился: ${e}. Уже перенесено: ${progress}.`;
      phase = "review";
    }
  }

  async function copyMissing() {
    await navigator.clipboard.writeText(result.missing.join("\n")).catch(() => {});
  }
</script>

<section class="view">
  <h1>Импорт из ВКонтакте</h1>
  <p class="muted lead">
    Плеер находит твои треки из ВК в каталоге Яндекс Музыки и добавляет их в твой аккаунт Яндекса. С ВК плеер не
    связывается: нужен только скопированный список.
  </p>

  {#if !yandex.account}
    <div class="card warn">Сначала подключи Яндекс Музыку в разделе «Сервисы»: треки переносятся в неё.</div>
  {:else if phase === "paste"}
    <div class="card steps">
      <ol>
        <li>Открой в браузере <b>vk.com/audio</b> и пролистай список до самого конца.</li>
        <li>Нажми <kbd>Ctrl</kbd>+<kbd>A</kbd>, затем <kbd>Ctrl</kbd>+<kbd>C</kbd>.</li>
        <li>Вставь сюда. Подойдёт и простой список строк «Исполнитель — Название».</li>
      </ol>
      <textarea class="field" rows="12" placeholder="Вставь скопированный текст" bind:value={text}></textarea>
      <div class="bar">
        <span class="muted">Распознано треков: <b>{parsed.length}</b></span>
        <button class="btn primary" disabled={!parsed.length} onclick={search}>
          <Icon name="search" size={15} /> Найти в Яндекс Музыке
        </button>
      </div>
      {#if parsed.length}
        <details>
          <summary class="muted">Посмотреть, что распознано</summary>
          <ul class="preview">
            {#each parsed.slice(0, 200) as p, i (i)}<li>{p.b} — {p.a}</li>{/each}
            {#if parsed.length > 200}<li class="muted">…и ещё {parsed.length - 200}</li>{/if}
          </ul>
        </details>
      {/if}
    </div>
  {:else if phase === "search" || phase === "transfer"}
    {@const total = phase === "search" ? parsed.length : chosen.length}
    <div class="card">
      <b>{phase === "search" ? "Ищу треки в Яндекс Музыке…" : "Переношу в Яндекс Музыку…"}</b>
      <div class="progress"><i style="width: {total ? (progress / total) * 100 : 0}%"></i></div>
      <span class="muted">{progress} из {total}</span>
      {#if phase === "search"}<button class="btn" onclick={() => (cancel = true)}>Остановить и посмотреть найденное</button>{/if}
    </div>
  {:else if phase === "review"}
    <div class="card summary">
      <div class="stat ok"><b>{counts.found}</b> найдено</div>
      <div class="stat maybe"><b>{counts.maybe}</b> под вопросом</div>
      <div class="stat miss"><b>{counts.missing}</b> не найдено</div>
    </div>

    <div class="card">
      <div class="bar">
        <Chips options={[{ id: "all", label: "Все" }, { id: "found", label: "Найдено" }, { id: "maybe", label: "Под вопросом" }, { id: "missing", label: "Не найдено" }]} bind:value={filter} />
        <span class="muted">Отмечено: {chosen.length}</span>
      </div>
      <div class="rows">
        {#each visible as r (r.src.query)}
          <div class="row s-{r.status}">
            <input type="checkbox" bind:checked={r.use} disabled={!r.options.length} />
            <div class="src">
              <small class="muted">ВК</small>
              <span>{r.src.b} — {r.src.a}</span>
            </div>
            <div class="dst">
              <small class="muted">Яндекс</small>
              {#if r.options.length}
                <select class="field" bind:value={r.pick}>
                  {#each r.options as o, k (o.id)}
                    <option value={k}>{o.artist} — {o.title}</option>
                  {/each}
                </select>
              {:else}
                <span class="muted">ничего не нашлось</span>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    </div>

    <div class="card">
      <b>Куда добавить</b>
      <Chips options={[{ id: "likes", label: "В «Мне нравится»" }, { id: "playlist", label: "В новый плейлист" }]} bind:value={target} />
      {#if target === "playlist"}
        <input class="field" bind:value={playlistName} placeholder="Название плейлиста" />
      {/if}
      <div class="bar">
        <button class="btn" onclick={() => (phase = "paste")}>Назад</button>
        <button class="btn primary" disabled={!chosen.length} onclick={transfer}>
          Перенести {chosen.length} треков
        </button>
      </div>
    </div>
  {:else if phase === "done"}
    <div class="card done">
      <Icon name="check" size={28} />
      <b>Перенесено треков: {result.added}</b>
      <span class="muted">
        {target === "likes" ? "Они уже в «Мне нравится»" : `Плейлист «${playlistName}» создан`} в Яндекс Музыке и в плеере.
      </span>
      {#if result.missing.length}
        <span class="muted">Не перенесено: {result.missing.length}. Их можно найти вручную.</span>
        <button class="btn" onclick={copyMissing}><Icon name="copy" size={14} /> Скопировать список ненайденных</button>
      {/if}
      <button class="btn" onclick={() => { text = ""; rows = []; phase = "paste"; }}>Импортировать ещё</button>
    </div>
  {/if}

  {#if error}<p class="err">{error}</p>{/if}
</section>

<style>
  .view {
    padding: 28px 32px 40px;
    max-width: 1000px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  h1 {
    margin: 0;
    font-size: 30px;
  }
  .lead {
    margin: 0 0 6px;
    max-width: 680px;
    line-height: 1.5;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 18px 20px;
    border-radius: calc(var(--radius) + 2px);
    background: var(--panel);
    border: 1px solid var(--line);
  }
  .warn {
    color: #fbbf24;
  }
  ol {
    margin: 0;
    padding-left: 20px;
    line-height: 1.8;
  }
  kbd {
    padding: 1px 6px;
    border-radius: 5px;
    background: var(--panel-3);
    font-family: inherit;
    font-size: 12px;
  }
  textarea {
    resize: vertical;
    font-size: 13px;
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }
  details summary {
    cursor: pointer;
  }
  .preview {
    max-height: 240px;
    overflow: auto;
    margin: 8px 0 0;
    padding-left: 18px;
    font-size: 13px;
    line-height: 1.6;
  }
  .progress {
    height: 8px;
    border-radius: 8px;
    background: var(--panel-2);
    overflow: hidden;
  }
  .progress i {
    display: block;
    height: 100%;
    background: var(--grad);
    background-size: 200% 100%;
    animation: shimmer calc(2s * var(--anim)) linear infinite;
    transition: width 0.3s;
  }
  .summary {
    flex-direction: row;
    gap: 12px;
  }
  .stat {
    flex: 1;
    padding: 12px 16px;
    border-radius: var(--radius-sm);
    background: var(--panel);
  }
  .stat b {
    display: block;
    font-size: 26px;
    font-family: var(--font-head);
  }
  .ok b { color: #34d399; }
  .maybe b { color: #fbbf24; }
  .miss b { color: var(--danger); }
  .rows {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 460px;
    overflow: auto;
  }
  .row {
    display: grid;
    grid-template-columns: 24px 1fr 1fr;
    gap: 12px;
    align-items: center;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    border-left: 3px solid transparent;
  }
  .row:hover {
    background: var(--panel);
  }
  .s-found { border-left-color: #34d399; }
  .s-maybe { border-left-color: #fbbf24; }
  .s-missing { border-left-color: var(--danger); opacity: 0.75; }
  .row input {
    accent-color: var(--accent);
    width: 16px;
    height: 16px;
  }
  .src,
  .dst {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .src span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dst select {
    padding: 5px 8px;
    min-width: 0;
  }
  .dst select option {
    background: var(--bg);
  }
  .done {
    align-items: flex-start;
  }
  .done :global(svg) {
    color: #34d399;
  }
  .err {
    color: var(--danger);
    white-space: pre-wrap;
  }
</style>
