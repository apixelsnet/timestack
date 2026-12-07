<script lang="ts">
  // What's new in this version: a few highlights, each with Show me. It opens once after an update
  // and from Settings › About. Feature doc: docs/features/30-packaging-and-updates.md
  import { app, settingsChanged } from '../lib/state.svelte';
  import { keepFocus } from '../lib/focus';
  import { scrim, dialog } from '../lib/motion';
  import { highlightsOf, minorOf, type Highlight } from '../lib/whatsnew';
  import { backend } from '../lib/backend';
  import { tr } from '../lib/i18n.svelte';

  const news = highlightsOf(app.version);
  // Shown once: opening it counts.
  app.settings.whatsNewSeen = minorOf(app.version);
  settingsChanged();
  const close = () => { app.dialog = null; };
  function show(h: Highlight) { close(); h.show(); }
  const name = (h: Highlight) => tr(h.title).replace(/[.。]$/, '');
</script>

<div class="scrim" role="presentation" in:scrim out:scrim={{ out: true }} onclick={(e) => { if (e.target === e.currentTarget) close(); }}>
  <div class="modal" role="dialog" in:dialog aria-modal="true" {@attach keepFocus} aria-labelledby="wnT" style="width:min(520px,100%)">
    <div class="modal-h"><div><h3 id="wnT">{tr('What’s new in TimeStack {version}', { version: news?.version ?? minorOf(app.version) })}</h3><p>{news ? tr('A few of the changes. The changelog has all of them.') : tr('The changelog has the changes of this version.')}</p></div></div>
    {#if news}
      <ul class="modal-b wnlist">
        {#each news.highlights as h (h.title)}
          <li><div class="tx"><b>{name(h)}</b><span>{tr(h.text)}</span></div><button class="btn sm" onclick={() => show(h)} aria-label={tr('Show me: {title}', { title: name(h) })}>{tr('Show me')}</button></li>
        {/each}
      </ul>
    {/if}
    <div class="modal-f"><button type="button" class="linkbtn" onclick={() => backend.openUrl('https://github.com/apixelsnet/timestack/blob/main/CHANGELOG.md').catch(() => {})}>{tr('See the full changelog')}</button><span class="grow"></span><button class="btn primary" onclick={close}>{tr('Close')}</button></div>
  </div>
</div>

<style>
  .wnlist{list-style:none; margin:0; display:flex; flex-direction:column}
  .wnlist li{display:flex; gap:12px; align-items:center; padding:10px 0; border-top:1px solid var(--line)}
  .wnlist li:first-child{border-top:0}
  .tx{flex:1; min-width:0; display:flex; flex-direction:column; gap:2px}
  .tx b{font-size:14px; font-weight:600}
  .tx span{font-size:12.5px; color:var(--muted)}
</style>
