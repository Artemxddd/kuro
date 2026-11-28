<script lang="ts">
  import { onMount } from "svelte";
  import { mix } from "../lib/mix.svelte";
  import { MIX_MODES, MIX_SOURCES } from "../lib/mix";
  import { library } from "../lib/library.svelte";
  import { player } from "../lib/player.svelte";
  import { nav } from "../lib/nav.svelte";
  import TrackList from "./TrackList.svelte";
  import Icon from "./Icon.svelte";

  /** Профиль вкуса — из чего собран эфир */
  let profile = $derived(mix.profile);

  /** Треки эфира */
  let tracks = $derived(mix.list);

  /** Почему трек попал в эфир */
  let reasons = $derived(mix.reasons);

  /** Источники: доступность каждого сервиса */
  let available = $derived(mix.availableSources());

  onMount(() => {
    mix.ensureSources();
    void mix.prepare();
  });
  /** Запустить эфир */
  async function start() {
    await mix.generate(true);
  }

  /** Вернуться к настройкам источников */
  function back() {
    mix.started = false;
  }

  /** Плейлист «Мой эфир» — сохранить подборку к себе в библиотеку */
  let saving = $state(false);
  let saved = $state<string | null>(null);

  async function saveToPlaylist() {
    if (!tracks.length || saving) return;
    saving = true;
    saved = null;
    try {
      // Плейлист создаётся в том сервисе, где больше всего треков:
      // так он сразу появится в аккаунте и будет доступен с телефона
      const counts = new Map<string, number>();
      for (const t of tracks) counts.set(t.providerId, (counts.get(t.providerId) ?? 0) + 1);
      const providerId = [...counts.entries()].sort((a, b) => b[1] - a[1])[0]?.[0] ?? "local";
      const pl = await library.createPlaylist("Мой эфир", providerId);
      if (!pl) return;
      // В плейлист кладутся только треки его сервиса
      const mine = tracks.filter((t) => t.providerId === providerId);
      await library.addToPlaylist(pl, mine[0]);
      for (const t of mine.slice(1)) await library.addToPlaylist(pl, t);
      saved = pl.name;
    } catch {
      saved = null;
    } finally {
      saving = false;
    }
  }

  /** Название сервиса для переключателя источников */
  function sourceTitle(id: string) {
    return MIX_SOURCES.find((s) => s.id === id)?.title ?? id;
  }
</script>

<section class="view">
  <div class="head">
    <div>
      <h1>Мой эфир</h1>
      <p class="muted">Персональная подборка под твой вкус: библиотека, «Мне нравится», любимый жанр и то, что слушал за неделю.</p>
    </div>
    {#if mix.started}
      <div class="tools">
        <button class="btn primary" disabled={!tracks.length || mix.loading} onclick={() => player.playList(tracks, 0)}>
          <Icon name="play" size={14} /> Слушать эфир
        </button>
        <button class="btn" disabled={mix.loading} onclick={() => mix.generate(true)}>
          <Icon name="refresh" size={14} /> {mix.loading ? "Собираю…" : "Обновить"}
        </button>
        <button class="btn" disabled={!tracks.length || saving} onclick={saveToPlaylist}>
          <Icon name="list-plus" size={14} /> {saving ? "Сохраняю…" : "В плейлист"}
        </button>
        <button class="btn ghost" onclick={back}>
          <Icon name="settings" size={14} /> Настройка
        </button>
        {#if mix.hiddenCount}
          <button class="chip clear" title="Скрытые треки снова попадут в подборку" onclick={() => mix.unhideAll()}>
            Вернуть скрытые · {mix.hiddenCount}
          </button>
        {/if}
      </div>
    {/if}
  </div>

  {#if mix.error}
    <p class="err">{mix.error}</p>
  {/if}

  {#if !mix.started}
    <!-- Настройка: список треков не показываем, пока эфир не запущен -->
    <div class="setup">
      <div class="card">
        <div class="card-head">
          <span class="cap">Источники</span>
          <span class="muted small">Откуда брать треки</span>
        </div>
        <div class="sources">
          {#each MIX_SOURCES as s (s.id)}
            {@const state = available.find((a) => a.id === s.id)}
            <button
              class="src"
              class:on={mix.hasSource(s.id)}
              class:off={!state?.ok}
              disabled={!state?.ok}
              onclick={() => mix.toggleSource(s.id)}>
              <span class="dot"></span>
              <span class="txt">
                <b>{s.title}</b>
                <small>{state?.ok ? "включён" : state?.note}</small>
              </span>
            </button>
          {/each}
        </div>
      </div>

      <div class="card">
        <div class="card-head">
          <span class="cap">Что ищем</span>
          <span class="muted small">Как подбирать треки</span>
        </div>
        <div class="modes">
          {#each MIX_MODES as m (m.id)}
            <button class="mode" class:on={mix.mode === m.id} onclick={() => mix.setMode(m.id)}>
              <b>{m.title}</b>
              <small>{m.note}</small>
            </button>
          {/each}
        </div>
      </div>

      <div class="card">
        <div class="card-head">
          <span class="cap">Твой вкус</span>
          {#if profile && !profile.empty}
            <span class="muted small">{profile.signals} сигналов</span>
          {/if}
        </div>
        {#if profile && !profile.empty}
          <div class="taste">
            {#if profile.recent.length}
              <div class="row">
                <span class="lab">Сейчас слушаешь</span>
                <div class="chips">
                  {#each profile.recent.slice(0, 8) as a (a.name)}
                    <button class="chip fresh" title="{a.from.join(', ')} · вес {a.score}" onclick={() => nav.artist(a.name)}>
                      {a.name}
                    </button>
                  {/each}
                </div>
              </div>
            {/if}
            <div class="row">
              <span class="lab">Любимые исполнители</span>
              <div class="chips">
                {#each profile.artists.slice(0, 8) as a (a.name)}
                  <button class="chip" title="{a.from.join(', ')} · вес {a.score}" onclick={() => nav.artist(a.name)}>
                    {a.name}
                  </button>
                {/each}
              </div>
            </div>
            {#if profile.genres.length}
              <div class="row">
                <span class="lab">Любимый жанр</span>
                <div class="chips">
                  {#each profile.genres.slice(0, 6) as g (g.name)}
                    <span class="chip static">{g.name}</span>
                  {/each}
                </div>
              </div>
            {/if}
            <div class="row">
              <span class="lab">История</span>
              <div class="chips">
                <span class="chip static">{mix.weekPlays.length} за неделю</span>
                <span class="chip static">{mix.plays.length} всего</span>
                {#if mix.plays.length}
                  <button class="chip clear" onclick={() => mix.clearHistory()}>Очистить</button>
                {/if}
                {#if mix.hiddenCount}
                  <button class="chip clear" title="Скрытые треки снова попадут в подборку" onclick={() => mix.unhideAll()}>
                    Вернуть скрытые · {mix.hiddenCount}
                  </button>
                {/if}
              </div>
            </div>
          </div>
        {:else}
          <p class="muted">
            Пока пусто: добавь треки в библиотеку, отметь «Мне нравится» или послушай что-нибудь — и эфир соберётся
            вокруг твоего вкуса.
          </p>
        {/if}
      </div>

      <button class="go" onclick={start} disabled={mix.loading}>
        <Icon name="sparkles" size={16} />
        {mix.loading ? "Запускаю…" : "Запустить эфир"}
      </button>
      <p class="muted small center">
        Источники: {mix.sources.length ? mix.sources.map(sourceTitle).join(", ") : "не выбраны"}
      </p>
    </div>
  {:else}
    <!-- Живой эфир: треки появляются по ходу сбора -->
    <div class="live">
      {#if mix.loading}
        <div class="stage">
          <span class="spin"></span>
          <span>{mix.stage || "Собираю подборку…"}</span>
        </div>
      {:else if tracks.length}
        <div class="meta muted">
          {#if mix.similarTo}
            Похожие на «{mix.similarTo}» ·
          {/if}
          {tracks.length} треков · собрано {mix.generatedAt
            ? new Date(mix.generatedAt).toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit" })
            : "—"}
          {#if mix.hiddenCount}
            <button class="chip clear" title="Скрытые треки снова попадут в подборку" onclick={() => mix.unhideAll()}>
              Вернуть скрытые · {mix.hiddenCount}
            </button>
          {/if}
        </div>
      {/if}

      {#if tracks.length}
        <TrackList tracks={tracks} reasons={reasons} />
      {:else if !mix.loading}
        <div class="empty">
          <Icon name="sparkles" size={40} />
          <h2>Эфир пока пуст</h2>
          <p class="muted">
            Находок не нашлось: попробуй другой режим или добавь другие источники. Подборка не повторяет то, что уже есть в
            библиотеке.
          </p>
          <div class="empty-actions">
            <button class="btn" onclick={back}><Icon name="settings" size={15} /> Настройка</button>
            <button class="btn" onclick={() => mix.generate(true)}><Icon name="refresh" size={15} /> Собрать заново</button>
          </div>
        </div>
      {/if}
    </div>
  {/if}
</section>

<style>
  .view {
    padding: 28px 32px 48px;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: 16px;
    flex-wrap: wrap;
  }
  h1 {
    margin: 0;
    font-size: 30px;
    letter-spacing: -0.5px;
  }
  .head p {
    margin: 4px 0 0;
    max-width: 560px;
  }
  .tools {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
  }
  .btn.ghost {
    background: transparent;
    color: var(--muted);
  }
  .btn.ghost:hover {
    color: var(--text);
  }

  /* --- Настройка --- */
  .setup {
    display: flex;
    flex-direction: column;
    gap: 14px;
    margin-top: 24px;
    max-width: 780px;
  }
  .card {
    border: 1px solid var(--line-soft);
    border-radius: var(--radius);
    background: var(--panel);
    padding: 16px 18px;
  }
  .card-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 12px;
  }
  .cap {
    font-size: 11.5px;
    text-transform: uppercase;
    letter-spacing: 0.6px;
    color: var(--muted);
  }
  .small {
    font-size: 12px;
  }
  .center {
    text-align: center;
  }
  .sources {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 8px;
  }
  .src {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line-soft);
    background: var(--panel-2);
    text-align: left;
    transition: border-color 0.12s;
  }
  .src:hover:not(:disabled) {
    border-color: var(--line);
  }
  .src.on {
    border-color: var(--accent);
  }
  .src.off {
    opacity: 0.45;
    cursor: not-allowed;
  }
  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    border: 1px solid var(--line);
    flex-shrink: 0;
  }
  .src.on .dot {
    background: var(--accent);
    border-color: var(--accent);
  }
  .txt {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .txt b {
    font-weight: 600;
    font-size: 13.5px;
  }
  .txt small {
    color: var(--muted);
    font-size: 11.5px;
  }
  .modes {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 8px;
  }
  .mode {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line-soft);
    background: var(--panel-2);
    text-align: left;
  }
  .mode b {
    font-weight: 600;
    font-size: 13.5px;
  }
  .mode small {
    color: var(--muted);
    font-size: 11.5px;
  }
  .mode.on {
    border-color: var(--accent);
    color: var(--accent);
  }
  .mode.on small {
    color: var(--muted);
  }
  .taste {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .row {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .lab {
    font-size: 12px;
    color: var(--muted);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    padding: 5px 12px;
    border-radius: 20px;
    background: var(--panel-2);
    border: 1px solid transparent;
    color: var(--text);
    font-size: 12.5px;
  }
  button.chip:hover {
    border-color: var(--accent);
    color: var(--accent);
  }
  .chip.static {
    color: var(--muted);
  }
  .chip.fresh {
    border-color: var(--accent);
    color: var(--accent);
  }
  .chip.clear {
    color: var(--muted);
    border: 1px solid var(--line);
  }
  .chip.clear:hover {
    color: var(--danger);
    border-color: var(--danger);
  }
  .go {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 14px 20px;
    border-radius: var(--radius);
    border: 1px solid var(--accent);
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 15px;
    font-weight: 600;
  }
  .go:hover:not(:disabled) {
    background: var(--accent);
    color: #0b0b13;
  }
  .go:disabled {
    opacity: 0.6;
    cursor: default;
  }

  /* --- Эфир --- */
  .live {
    margin-top: 18px;
  }
  .stage {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 16px;
    margin-bottom: 10px;
    border: 1px solid var(--line-soft);
    border-radius: var(--radius);
    background: var(--panel);
    color: var(--muted);
    font-size: 13px;
  }
  .spin {
    width: 13px;
    height: 13px;
    border-radius: 50%;
    border: 2px solid var(--line);
    border-top-color: var(--accent);
    animation: spin 0.8s linear infinite;
    flex-shrink: 0;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .meta {
    margin: 18px 0 6px;
    font-size: 12.5px;
  }
  .err {
    color: var(--danger);
    white-space: pre-wrap;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    padding: 60px 0;
    color: var(--muted);
  }
  .empty h2 {
    color: var(--text);
    margin: 14px 0 4px;
  }
  .empty p {
    max-width: 420px;
    margin: 0 0 18px;
  }
  .empty-actions {
    display: flex;
    gap: 8px;
  }
</style>
