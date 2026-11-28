<script lang="ts">
  import Icon from "./Icon.svelte";

  /** Квадратная карточка: альбом или исполнитель (round) */
  let {
    title,
    sub = "",
    cover,
    round = false,
    onclick,
  }: { title: string; sub?: string; cover: string | null | undefined; round?: boolean; onclick: () => void } = $props();
</script>

<button class="card" class:round {onclick}>
  <span class="img">
    {#if cover}<img src={cover} alt="" loading="lazy" />{:else}<Icon name={round ? "user" : "music"} size={28} />{/if}
  </span>
  <b>{title}</b>
  {#if sub}<small>{sub}</small>{/if}
</button>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px;
    border-radius: var(--radius);
    text-align: left;
    min-width: 0;
    transition: background 0.15s, transform 0.15s;
  }
  .card:hover {
    background: var(--panel-2);
    transform: translateY(-2px);
  }
  .img {
    aspect-ratio: 1;
    width: 100%;
    border-radius: var(--radius-sm);
    overflow: hidden;
    background: var(--panel-2);
    display: grid;
    place-items: center;
    color: var(--muted);
    margin-bottom: 6px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.25);
  }
  .round .img {
    border-radius: 50%;
  }
  .round {
    text-align: center;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  b,
  small {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  b {
    font-weight: 600;
    font-size: 14px;
  }
  small {
    color: var(--muted);
    font-size: 12px;
  }
</style>
