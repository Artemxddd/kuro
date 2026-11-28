<script lang="ts">
  import { cache } from "../lib/cache.svelte";
  import { settings, saveSettings } from "../lib/settings.svelte";
  import { yandex } from "../lib/providers/registry";
  import Icon from "./Icon.svelte";
  import Toggle from "./Toggle.svelte";

  let stats = $state<{ count: number; bytes: number; path: string }>({ count: 0, bytes: 0, path: "" });
  let confirmClear = $state(false);

  $effect(() => {
    cache.items.length;
    cache.stats().then((s) => (stats = s));
  });

  function size(bytes: number) {
    const mb = bytes / (1024 * 1024);
    return mb >= 1024 ? `${(mb / 1024).toFixed(2)} ГБ` : `${mb.toFixed(1)} МБ`;
  }

  async function clear() {
    if (!confirmClear) {
      confirmClear = true;
      setTimeout(() => (confirmClear = false), 4000);
      return;
    }
    confirmClear = false;
    await cache.clear();
  }
</script>

<section class="block">
  <h3>Офлайн</h3>
  <p class="muted">
    Сохранённые треки лежат на диске и играют без интернета. У трека в списке появляется галочка — значит, копия уже
    есть. Нажми на неё, чтобы убрать трек из офлайна.
  </p>

  <Toggle
    label="Сохранять любимые треки"
    hint="Треки из «Мне нравится» будут сами уходить в оффлайн-кэш"
    bind:checked={settings.cacheLikes}
    onchange={() => saveSettings()} />

  <div class="stat">
    <Icon name="disk" size={18} />
    <div class="txt">
      <b>{cache.summary()}</b>
      {#if stats.path}<small class="muted">{stats.path}</small>{/if}
    </div>
    <button class="btn danger" class:armed={confirmClear} onclick={clear} disabled={!cache.items.length || cache.busy}>
      {confirmClear ? "Точно очистить?" : "Очистить кэш"}
    </button>
  </div>

  {#if cache.busy && cache.progress}
    <p class="muted">
      Сохраняю {cache.progress.done} из {cache.progress.total}…
    </p>
  {/if}
  {#if cache.error}
    <p class="err">{cache.error}</p>
  {/if}

  {#if cache.items.length}
    <ul class="files">
      {#each cache.items as item (item.id)}
        <li>
          <span class="name">
            <b>{item.title}</b>
            <small class="muted">{item.artist}{item.album ? ` · ${item.album}` : ""}</small>
          </span>
          <span class="muted size">{size(item.size)}</span>
          <button class="icon-btn" title="Убрать из офлайна" onclick={() => cache.remove({ providerId: item.providerId, id: item.trackId })}>
            <Icon name="trash" size={15} />
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="muted">Пока пусто. Нажми «Сохранить для офлайна» в меню трека — или сохрани целый плейлист.</p>
  {/if}

  {#if settings.cacheLikes && !yandex.account}
    <p class="muted small">Чтобы это работало, войди в «Яндекс Музыку» на странице «Сервисы».</p>
  {/if}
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
  }
  p {
    margin: 0;
  }
  .stat {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: var(--radius-sm);
    background: var(--panel-2);
    color: var(--accent);
  }
  .stat .txt {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-width: 0;
    color: var(--text);
  }
  .stat .txt small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .files {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 320px;
    overflow: auto;
  }
  .files li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
  }
  .files li:hover {
    background: var(--panel-2);
  }
  .name {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-width: 0;
  }
  .name b {
    font-size: 13.5px;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .name small {
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .size {
    font-size: 12px;
    white-space: nowrap;
  }
  .icon-btn {
    color: var(--muted);
  }
  .icon-btn:hover {
    color: var(--danger);
  }
  .danger.armed {
    color: #fff;
    background: var(--danger);
    border-color: var(--danger);
  }
  .err {
    color: var(--danger);
  }
  .small {
    font-size: 12.5px;
  }
</style>
