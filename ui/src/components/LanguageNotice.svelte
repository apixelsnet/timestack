<script lang="ts">
  // Shown once, the first time the window opens in a translated language: AI translated it, English
  // (United States) is the original, and how to report a mistake. Nothing is sent from the app.
  // Feature doc: docs/features/13-accessibility-and-language.md
  import { app, settingsChanged } from '../lib/state.svelte';
  import { keepFocus } from '../lib/focus';
  import { scrim, dialog } from '../lib/motion';
  import { backend } from '../lib/backend';
  import { tr, i18n, languageOf, NOTICE, reportUrl } from '../lib/i18n.svelte';

  const lang = languageOf(i18n.lang);
  app.settings.langNoticeSeen = [...app.settings.langNoticeSeen.filter((l) => l !== lang.id), lang.id];
  settingsChanged();
  const close = () => { app.dialog = null; };
</script>

<div class="scrim" role="presentation" in:scrim out:scrim={{ out: true }} onclick={(e) => { if (e.target === e.currentTarget) close(); }}>
  <div class="modal" role="dialog" in:dialog aria-modal="true" {@attach keepFocus} aria-labelledby="lnT" style="width:min(480px,100%)">
    <div class="modal-h"><div><h3 id="lnT">{tr('TimeStack in {language}', { language: lang.name })}</h3></div></div>
    <div class="modal-b lnb">
      <p>{tr(NOTICE)}</p>
      <p class="en" lang="en-US" dir="ltr">{NOTICE}</p>
    </div>
    <div class="modal-f"><button type="button" class="linkbtn" onclick={() => backend.openUrl(reportUrl('First start')).catch(() => {})}>{tr('Report a translation problem')}</button><span class="grow"></span><button class="btn primary" onclick={close}>{tr('OK')}</button></div>
  </div>
</div>

<style>
  .lnb p{margin:0 0 8px}
  .lnb .en{color:var(--muted); font-size:12.5px}
</style>
