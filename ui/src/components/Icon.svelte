<script lang="ts">
  import { FILLED, PATHS } from '../lib/icons';
  let { name, size = 14 }: { name: string; size?: number } = $props();
  const filled = $derived(FILLED.has(name));
</script>

<svg data-icon={name} width={size} height={size} viewBox="0 0 16 16" aria-hidden="true" fill={filled ? 'currentColor' : 'none'} stroke={filled ? 'none' : 'currentColor'} stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{@html PATHS[name] ?? PATHS.meet}</svg>
