<script lang="ts">
  // First-start setup: spaces, accounts, reminders and startup, backups. Shown once per PC
  // until finished or skipped (settings.welcomed); Settings › General › Run setup again.
  // Feature doc: docs/features/35-first-start-setup.md
  import Icon from './Icon.svelte';
  import NewPassword from './NewPassword.svelte';
  import SpaceEditor from './SpaceEditor.svelte';
  import Help from './Help.svelte';
  import { HELP } from '../lib/help';
  import { app, settingsChanged, flushSettings, settingsSaved, reloadData, toast, fail, saveUi } from '../lib/state.svelte';
  import { scrim, dialog } from '../lib/motion';
  import { backend } from '../lib/backend';
  import { fmtT } from '../lib/time';
  import { LEADS, DIGESTS, remindValue, setRemind, digestValue, setDigest } from '../lib/notify';
  import { tr, trn, msg } from '../lib/i18n.svelte';

  type Step = 'start' | 'returning' | 'spaces' | 'accounts' | 'startup' | 'backup' | 'done';
  const STEPS: Step[] = ['spaces', 'accounts', 'startup', 'backup'];
  let step = $state<Step>('start');
  const n = $derived(STEPS.indexOf(step));
  const S = $derived(app.settings);
  const t = (m: number) => fmtT(m, app.settings.h12);
  const changed = () => settingsChanged();

  // ---------------- accounts
  const CHOICES: ['google' | 'microsoft' | 'caldav' | 'imap' | 'ics', string, string][] = [
    ['google', 'Google', msg('Gmail and Google Calendar')],
    ['microsoft', msg('Microsoft 365 or Outlook.com'), msg('Outlook mail and calendar')],
    ['caldav', msg('iCloud, Fastmail or another CalDAV server'), msg('Calendars with an app password')],
    ['imap', msg('Any other mailbox (IMAP)'), msg('Fastmail, Gmail, iCloud Mail, Yahoo, your own server')],
    ['ics', msg('A calendar link (.ics)'), msg('Holidays, sports, school terms')],
  ];
  const KIND: Record<string, string> = { google: 'Google', microsoft: 'Microsoft', caldav: 'CalDAV', imap: msg('Mailbox (IMAP)'), ics: msg('Calendar link') };

  // ---------------- backups
  let bkDir = $state('');
  let bkPw = $state('');
  let bkOk = $state(false);
  let bkBusy = $state(false);
  let bkDone = $state('');
  $effect(() => { if (step === 'backup' && !bkDir) void backend.backupStatus().then((b) => { bkDir = app.settings.backupDir || b.dir; }).catch(() => {}); });
  async function turnOnBackups() {
    if (!bkOk) return;
    bkBusy = true;
    try {
      app.settings.backupDir = bkDir.trim();
      app.settings.backupAuto = true;
      changed(); flushSettings();
      await backend.backupPassword(bkPw);
      bkPw = '';
      const p = await backend.backupNow();
      bkDone = tr('Backups are on. The first one is {file}.', { file: p.split(/[\\/]/).pop() ?? '' });
    } catch (e) { fail(e); } finally { bkBusy = false; }
  }

  // ---------------- another PC: a settings file, then accounts again
  let imported = $state('');
  async function importSettings(e: Event) {
    const input = e.target as HTMLInputElement;
    const f = input.files?.[0];
    input.value = '';
    if (!f) return;
    try {
      // A change still waiting to be saved would be written over the imported settings.
      await settingsSaved();
      const r = await backend.importSettings(await f.text());
      await reloadData();
      imported = trn(r.spaces, 'Your settings and {n} space are here.', 'Your settings and {n} spaces are here.');
      toast(`${imported} ${tr('Now sign in to your accounts.')}`);
      step = 'accounts';
    } catch (x) { fail(x); }
  }
  function restoreBackup() {
    finish(false);
    app.nav = 'settings'; app.section = 'backup'; saveUi();
    toast(tr('Choose the folder with your backups, then View backups.'));
  }

  function finish(toToday = true) {
    app.settings.welcomed = true;
    changed(); flushSettings();
    if (toToday) app.nav = 'today';
  }
</script>

<div class="scrim welcome-scrim" role="presentation" in:scrim out:scrim={{ out: true }}>
  <div class="modal welcome" role="dialog" in:dialog aria-modal="true" aria-labelledby="wT">
    {#if n >= 0}
      <div class="wsteps" aria-label="Step {n + 1} of {STEPS.length}">
        {#each STEPS as s, i (s)}<span class="wdot" class:on={i <= n}></span>{/each}
        <small>Step {n + 1} of {STEPS.length}</small>
      </div>
    {/if}

    {#if step === 'start'}
      <div class="whero">
        <div class="wlogo"><Icon name="layers" size={28} /></div>
        <h2 id="wT">{tr('Welcome to TimeStack')}</h2>
        <p>{tr('All your calendars and mail in one place, sorted into spaces such as Life and Work. Setting up takes about two minutes, and you can change everything later in Settings.')}</p>
      </div>
      <div class="modal-f wfoot">
        <button class="btn ghost" onclick={() => finish()}>{tr('Skip setup')}</button>
        <span class="grow"></span>
        <button class="btn" onclick={() => (step = 'returning')}>{tr('I already use TimeStack')}</button>
        <button class="btn primary" onclick={() => (step = 'spaces')}>{tr('Set up TimeStack')}</button>
      </div>

    {:else if step === 'returning'}
      <div class="modal-h"><div><h3 id="wT">{tr('Bring your things from another PC')}</h3><p>{tr('Your calendars and mail come back when you sign in to their accounts again, in the next step. Your settings and spaces come from a settings file; the events, tasks, habits and countdowns kept only in TimeStack come from a backup.')}</p></div></div>
      <div class="modal-b">
        <div class="wcard">
          <b>{tr('Import your settings')}</b>
          <span>{tr('A file from Export settings (Settings › Backup and restore) on your other PC.')}</span>
          <div><label class="btn primary"><Icon name="import" size={14} />{tr('Choose the settings file')}<input type="file" accept=".json,application/json" aria-label={tr('Settings file')} hidden onchange={importSettings} /></label></div>
        </div>
        <div class="wcard">
          <b>{tr('Restore a backup')}</b>
          <span>{tr('If you made backups under Settings › Backup and restore. You need the backup password.')}</span>
          <div><button class="btn" onclick={restoreBackup}>{tr('Restore a backup')}</button></div>
        </div>
      </div>
      <div class="modal-f"><button class="btn ghost" onclick={() => (step = 'start')}>{tr('Back')}</button><span class="grow"></span><button class="btn" onclick={() => (step = 'spaces')}>{tr('Set up as new instead')}</button></div>

    {:else if step === 'spaces'}
      <div class="modal-h"><div><h3 id="wT">{tr('Your spaces')}</h3><p>{tr('A space is one part of your life. Each calendar and mailbox belongs to one, so switching space shows only what belongs there. Add the spaces you need, delete the ones you do not, and give each a name and a color. Drag a space by its handle to change the order.')}</p></div></div>
      <div class="modal-b">
        <SpaceEditor />
        <p class="whint">{tr('All of this stays under Settings › Spaces.')}</p>
      </div>
      <div class="modal-f"><button class="btn ghost" onclick={() => (step = 'start')}>{tr('Back')}</button><span class="grow"></span><button class="btn primary" onclick={() => (step = 'accounts')}>{tr('Next')}</button></div>

    {:else if step === 'accounts'}
      <div class="modal-h"><div><h3 id="wT">{tr('Calendars and mail')}</h3><p>{tr('Connect the accounts you use. Sign-in opens in your browser; passwords and tokens are kept safe on this PC. You can add more later in Settings › Accounts.')}</p></div></div>
      <div class="modal-b">
        <div class="wchoices">
          {#each CHOICES as [k, l, sub] (k)}
            <button type="button" class="wchoice" onclick={() => (app.dialog = { kind: 'account', pick: k })}><b>{tr(l)}</b><span>{tr(sub)}</span></button>
          {/each}
        </div>
        <div class="wconnected" aria-live="polite">
          <h5>{tr('Connected')}</h5>
          {#each app.accounts as a (a.id)}
            <div class="wacct"><Icon name="check" size={14} /><b>{a.name}</b><span>{tr(KIND[a.kind] ?? a.kind)}{a.user ? ' · ' + a.user : ''}</span></div>
          {:else}
            <span class="whint">{tr('No accounts yet. TimeStack works without one: events and tasks you add stay on this PC.')}</span>
          {/each}
        </div>
      </div>
      <div class="modal-f"><button class="btn ghost" onclick={() => (step = 'spaces')}>{tr('Back')}</button><span class="grow"></span><button class="btn primary" onclick={() => (step = 'startup')}>{app.accounts.length ? tr('Next') : tr('Skip for now')}</button></div>

    {:else if step === 'startup'}
      <div class="modal-h"><div><h3 id="wT">{tr('Reminders and startup')}</h3><p>{tr('TimeStack runs in the tray, so reminders arrive even when the window is closed.')}</p></div></div>
      <div class="modal-b wrows">
        <div class="srow"><div class="tx"><b>{tr('Start with Windows')}</b><span>{tr('Reminders arrive from the moment you sign in.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.autostart} onchange={changed} aria-label={tr('Start with Windows')} /></div></div>
        {#if S.autostart}<div class="srow"><div class="tx"><b>{tr('When Windows starts')}</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.startMode} onchange={changed} aria-label={tr('When Windows starts')}><option value="tray">{tr('Start quietly in the tray')}</option><option value="open">{tr('Open the window')}</option></select></div></div>{/if}
        <div class="srow"><div class="tx"><b>{tr('Event reminders')}</b><span>{tr('A notification before each event, with Snooze and, for calls, Join.')}</span></div><div class="ctl"><select class="ssel" value={remindValue(S)} onchange={(e) => { setRemind(app.settings, Number((e.target as HTMLSelectElement).value)); changed(); }} aria-label={tr('Event reminders')}>{#each LEADS as [v, l] (v)}<option value={v}>{tr(l)}</option>{/each}</select></div></div>
        <div class="srow"><div class="tx"><b>{tr('Morning digest')}</b><span>{tr('Today across every space, as one notification.')}</span></div><div class="ctl"><select class="ssel" value={digestValue(S)} onchange={(e) => { setDigest(app.settings, (e.target as HTMLSelectElement).value); changed(); }} aria-label={tr('Morning digest')}>{#each DIGESTS as [v, l] (v)}<option value={v}>{tr(l)}</option>{/each}</select></div></div>
        <div class="srow"><div class="tx"><b>{tr('Do not disturb hours')}</b><span>{S.quiet ? tr('No notifications from {from} to {to}. Change the hours in Settings › Notifications.', { from: t(S.quietFrom * 60), to: t(S.quietTo * 60) }) : tr('Notifications at any hour.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.quiet} onchange={changed} aria-label={tr('Do not disturb hours')} /></div></div>
      </div>
      <div class="modal-f"><button class="btn ghost" onclick={() => (step = 'accounts')}>{tr('Back')}</button><span class="grow"></span><button class="btn primary" onclick={() => (step = 'backup')}>{tr('Next')}</button></div>

    {:else if step === 'backup'}
      <div class="modal-h"><div><h3 id="wT">{tr('Keep your things safe')}</h3><p>{tr('Calendars and mail are kept by their accounts. Backups keep the rest: your settings, spaces, habits, countdowns and the events kept only on this PC. They are encrypted with a password you choose.')}</p></div></div>
      <div class="modal-b">
        {#if bkDone}
          <div class="wacct"><Icon name="check" size={14} /><b>{bkDone}</b></div>
        {:else}
          <div class="form">
            <span class="flabel"><label for="w-bkdir">{tr('Backup folder')}</label><Help about={tr('Backup folder')} text={HELP.backupFolder} /></span><input id="w-bkdir" class="sinput" bind:value={bkDir} />
            <small class="whint">{tr('Best on a USB drive, a OneDrive or Dropbox folder, or a shared folder on your home server.')}</small>
          </div>
          <NewPassword label={tr('Backup password')} repeat={tr('Repeat the password')} help={HELP.backupPassword} bind:value={bkPw} bind:ok={bkOk} />
        {/if}
      </div>
      <div class="modal-f"><button class="btn ghost" onclick={() => (step = 'startup')}>{tr('Back')}</button><span class="grow"></span>
        {#if bkDone}<button class="btn primary" onclick={() => (step = 'done')}>{tr('Next')}</button>
        {:else}<button class="btn" onclick={() => (step = 'done')}>{tr('Not now')}</button><button class="btn primary" disabled={bkBusy || !bkDir.trim() || !bkOk} onclick={turnOnBackups}>{bkBusy ? tr('Backing up…') : tr('Turn on backups')}</button>{/if}
      </div>

    {:else}
      <div class="whero">
        <div class="wlogo"><Icon name="check" size={28} /></div>
        <h2 id="wT">{tr('You are ready')}</h2>
        <p>{tr('A few things worth knowing:')}</p>
      </div>
      <div class="modal-b">
        <div class="wtips">
          <div><span class="kbd">{S.keys.quick}</span><span>{tr('Add an event or task in plain words, such as “Lunch with Sam fri 12:30”. From any app:')} <span class="kbd">{S.keys.global}</span></span></div>
          <div><span class="kbd">{S.keys.palette}</span><span>{tr('Find anything: events, tasks, settings and actions.')}</span></div>
          <div><Icon name="info" size={16} /><span>{tr('Closing the window keeps TimeStack in the tray. Right-click its icon for Quit TimeStack.')}</span></div>
          <div><Icon name="gear" size={16} /><span>{tr('Everything you chose here is in Settings, which can also run this setup again.')}</span></div>
        </div>
      </div>
      <div class="modal-f"><span class="grow"></span><button class="btn primary" onclick={() => finish()}>{tr('Start using TimeStack')}</button></div>
    {/if}
  </div>
</div>

<style>
  .welcome-scrim{place-items:center; padding:16px}
  .welcome{width:min(760px,100%); max-height:min(92dvh,820px)}
  .wsteps{display:flex; align-items:center; gap:6px; padding:16px 20px 0}
  .wsteps small{margin-inline-start:8px; color:var(--muted); font-size:12px}
  .wdot{width:24px; height:4px; border-radius:2px; background:var(--line-strong)}
  .wdot.on{background:var(--accent)}
  .whero{padding:32px 28px 8px; display:flex; flex-direction:column; align-items:center; text-align:center; gap:8px}
  .whero h2{margin:8px 0 0; font-family:var(--font-display); font-size:28px; font-weight:600; letter-spacing:-.4px}
  .whero p{margin:0; color:var(--muted); max-width:52ch}
  .wlogo{width:56px; height:56px; border-radius:8px; display:grid; place-items:center; background:var(--accent); color:var(--on-accent)}
  .wfoot{flex-wrap:wrap; padding-top:24px}
  .wchoices{display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:8px}
  .wchoice{display:flex; flex-direction:column; gap:2px; align-items:flex-start; text-align:start; padding:12px 14px; border:1px solid var(--line-strong); border-radius:4px; background:var(--surface)}
  .wchoice:hover{background:var(--sunken)}
  .wchoice b{font-size:13.5px}
  .wchoice span,.whint{color:var(--muted); font-size:12.5px}
  .whint{margin:0}
  .wconnected{display:flex; flex-direction:column; gap:6px}
  .wconnected h5{margin:0}
  .wacct{display:flex; gap:8px; align-items:center; font-size:13px; color:var(--free)}
  .wacct b{color:var(--fg)}
  .wacct span{color:var(--muted)}
  .wrows{gap:8px}
  .wcard{display:flex; flex-direction:column; gap:10px; padding:14px 16px; border:1px solid var(--line); border-radius:8px}
  .wcard > span{color:var(--muted); font-size:12.5px; margin-top:-6px}
  .wtips{display:flex; flex-direction:column; gap:12px}
  .wtips > div{display:flex; gap:12px; align-items:flex-start; font-size:13px}
  .wtips .kbd{flex:none}
  @media (max-width:560px){ .wchoices{grid-template-columns:minmax(0,1fr)} }
</style>
