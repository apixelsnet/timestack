<script lang="ts">
  // Feature doc: 11-design (status marks)
  import Icon from './Icon.svelte';
  import type { Tone } from '../lib/types';

  /** A status mark: an icon and a word in the state's color. `busy` pulses the icon while something runs. */
  let { tone, label, busy = false, live = false }: { tone: Tone; label: string; busy?: boolean; live?: boolean } = $props();
  const ICON: Record<Tone, string> = { ok: 'stOk', wait: 'stWait', bad: 'stBad', off: 'stOff', new: 'stNew' };
</script>

<span class="stat {tone}" class:busy data-tone={tone} role={live ? 'status' : undefined}><Icon name={ICON[tone]} size={16} /><span>{label}</span></span>
