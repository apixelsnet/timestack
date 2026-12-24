<script lang="ts">
  // The window of a short form: labels above their fields, and buttons that say what they do.
  // The keyboard stays inside, and goes back to where it was. Feature doc: docs/features/11-design.md
  import type { Snippet } from 'svelte';
  import { keepFocus } from '../lib/focus';
  import { tr } from '../lib/i18n.svelte';
  import { scrim, dialog } from '../lib/motion';

  interface Props {
    title: string; intro?: string; submit: string;
    /** On the button while `busy`. */
    working?: string; busy?: boolean; ready?: boolean; err?: string;
    /** The button deletes something that cannot be put back. */
    danger?: boolean;
    onsubmit: () => void; onclose: () => void; children: Snippet;
  }
  let { title, intro = '', submit, working = submit, busy = false, ready = true, err = '', danger = false, onsubmit, onclose, children }: Props = $props();
  const id = $props.id();
  function keys(e: KeyboardEvent) {
    if (e.key !== 'Escape') return;
    e.preventDefault(); e.stopPropagation();
    if (!busy) onclose();
  }
</script>

<div class="scrim" role="presentation" in:scrim|global out:scrim|global={{ out: true }}>
  <div class="modal fdlg" role="dialog" aria-modal="true" aria-labelledby={id} tabindex="-1" onkeydown={keys} {@attach keepFocus} in:dialog|global style="width:min(520px,100%)">
    <form novalidate onsubmit={(e) => { e.preventDefault(); if (ready && !busy) onsubmit(); }}>
      <div class="modal-h"><div><h3 {id}>{title}</h3>{#if intro}<p>{intro}</p>{/if}</div></div>
      <div class="modal-b">
        {@render children()}
        {#if err}<p class="callout err-text" role="alert">{err}</p>{/if}
      </div>
      <div class="modal-f">
        <button type="button" class="btn" disabled={busy} onclick={onclose}>{tr('Cancel')}</button>
        <button type="submit" class="btn" class:primary={!danger} class:danger disabled={busy || !ready}>{busy ? working : submit}</button>
      </div>
    </form>
  </div>
</div>
