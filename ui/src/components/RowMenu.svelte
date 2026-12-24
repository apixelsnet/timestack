<script lang="ts">
  // The less used actions of a row, behind a button with three dots.
  // Feature doc: docs/features/11-design.md
  import { tick } from 'svelte';
  import Icon from './Icon.svelte';
  import { pop, fade } from '../lib/motion';
  import { tr } from '../lib/i18n.svelte';

  interface Action { text: string; run: () => void; danger?: boolean; off?: boolean; icon?: string; key?: string }
  let { about, actions, id }: { about: string; actions: Action[]; id?: string } = $props();
  let open = $state(false);
  let up = $state(false);
  let root = $state<HTMLElement>();
  let button = $state<HTMLButtonElement>();
  const items = () => [...(root?.querySelectorAll<HTMLElement>('[role=menuitem]:not(:disabled)') ?? [])];

  async function toggle() {
    open = !open;
    if (!open || !button) return;
    up = button.getBoundingClientRect().bottom + actions.length * 36 + 24 > innerHeight;
    await tick();
    items()[0]?.focus();
  }
  function run(a: Action) { open = false; button?.focus(); a.run(); }
  function keys(e: KeyboardEvent) {
    if (!open) return;
    const all = items(), at = all.indexOf(document.activeElement as HTMLElement);
    if (e.key === 'Escape') { e.stopPropagation(); open = false; button?.focus(); }
    else if (e.key === 'Tab') open = false;
    else if (['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key)) {
      e.preventDefault();
      const to = e.key === 'Home' ? 0 : e.key === 'End' ? all.length - 1 : (at + (e.key === 'ArrowDown' ? 1 : -1) + all.length) % all.length;
      all[to]?.focus();
    }
  }
</script>

<svelte:window onpointerdown={(e) => { if (open && !root?.contains(e.target as Node)) open = false; }} />
<!-- svelte-ignore a11y_no_static_element_interactions -->
<span class="rowmenu" bind:this={root} onkeydown={keys}>
  <button type="button" class="btn ghost icon" {id} bind:this={button} aria-haspopup="menu" aria-expanded={open} aria-label={tr('More for {name}', { name: about })} title={tr('More')} onclick={toggle}><Icon name="more" size={16} /></button>
  {#if open}<div class="menu" class:up role="menu" aria-label={tr('More for {name}', { name: about })} in:pop out:fade={{ out: true }}>
    {#each actions as a (a.text)}<button type="button" role="menuitem" tabindex="-1" class:danger={a.danger} disabled={a.off} onclick={() => run(a)}>{#if a.icon}<b><Icon name={a.icon} size={14} />{a.text}</b>{:else}{a.text}{/if}{#if a.key}<span>{a.key}</span>{/if}</button>{/each}
  </div>{/if}
</span>
