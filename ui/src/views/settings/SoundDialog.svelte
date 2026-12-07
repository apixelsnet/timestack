<script lang="ts">
  // The sound of one kind of notification (docs/features/26-reminders.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import Icon from '../../components/Icon.svelte';
  import { backend } from '../../lib/backend';
  import { SOUNDS, soundOf } from '../../lib/notify';
  import { app, settingsChanged, settingsSaved } from '../../lib/state.svelte';
  import { tr } from '../../lib/i18n.svelte';

  const MOST = 4 * 1024 * 1024;
  const d = app.dialog?.kind === 'sound' ? app.dialog : null;
  let choice = $state(d ? soundOf(app.settings, d.notice) : 'default');
  let file = $state<File | null>(null);
  let busy = $state(false);
  let err = $state('');
  const name = $derived(file?.name ?? (d?.kept ? (app.settings.soundNames[d.notice] ?? tr('Your .wav file')) : ''));
  const close = () => { app.dialog = null; };
  function pick(e: Event) {
    const input = e.target as HTMLInputElement, f = input.files?.[0];
    input.value = ''; err = '';
    if (!f) return;
    if (f.size > MOST) { err = tr('The file is larger than 4 MB. Choose a shorter sound.'); return; }
    file = f;
  }
  async function base64(f: File) {
    const bytes = new Uint8Array(await f.arrayBuffer());
    let bin = '';
    for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return btoa(bin);
  }
  async function save() {
    if (!d) return;
    busy = true; err = '';
    try {
      const names = { ...app.settings.soundNames };
      // The file is checked and kept first: when it cannot be used, nothing changes.
      if (choice === 'own' && file) { await backend.keepOwnSound(d.notice, await base64(file)); names[d.notice] = file.name; }
      if (choice !== 'own') delete names[d.notice];
      app.settings.soundNames = names;
      app.settings.sounds = { ...app.settings.sounds, [d.notice]: choice };
      settingsChanged();
      await settingsSaved();
      // Once nothing uses the copy, it goes.
      if (choice !== 'own' && d.kept) await backend.keepOwnSound(d.notice, null);
      close();
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('The sound could not be saved.'); file = null; } finally { busy = false; }
  }
</script>

<FormDialog title={tr('Change sound')} intro={d?.name ?? ''} submit={tr('Save changes')} working={tr('Saving…')} {busy} ready={choice !== 'own' || !!name} {err} onsubmit={save} onclose={close}>
  <fieldset class="ffs"><legend>{tr('Sound')}</legend>
    <div class="opts">
      {#each SOUNDS as [v, l, about] (v)}
        {@const mine = v === 'own'}
        <div class="opt"><label><input type="radio" name="notice-sound" value={v} bind:group={choice} disabled={mine && !d?.can} /><span>{l}{#if mine && !d?.can}<small>{tr('Needs Windows 11, version 24H2 or later.')}</small>{:else if mine && name}<small class="name">{name}</small>{:else if about}<small>{about}</small>{/if}</span></label>
          {#if mine && choice === 'own' && d?.can}<label class="btn file"><Icon name="import" size={14} />{tr('Choose a file')}<input type="file" class="sr" accept=".wav,audio/wav" onchange={pick} /></label>{/if}</div>
      {/each}
    </div>
    {#if choice === 'own'}<small>{tr('A .wav file of up to 10 seconds and 4 MB. TimeStack keeps a copy on this PC. It does not play while Do Not Disturb is on in Windows or an app is full screen. The sound switch for TimeStack in Windows Settings does not change it.')}</small>{/if}
  </fieldset>
</FormDialog>

<style>
  small{color:var(--muted); font-size:12px}
  .name{overflow-wrap:anywhere}
  .opt .file{flex:none; min-height:32px; gap:8px; position:relative; cursor:pointer}
  .file:focus-within{outline:2px solid var(--fg); outline-offset:1px}
</style>
