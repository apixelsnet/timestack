<script lang="ts">
  let { p, size = 132, stroke = 12 }: { p: number; size?: number; stroke?: number } = $props();
  const r = $derived((size - stroke) / 2);
  const c = $derived(2 * Math.PI * r);
</script>

<svg width={size} height={size} viewBox="0 0 {size} {size}" aria-hidden="true">
  <circle cx={size / 2} cy={size / 2} {r} fill="none" style="stroke:var(--sunken)" stroke-width={stroke} />
  <circle cx={size / 2} cy={size / 2} {r} fill="none" style="stroke:var(--accent)" stroke-width={stroke} stroke-linecap="round" class="arc" stroke-dasharray={c} style:stroke-dashoffset={c * (1 - p)} transform="rotate(-90 {size / 2} {size / 2})" />
</svg>
