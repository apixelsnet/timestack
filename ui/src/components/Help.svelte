<script lang="ts">
  // A help tip: a small (?) button beside a field that explains, in plain words, what to type there.
  // Hover or focus shows it; a click keeps it open until a second click, Esc, or a click elsewhere.
  // Feature doc: docs/features/11-design.md
  import { tick } from 'svelte';
  import Icon from './Icon.svelte';
  import { tr } from '../lib/i18n.svelte';

  /** `about` names the field ("More about Password"); `text` is the explanation. */
  let { text, about }: { text: string; about: string } = $props();
  const id = `tip-${Math.random().toString(36).slice(2, 9)}`;
  let btn = $state<HTMLButtonElement>();
  let tip = $state<HTMLDivElement>();
  let open = $state(false);
  let pinned = $state(false);
  let pos = $state({ x: 0, y: 0 });
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function show() {
    clearTimeout(timer);
    open = true;
    await tick();
    place();
  }
  function hide() { clearTimeout(timer); open = false; pinned = false; }
  /** Below the button, centered on it and kept inside the window; above it when there is no room below. */
  function place() {
    if (!btn || !tip) return;
    const b = btn.getBoundingClientRect(), t = tip.getBoundingClientRect(), m = 8;
    const x = Math.max(m, Math.min(b.left + b.width / 2 - t.width / 2, innerWidth - t.width - m));
    let y = b.bottom + 6;
    if (y + t.height > innerHeight - m) y = b.top - 6 - t.height;
    pos = { x, y: Math.max(m, y) };
  }
  function enter() { clearTimeout(timer); if (!open) timer = setTimeout(show, 300); }
  function leave() { clearTimeout(timer); if (!pinned) timer = setTimeout(hide, 120); }
  function toggle(e: MouseEvent) {
    e.preventDefault(); e.stopPropagation();
    if (pinned) hide(); else { pinned = true; void show(); }
  }
  /** Moves the tip to the window's root, so a scrolling dialog or row cannot clip it. */
  function portal(node: HTMLElement) {
    (document.getElementById('appRoot') ?? document.body).appendChild(node);
    return { destroy() { node.remove(); } };
  }
  $effect(() => {
    if (!open) return;
    // Esc closes the tip only, not the dialog under it.
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.stopPropagation(); e.preventDefault(); hide(); } };
    const away = (e: PointerEvent) => { const n = e.target as Node; if (!btn?.contains(n) && !tip?.contains(n)) hide(); };
    addEventListener('keydown', key, true);
    addEventListener('pointerdown', away, true);
    addEventListener('scroll', hide, true);
    addEventListener('resize', hide);
    return () => {
      removeEventListener('keydown', key, true);
      removeEventListener('pointerdown', away, true);
      removeEventListener('scroll', hide, true);
      removeEventListener('resize', hide);
    };
  });
</script>

<button bind:this={btn} type="button" class="help" aria-label={tr('More about {field}', { field: about })} aria-expanded={open} aria-describedby={open ? id : undefined}
  onclick={toggle} onpointerenter={enter} onpointerleave={leave} onfocus={() => void show()} onblur={() => { if (!pinned) hide(); }}><Icon name="help" size={14} /></button>
{#if open}
  <div bind:this={tip} use:portal {id} role="tooltip" class="tip" style:left="{pos.x}px" style:top="{pos.y}px" onpointerenter={() => clearTimeout(timer)} onpointerleave={leave}>{tr(text)}</div>
{/if}
