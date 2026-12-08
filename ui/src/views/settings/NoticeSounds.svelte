<script lang="ts">
  // The sound of each kind of notification (docs/features/26-reminders.md).
  import { backend } from '../../lib/backend';
  import { NOTICES, soundOf, soundText } from '../../lib/notify';
  import { app, fail, settingsSaved, toast } from '../../lib/state.svelte';
  import type { NoticeKind, OwnSounds } from '../../lib/types';
  import { tr } from '../../lib/i18n.svelte';

  let own = $state<OwnSounds | null>(null);
  // Read again when the window closes, as it may have added or removed a file.
  $effect(() => { if (!app.dialog) void backend.ownSounds().then((o) => (own = o)).catch(fail); });
  const missing = (k: NoticeKind) => soundOf(app.settings, k) === 'own' && own !== null && !own.kept.includes(k);
  async function test(kind: NoticeKind) {
    // The notification plays what is saved.
    try { await settingsSaved(); await backend.testSound(kind); toast(tr('Sent a test notification.')); } catch (e) { fail(e); }
  }
</script>

<p class="sintro">{tr('Tell notifications apart by their sound. Windows plays its own sounds, as its notification and sound settings say.')}</p>
<div class="sgroup">
  {#if !app.settings.sound}<p class="callout">{tr('Notification sounds are off. Turn them on in Notifications to hear these.')}</p>{/if}
  <div class="glist">
    {#each NOTICES as [kind, name] (kind)}
      <div class="srow" class:off={!app.settings.sound}><div class="tx"><b>{name}</b><span>{soundText(app.settings, kind)}</span>{#if missing(kind)}<span class="err-text">{tr('The file is not on this PC. The Windows default plays.')}</span>{/if}</div><div class="ctl">
        <button type="button" class="btn ghost" aria-label={tr('Test: {sound}', { sound: name })} onclick={() => test(kind)}>{tr('Test')}</button>
        <button type="button" class="btn" aria-label={tr('Change: {sound}', { sound: name })} disabled={!own} onclick={() => { if (own) app.dialog = { kind: 'sound', notice: kind, name, can: own.can, kept: own.kept.includes(kind) }; }}>{tr('Change')}</button>
      </div></div>
    {/each}
  </div>
</div>
