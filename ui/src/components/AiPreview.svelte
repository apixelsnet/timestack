<script lang="ts">
  // Show what will be sent: the first request of each kind shows its text.
  // Feature doc: docs/features/31-ai.md
  import { app } from '../lib/state.svelte';
  import { scrim, dialog } from '../lib/motion';
  import { tr } from '../lib/i18n.svelte';
  const p = $derived(app.aiPreview);
  let always = $state(false);
</script>

{#if p}
<div class="scrim" role="presentation" in:scrim out:scrim={{ out: true }} onkeydown={(e) => { if (e.key === 'Escape') p.resolve(false); }}>
  <div class="modal" role="dialog" in:dialog aria-modal="true" aria-labelledby="aiT" style="width:min(620px,100%)">
    <div class="modal-h"><div><h3 id="aiT">{tr('What “{kind}” sends', { kind: p.kind })}</h3><p>{tr('This text goes to your AI provider. You see it once for each kind of request. To skip this step, check “Send AI requests directly from now on” below, or turn off Settings › AI › Show what will be sent.')}</p></div></div>
    <div class="modal-b"><pre class="sent">{p.text}</pre></div>
    <div class="modal-f">
      <label class="always"><input type="checkbox" bind:checked={always} />{tr('Send AI requests directly from now on')}</label>
      <span class="grow"></span>
      <button class="btn" onclick={() => p.resolve(false)}>{tr('Cancel')}</button><button class="btn primary" onclick={() => p.resolve(true, always)}>{tr('Send')}</button>
    </div>
  </div>
</div>
{/if}

<style>
  .always{display:flex; gap:6px; align-items:center; font-size:13px; color:var(--fg)}
  .sent{margin:0; max-height:320px; overflow:auto; white-space:pre-wrap; font:12.5px/1.45 var(--font-ui); background:var(--sunken); border-radius:4px; padding:10px}
</style>
