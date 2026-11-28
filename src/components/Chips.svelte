<script lang="ts" generics="T extends string">
  let { options, value = $bindable() }: { options: { id: T; label: string }[]; value: T } = $props();
</script>

<div class="chips">
  {#each options as o (o.id)}
    <button type="button" class:sel={value === o.id} onclick={() => (value = o.id)}>{o.label}</button>
  {/each}
</div>

<style>
  .chips {
    display: inline-flex;
    align-self: flex-start;
    width: fit-content;
    flex-wrap: wrap;
    gap: 4px;
    padding: 4px;
    border-radius: calc(var(--radius-sm) + 4px);
    background: var(--panel);
  }
  button {
    padding: 7px 14px;
    border-radius: var(--radius-sm);
    color: var(--muted);
    font-size: 13px;
    transition: background 0.15s, color 0.15s;
  }
  button:hover {
    color: var(--text);
  }
  button.sel {
    background: var(--panel-3);
    color: var(--text);
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.15);
  }
</style>
