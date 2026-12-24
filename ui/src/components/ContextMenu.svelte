<script lang="ts">
  // The right-click menu of an event, a task, an empty time or an email. The Menu key and Shift+F10
  // open it too. What it does can also be done without it.
  // Feature doc: docs/features/11-design.md
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import { app } from '../lib/state.svelte';
  import { pop } from '../lib/motion';
  import { tr } from '../lib/i18n.svelte';

  const m = app.menu;
  let root = $state<HTMLElement>();
  let at = $state({ x: m?.x ?? 0, y: m?.y ?? 0 });
  const items = () => [...(root?.querySelectorAll<HTMLElement>('[role=menuitem]:not(:disabled)') ?? [])];

  onMount(() => {
    // Inside the window: to the left of the pointer or above it where there is no room.
    const w = root?.offsetWidth ?? 0, h = root?.offsetHeight ?? 0, rtl = document.dir === 'rtl';
    const x = rtl ? at.x - w : at.x;
    at = { x: Math.max(8, Math.min(x + w > innerWidth - 8 ? at.x - w : x, innerWidth - w - 8)), y: Math.max(8, at.y + h > innerHeight - 8 ? Math.min(at.y - h, innerHeight - h - 8) : at.y) };
    items()[0]?.focus({ preventScroll: true });
  });
  function close(back = true) {
    if (app.menu !== m) return;
    app.menu = null;
    if (back) m?.from?.focus({ preventScroll: true });
  }
  function keys(e: KeyboardEvent) {
    const all = items(), i = all.indexOf(document.activeElement as HTMLElement);
    e.stopPropagation();
    if (e.key === 'Escape' || e.key === 'Tab') { e.preventDefault(); close(); }
    else if (['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key)) {
      e.preventDefault();
      all[e.key === 'Home' ? 0 : e.key === 'End' ? all.length - 1 : (i + (e.key === 'ArrowDown' ? 1 : -1) + all.length) % all.length]?.focus();
    }
  }
</script>

<svelte:window onpointerdown={(e) => { if (!root?.contains(e.target as Node)) close(false); }} onwheel={() => close(false)} onresize={() => close(false)} onblur={() => close(false)} />
{#if m}
  <div class="menu ctx" role="menu" tabindex="-1" aria-label={tr('Actions for {name}', { name: m.about })} bind:this={root} style="left:{at.x}px;top:{at.y}px" onkeydown={keys} oncontextmenu={(e) => e.preventDefault()} in:pop>
    {#each m.actions as a (a.text)}
      {#if a.line}<hr />{/if}
      <button type="button" role="menuitem" tabindex="-1" class:danger={a.danger} disabled={a.off} onclick={() => { close(); a.run(); }}><b><i>{#if a.icon}<Icon name={a.icon} size={14} />{/if}</i>{a.text}</b>{#if a.key}<span>{a.key}</span>{/if}</button>
    {/each}
  </div>
{/if}
