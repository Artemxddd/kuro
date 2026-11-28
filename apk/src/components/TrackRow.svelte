<script lang="ts">
  import type { Track } from "../lib/types";
  import { fmtTime, SOURCE_NAMES } from "../lib/format";
  import { player } from "../lib/player.svelte";
  import Icon from "./Icon.svelte";

  let { track, list = [], showSource = true }: { track: Track; list?: Track[]; showSource?: boolean } = $props();

  let active = $derived(player.current?.id === track.id && player.current?.providerId === track.providerId);

  function play() {
    player.current?.id === track.id ? player.toggle() : player.playNow(track, list.length ? list : [track]);
  }
</script>

<div class="row" class:active>
  <button class="cover" onclick={play} aria-label="Играть">
    {#if track.cover}
      <img src={track.cover} alt="" loading="lazy" />
    {:else}
      <span class="ph"><Icon name="music" size={18} /></span>
    {/if}
    {#if active && player.playing}
      <span class="eq"><i></i><i></i><i></i></span>
    {/if}
  </button>

  <button class="meta" onclick={play}>
    <b>{track.title}</b>
    <small>
      {track.artist}
      {#if showSource}<span class="src">{SOURCE_NAMES[track.providerId] ?? track.providerId}</span>{/if}
    </small>
  </button>

  <span class="dur">{fmtTime(track.duration)}</span>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 4px;
    border-radius: var(--radius-sm);
  }
  .row.active {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  .cover {
    position: relative;
    width: 48px;
    height: 48px;
    flex-shrink: 0;
    border-radius: 12px;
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
  .ph {
    display: grid;
    place-items: center;
  }
  .eq {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    gap: 2px;
    padding-bottom: 8px;
    background: rgba(0, 0, 0, 0.45);
  }
  .eq i {
    width: 3px;
    background: var(--accent);
    border-radius: 2px;
    animation: eq 0.9s ease-in-out infinite;
  }
  .eq i:nth-child(1) { height: 8px; }
  .eq i:nth-child(2) { height: 14px; animation-delay: -0.3s; }
  .eq i:nth-child(3) { height: 10px; animation-delay: -0.6s; }
  @keyframes eq {
    0%, 100% { transform: scaleY(0.5); }
    50% { transform: scaleY(1); }
  }
  .meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    text-align: left;
  }
  .meta b,
  .meta small {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta b {
    font-size: 14.5px;
    font-weight: 600;
  }
  .meta small {
    font-size: 12.5px;
    color: var(--muted);
  }
  .src {
    margin-left: 6px;
    font-size: 10.5px;
    padding: 1px 6px;
    border-radius: 99px;
    background: var(--surface-2);
    color: var(--muted);
  }
  .dur {
    font-size: 12px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
</style>
