<script lang="ts">
  // Update available: the version, what's new, and Download and install.
  // Feature doc: docs/features/30-packaging-and-updates.md
  import { app, toast } from '../lib/state.svelte';
  import { scrim, dialog } from '../lib/motion';
  import { backend } from '../lib/backend';

  const offer = $derived(app.update);
  let busy = $state(false);
  let err = $state('');
  function later() { app.update = null; }
  async function install() {
    busy = true; err = '';
    try {
      const v = await backend.updateInstall();
      toast(`TimeStack ${v} is installed. It starts again in a moment.`);
      app.update = null;
    } catch (e) {
      err = typeof e === 'string' ? e : e instanceof Error ? e.message : 'The update was not installed.';
    } finally { busy = false; }
  }
</script>

{#if offer}
<div class="scrim" role="presentation" in:scrim|global out:scrim|global={{ out: true }} onclick={(e) => { if (e.target === e.currentTarget) later(); }} onkeydown={(e) => { if (e.key === 'Escape') later(); }}>
  <div class="modal" role="dialog" in:dialog|global aria-modal="true" aria-labelledby="upT" style="width:min(480px,100%)">
    <div class="modal-h"><div><h3 id="upT">Update available</h3><p>TimeStack {offer.version} is ready. You have {app.version}. Your settings, mail and calendars stay as they are.</p></div></div>
    <div class="modal-b">
      {#if offer.notes.length}
        <h4 class="wn">What’s new</h4>
        <div class="notes">{#each offer.notes as n, i (i)}{#if n.kind === 'heading'}<b>{n.text}</b>{:else}<p>• {n.text}</p>{/if}{/each}</div>
        {#if offer.more}<p class="more">And {offer.more} more {offer.more === 1 ? 'change' : 'changes'}.</p>{/if}
      {/if}
      {#if offer.changelog}<button type="button" class="linkbtn" onclick={() => backend.openUrl(offer.changelog ?? '').catch(() => {})}>See the full changelog</button>{/if}
      {#if err}<p class="callout" role="alert">{err}</p>{/if}
    </div>
    <div class="modal-f">
      <button class="btn" onclick={later}>Later</button>
      <button class="btn primary" disabled={busy} onclick={install}>{busy ? 'Installing…' : 'Download and install'}</button>
    </div>
  </div>
</div>
{/if}

<style>
  .wn{margin:0 0 6px; font-size:14px; font-weight:600}
  .notes{max-height:220px; overflow:auto; display:flex; flex-direction:column; gap:2px; font-size:14px}
  .notes b{margin-top:6px; font-size:13px; color:var(--muted); font-weight:600}
  .notes p{margin:0}
  .more{color:var(--muted); font-size:13px; margin:6px 0 0}
</style>
