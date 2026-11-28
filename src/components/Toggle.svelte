<script lang="ts">
  let {
    label,
    checked = $bindable(),
    hint = "",
    onchange,
  }: { label: string; checked: boolean; hint?: string; onchange?: () => void } = $props();
</script>

<label class="toggle">
  <span class="text">
    {label}
    {#if hint}<small>{hint}</small>{/if}
  </span>
  <input type="checkbox" bind:checked {onchange} />
  <span class="track"><i></i></span>
</label>

<style>
  .toggle {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    cursor: pointer;
    padding: 4px 0;
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  small {
    color: var(--muted);
    font-size: 12px;
  }
  input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .track {
    width: 40px;
    height: 22px;
    flex-shrink: 0;
    border-radius: 22px;
    background: var(--panel-3);
    position: relative;
    transition: background 0.2s;
  }
  .track i {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
    transition: transform 0.2s cubic-bezier(0.3, 1.4, 0.5, 1);
  }
  input:checked + .track {
    background: var(--grad);
    background-size: 200% 100%;
  }
  input:checked + .track i {
    transform: translateX(18px);
  }
  input:focus-visible + .track {
    box-shadow: 0 0 0 2px var(--accent);
  }
</style>
