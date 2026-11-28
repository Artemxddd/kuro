<script lang="ts">
  import { player } from "../lib/player.svelte";
  import Icon from "./Icon.svelte";

  let { onopen }: { onopen: () => void } = $props();

  let progress = $derived(player.duration ? (player.position / player.duration) * 100 : 0);
</script>

{#if player.current}
  <div class="mini">
    <button class="strip" onclick={onopen} aria-label="Открыть плеер">
      <span class="line" style="width: {progress}%"></span>
    </button>
    <button class="cover" onclick={onopen}>
      {#if player.current.cover}
        <img src={player.current.cover} alt="" />
      {:else}
        <Icon name="music" size={16} />
      {/if}
    </button>
    <button class="info" onclick={onopen}>
      <b>{player.current.title}</b>
      <small>{player.current.artist}</small>
    </button>
    <button class="mbtn play" onclick={() => player.toggle()} aria-label="Пауза или играть">
      <Icon name={player.playing ? "pause" : "play"} size={20} />
    </button>
    <button class="mbtn" onclick={() => player.next()} aria-label="Следующий трек">
      <Icon name="next" size={20} />
    </button>
  </div>
{/if}

<style>
  .mini {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px 8px 12px;
    margin: 0 10px 8px;
    border-radius: 18px;
    background: var(--surface);
    border: 1px solid var(--line);
    position: relative;
  }
  .strip {
    position: absolute;
    left: 12px;
    right: 12px;
    top: 0;
    height: 2px;
    padding: 0;
    background: transparent;
  }
  .strip .line {
    display: block;
    height: 2px;
    background: var(--grad);
    border-radius: 2px;
  }
  .cover {
    width: 40px;
    height: 40px;
    flex-shrink: 0;
    border-radius: 11px;
    overflow: hidden;
    background: var(--surface-2);
    display: grid;
    place-items: center;
    color: var(--muted);
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
    text-align: left;
  }
  .info b,
  .info small {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .info b {
    font-size: 13.5px;
    font-weight: 600;
  }
  .info small {
    font-size: 11.5px;
    color: var(--muted);
  }
</style>
