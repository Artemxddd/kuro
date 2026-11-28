<script lang="ts">
  import { player } from "../lib/player.svelte";
  import { fmtTime } from "../lib/format";
  import Icon from "./Icon.svelte";
  import ArtistLink from "./ArtistLink.svelte";
  import { panelIn, panelOut } from "../lib/anim";

  let { onclose }: { onclose: () => void } = $props();

  let upcoming = $derived(player.queue.slice(player.index + 1).map((t, i) => ({ t, i: player.index + 1 + i })));
  let left = $derived(upcoming.reduce((s, x) => s + (x.t.duration || 0), 0));
</script>

<aside class="queue glass" in:panelIn out:panelOut>
  <header>
    <h2>Очередь</h2>
    <button class="icon-btn" title="Закрыть (Q)" onclick={onclose}><Icon name="x" size={16} /></button>
  </header>

  {#if player.current}
    <div class="label">Сейчас играет</div>
    <div class="item now">
      <div class="cover">
        {#if player.cover}<img src={player.cover} alt="" />{:else}<Icon name="music" size={16} />{/if}
      </div>
      <div class="meta">
        <b>{player.current.title}</b>
        <small><ArtistLink artist={player.current.artist} artistId={player.current.artistId} /></small>
      </div>
      {#if player.playing}<span class="bars"><i></i><i></i><i></i></span>{/if}
    </div>
  {/if}

  <div class="label row">
    <span>Далее · {upcoming.length} · {fmtTime(left)}</span>
    {#if upcoming.length}
      <button class="link" onclick={() => player.clearUpcoming()}>Очистить</button>
    {/if}
  </div>

  <div class="list">
    {#each upcoming as { t, i } (t.providerId + t.id + i)}
      <div class="item" role="button" tabindex="0" ondblclick={() => player.jumpTo(i)} onkeydown={(e) => e.key === "Enter" && player.jumpTo(i)}>
        <div class="cover small">
          {#if t.cover}<img src={t.cover} alt="" loading="lazy" />{:else}<Icon name="music" size={14} />{/if}
        </div>
        <div class="meta">
          <b>{t.title}</b>
          <small>{t.artist}</small>
        </div>
        <div class="tools">
          <button class="icon-btn" title="Играть" onclick={() => player.jumpTo(i)}><Icon name="play" size={13} /></button>
          <button class="icon-btn" title="Убрать" onclick={() => player.removeAt(i)}><Icon name="x" size={14} /></button>
        </div>
      </div>
    {:else}
      <p class="muted empty">После текущего трека ничего нет. Добавляй треки кнопкой «В очередь» в списке.</p>
    {/each}
  </div>
</aside>

<style>
  .queue {
    width: 100%;
    height: 100%;
    border-radius: calc(var(--radius) + 4px);
    display: flex;
    flex-direction: column;
    padding: 14px 10px 10px;
    min-height: 0;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0 6px 6px;
  }
  h2 {
    margin: 0;
    font-size: 17px;
  }
  .label {
    font-size: 11.5px;
    text-transform: uppercase;
    letter-spacing: 0.6px;
    color: var(--muted);
    padding: 12px 8px 6px;
  }
  .label.row {
    display: flex;
    justify-content: space-between;
  }
  .link {
    color: var(--accent);
    font-size: 11.5px;
    text-transform: none;
    letter-spacing: 0;
  }
  .list {
    flex: 1;
    overflow-y: auto;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    outline: none;
  }
  .item:hover,
  .item:focus-visible {
    background: var(--panel);
  }
  .item.now {
    background: var(--accent-soft);
  }
  .cover {
    width: 40px;
    height: 40px;
    flex-shrink: 0;
    border-radius: 8px;
    background: var(--panel-2);
    display: grid;
    place-items: center;
    overflow: hidden;
    color: var(--muted);
  }
  .cover.small {
    width: 34px;
    height: 34px;
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .meta b,
  .meta small {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta b {
    font-weight: 600;
    font-size: 13.5px;
  }
  .meta small {
    color: var(--muted);
    font-size: 12px;
  }
  .tools {
    display: none;
  }
  .item:hover .tools {
    display: flex;
  }
  .tools .icon-btn {
    width: 28px;
    height: 28px;
  }
  .empty {
    padding: 8px;
    font-size: 13px;
    line-height: 1.5;
  }
  .bars {
    display: flex;
    gap: 2px;
    align-items: flex-end;
    height: 14px;
  }
  .bars i {
    width: 3px;
    background: var(--accent);
    border-radius: 2px;
    animation: eq 0.9s ease-in-out infinite;
  }
  .bars i:nth-child(2) { animation-delay: -0.3s; }
  .bars i:nth-child(3) { animation-delay: -0.6s; }
  @keyframes eq {
    0%, 100% { height: 4px; }
    50% { height: 14px; }
  }
</style>
