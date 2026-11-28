<script lang="ts">
  let {
    label,
    value = $bindable(),
    min,
    max,
    step = 1,
    format = (v: number) => String(v),
  }: { label: string; value: number; min: number; max: number; step?: number; format?: (v: number) => string } = $props();
</script>

<label class="slider">
  <span class="l">{label}</span>
  <input type="range" {min} {max} {step} bind:value style="--fill: {((value - min) / (max - min)) * 100}%" />
  <span class="v">{format(value)}</span>
</label>

<style>
  .slider {
    display: grid;
    grid-template-columns: 150px 1fr 64px;
    align-items: center;
    gap: 14px;
    color: var(--muted);
  }
  .v {
    text-align: right;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
</style>
