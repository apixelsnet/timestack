<script lang="ts">
  // The app lock's screen: nothing else is drawn or read while it shows. The
  // app itself refuses every other command until Windows Hello confirms the
  // person at the PC; then the page reloads.
  // Feature doc: docs/features/36-app-lock.md
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import { backend } from '../lib/backend';
  import { tr } from '../lib/i18n.svelte';

  let busy = $state(false);
  let msg = $state('');
  async function unlock() {
    busy = true; msg = '';
    try {
      if (await backend.unlock()) location.reload();
      else msg = tr('Windows Hello did not confirm it is you. Try again.');
    } catch (e) {
      msg = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('Unlocking did not work.');
    } finally { busy = false; }
  }
  // Ask at once when the window is in front (in the app; the sample waits for a click).
  onMount(() => { if (backend.kind !== 'sample' && document.hasFocus()) void unlock(); });
</script>

<main class="lockscreen" aria-labelledby="lockT">
  <div class="lockcard">
    <div class="locklogo"><Icon name="lock" size={28} /></div>
    <h1 id="lockT">{tr('TimeStack is locked')}</h1>
    <p>{tr('Unlock with your Windows PIN, fingerprint or face.')}</p>
    <button class="btn primary" disabled={busy} onclick={unlock}>{busy ? tr('Waiting for Windows Hello…') : tr('Unlock')}</button>
    <p class="err-text" role="alert">{msg}</p>
  </div>
</main>

<style>
  .lockscreen{position:fixed; inset:0; display:grid; place-items:center; background:var(--bg); color:var(--fg)}
  .lockcard{display:flex; flex-direction:column; align-items:center; gap:10px; text-align:center; padding:32px}
  .lockcard h1{margin:8px 0 0; font-family:var(--font-display); font-size:28px; font-weight:600; letter-spacing:-.4px}
  .lockcard p{margin:0; color:var(--muted)}
  .lockcard .btn{margin-top:12px; min-width:160px; justify-content:center}
  .locklogo{width:56px; height:56px; border-radius:8px; display:grid; place-items:center; background:var(--accent); color:var(--on-accent)}
  .err-text{min-height:1.4em}
</style>
