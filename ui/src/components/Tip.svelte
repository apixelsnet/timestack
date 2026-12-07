<script lang="ts">
  // A first-visit hint: one per page, pointing at its least obvious feature. It shows once,
  // can be closed, and Settings › General › Show tips turns all of them off.
  // Feature doc: docs/features/03-window-shell.md
  import Icon from './Icon.svelte';
  import { app, settingsChanged } from '../lib/state.svelte';
  import { fade } from '../lib/motion';
  import { tr } from '../lib/i18n.svelte';

  let { id, text, style = '' }: { id: string; text: string; style?: string } = $props();
  const shown = $derived(app.settings.showTips !== false && !(app.settings.tipsSeen ?? []).includes(id));
  function close() { app.settings.tipsSeen = [...(app.settings.tipsSeen ?? []), id]; settingsChanged(); }
</script>

{#if shown}
  <div class="pagetip" role="note" aria-label={tr('Tip')} {style} out:fade={{ out: true }}>
    <Icon name="info" size={14} /><span>{text}</span>
    <button type="button" class="btn ghost icon sm" aria-label={tr('Close the tip')} onclick={close}>×</button>
  </div>
{/if}

<style>
  .pagetip{display:flex; align-items:center; gap:8px; padding:6px 6px 6px 10px; border:1px solid var(--line); border-inline-start:3px solid var(--accent); border-radius:4px; background:var(--surface); font-size:12.5px; color:var(--fg)}
  .pagetip :global(svg){color:var(--accent); flex:none}
  .pagetip span{flex:1; min-width:0}
</style>
