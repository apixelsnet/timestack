<script lang="ts">
  // A new copy of a space in another calendar (docs/features/24-live-sync.md, 25-busy-holds-and-export.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { backend } from '../../lib/backend';
  import { app, settingsChanged, spaceName, toast } from '../../lib/state.svelte';
  import { tr } from '../../lib/i18n.svelte';

  let err = $state('');
  const close = () => { app.dialog = null; };
  const copyAccounts = $derived(app.accounts.filter((a) => a.kind === 'google' || a.kind === 'microsoft' || a.kind === 'caldav'));
  let copyKind = $state<'live' | 'busy'>('live');
  let copySpace = $state(app.spaces[0]?.id ?? '');
  let copyTarget = $state('');
  let copyBusy = $state(false);
  const copyTargets = $derived.by((): [string, string][] => {
    const out: [string, string][] = [];
    for (const a of copyAccounts) {
      if (copyKind === 'live' && a.kind !== 'caldav') out.push([`new:${a.id}`, tr('New “{calendar}” at {account} ({user})', { calendar: `TimeStack · ${spaceName(copySpace)}`, account: a.name, user: a.user })]);
      for (const c of app.calendars.filter((c) => c.id.startsWith(a.id + ':') && !c.readOnly)) out.push([`cal:${a.id}:${c.remote}`, `${c.name} (${a.name})`]);
    }
    return out;
  });
  $effect(() => { if (!copyTargets.some(([v]) => v === copyTarget)) copyTarget = copyTargets[0]?.[0] ?? ''; });
  async function startCopy() {
    if (!copyTarget) return;
    copyBusy = true; err = '';
    try {
      let account: string, calendar: string, name: string;
      if (copyTarget.startsWith('new:')) {
        account = copyTarget.slice(4);
        name = `TimeStack · ${spaceName(copySpace)}`;
        calendar = await backend.mirrorCalendar(account, name);
      } else {
        const rest = copyTarget.slice(4), i = rest.indexOf(':');
        account = rest.slice(0, i); calendar = rest.slice(i + 1);
        name = app.calendars.find((c) => c.remote === calendar)?.name ?? tr('Calendar');
      }
      app.settings.mirrors = [...app.settings.mirrors, { id: `${Date.now().toString(36)}`, kind: copyKind, space: copySpace, account, calendar, name }];
      settingsChanged();
      await new Promise((r) => setTimeout(r, 300));
      const problems = await backend.mirrorNow();
      toast(problems.length ? problems.join(' ') : copyKind === 'live' ? tr('{space} is copied to {calendar}.', { space: spaceName(copySpace), calendar: name }) : tr('{space} shows as busy in {calendar}.', { space: spaceName(copySpace), calendar: name }));
          close();
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('The copy could not be started.'); } finally { copyBusy = false; }
  }
</script>

<FormDialog title={tr('New copy')} submit={tr('Create copy')} working={tr('Creating…')} busy={copyBusy} ready={!!copyTarget} {err} onsubmit={startCopy} onclose={close}>
  <fieldset class="ffs"><legend>{tr('What to share')}</legend>
    <div class="opts">
      <div class="opt"><label><input type="radio" name="copy-kind" value="live" bind:group={copyKind} /><span>{tr('Event details')}<small>{tr('Live sync: see this space’s events on your phone.')}</small></span></label></div>
      <div class="opt"><label><input type="radio" name="copy-kind" value="busy" bind:group={copyKind} /><span>{tr('Busy times only')}<small>{tr('Busy holds: block the time without sharing details.')}</small></span></label></div>
    </div>
  </fieldset>
  <label class="ff"><span>{tr('From space')}</span><select class="ssel" aria-label={tr('Copy space')} bind:value={copySpace}>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select></label>
  <label class="ff"><span>{tr('To calendar')}</span><select class="ssel" aria-label={tr('Copy target')} bind:value={copyTarget}>{#each copyTargets as [v, l] (v)}<option value={v}>{l}</option>{/each}</select>
    {#if !copyTargets.length}<small>{tr('No calendar here can be used for this. Choose the other option, or add an account.')}</small>{/if}</label>
</FormDialog>
