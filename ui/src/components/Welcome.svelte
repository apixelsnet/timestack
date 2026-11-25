<script lang="ts">
  // First-start setup: spaces, accounts, reminders and startup, backups. Shown once per PC
  // until finished or skipped (settings.welcomed); Settings › General › Run setup again.
  // Feature doc: docs/features/35-first-start-setup.md
  import Icon from './Icon.svelte';
  import { app, settingsChanged, flushSettings, saveSpace, reloadData, toast, fail, saveUi } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import { SCHEDULE_PRESETS, schedulePreset, presetOf } from '../lib/presets';
  import { fmtT } from '../lib/time';
  import type { Space } from '../lib/types';

  type Step = 'start' | 'returning' | 'spaces' | 'accounts' | 'startup' | 'backup' | 'done';
  const STEPS: Step[] = ['spaces', 'accounts', 'startup', 'backup'];
  let step = $state<Step>('start');
  const n = $derived(STEPS.indexOf(step));
  const S = $derived(app.settings);
  const t = (m: number) => fmtT(m, app.settings.h12);
  const changed = () => settingsChanged();

  // ---------------- spaces
  type Draft = { keep: boolean; name: string; preset: string; space: Space };
  const draftsOf = (list: Space[]): Draft[] => list.map((s) => ({ keep: true, name: s.name, preset: presetOf(s.schedule), space: s }));
  let drafts = $state<Draft[]>(draftsOf(app.spaces));
  const kept = $derived(drafts.filter((d) => d.keep).length);
  let savingSpaces = $state(false);
  async function saveSpaces() {
    savingSpaces = true;
    try {
      for (const d of drafts) {
        if (!d.keep) { await backend.deleteSpace(d.space.id); continue; }
        const name = d.name.trim() || d.space.name;
        const schedule = d.preset ? schedulePreset(d.preset) : d.space.schedule;
        if (name !== d.space.name || JSON.stringify(schedule) !== JSON.stringify(d.space.schedule)) await saveSpace({ ...d.space, name, schedule });
      }
      if (drafts.some((d) => !d.keep)) { await reloadData(); drafts = draftsOf(app.spaces); }
      step = 'accounts';
    } catch (e) { fail(e); } finally { savingSpaces = false; }
  }

  // ---------------- accounts
  const CHOICES: ['google' | 'microsoft' | 'caldav' | 'imap' | 'ics', string, string][] = [
    ['google', 'Google', 'Gmail and Google Calendar'],
    ['microsoft', 'Microsoft 365 or Outlook.com', 'Outlook mail and calendar'],
    ['caldav', 'iCloud, Fastmail or another CalDAV server', 'Calendars with an app password'],
    ['imap', 'Any other mailbox (IMAP)', 'Fastmail, iCloud Mail, Yahoo, your own server'],
    ['ics', 'A calendar link (.ics)', 'Holidays, sports, school terms'],
  ];
  const KIND: Record<string, string> = { google: 'Google', microsoft: 'Microsoft', caldav: 'CalDAV', imap: 'Mailbox (IMAP)', ics: 'Calendar link' };

  // ---------------- backups
  let bkDir = $state('');
  let bkPw = $state('');
  let bkBusy = $state(false);
  let bkDone = $state('');
  $effect(() => { if (step === 'backup' && !bkDir) void backend.backupStatus().then((b) => { bkDir = app.settings.backupDir || b.dir; }).catch(() => {}); });
  async function turnOnBackups() {
    if (bkPw.length < 8) { fail('Choose a backup password of at least 8 characters.'); return; }
    bkBusy = true;
    try {
      app.settings.backupDir = bkDir.trim();
      app.settings.backupAuto = true;
      changed(); flushSettings();
      await backend.backupPassword(bkPw);
      bkPw = '';
      const p = await backend.backupNow();
      bkDone = `Backups are on. The first one is ${p.split(/[\\/]/).pop()}.`;
    } catch (e) { fail(e); } finally { bkBusy = false; }
  }

  // ---------------- another PC
  let cUrl = $state('');
  let cEmail = $state('');
  let cPw = $state('');
  let cBusy = $state(false);
  async function signIn() {
    cBusy = true;
    try {
      await backend.cloudSignIn(cUrl.trim(), cEmail.trim(), cPw, false);
      cPw = '';
      await reloadData();
      drafts = draftsOf(app.spaces);
      toast('Signed in. Your spaces, tasks and settings are here.');
      step = 'accounts';
    } catch (e) { fail(e); } finally { cBusy = false; }
  }
  function restoreBackup() {
    finish(false);
    app.nav = 'settings'; app.section = 'backup'; saveUi();
    toast('Choose the folder with your backups, then Restore… next to the one you want.');
  }

  function finish(toToday = true) {
    app.settings.welcomed = true;
    changed(); flushSettings();
    if (toToday) app.nav = 'today';
  }
</script>

<div class="scrim welcome-scrim" role="presentation">
  <div class="modal welcome" role="dialog" aria-modal="true" aria-labelledby="wT">
    {#if n >= 0}
      <div class="wsteps" aria-label="Step {n + 1} of {STEPS.length}">
        {#each STEPS as s, i (s)}<span class="wdot" class:on={i <= n}></span>{/each}
        <small>Step {n + 1} of {STEPS.length}</small>
      </div>
    {/if}

    {#if step === 'start'}
      <div class="whero">
        <div class="wlogo"><Icon name="layers" size={28} /></div>
        <h2 id="wT">Welcome to TimeStack</h2>
        <p>All your calendars and mail in one place, sorted into spaces such as Life and Work. Setting up takes about two minutes, and you can change everything later in Settings.</p>
      </div>
      <div class="modal-f wfoot">
        <button class="btn ghost" onclick={() => finish()}>Skip setup</button>
        <span class="grow"></span>
        <button class="btn" onclick={() => (step = 'returning')}>I already use TimeStack</button>
        <button class="btn primary" onclick={() => (step = 'spaces')}>Set up TimeStack</button>
      </div>

    {:else if step === 'returning'}
      <div class="modal-h"><div><h3 id="wT">Bring your things from another PC</h3><p>Calendars and mail come back from their accounts. Your spaces, tasks, habits and settings come from your sync server or a backup.</p></div></div>
      <div class="modal-b">
        <div class="wcard">
          <b>Sign in to your sync server</b>
          <span>If you use a TimeStack account on your own server.</span>
          <div class="form">
            <label for="w-url">Sync server</label><input id="w-url" class="sinput" placeholder="https://sync.example.com" bind:value={cUrl} />
            <label for="w-email">Email</label><input id="w-email" class="sinput" type="email" autocomplete="username" bind:value={cEmail} />
            <label for="w-pw">Password</label><input id="w-pw" class="sinput" type="password" autocomplete="current-password" bind:value={cPw} />
          </div>
          <div><button class="btn primary" disabled={cBusy || !cUrl.trim() || !cEmail.trim() || !cPw} onclick={signIn}>{cBusy ? 'Signing in…' : 'Sign in'}</button></div>
        </div>
        <div class="wcard">
          <b>Restore a backup</b>
          <span>If you made backups under Settings › Backup and restore. You need the backup password.</span>
          <div><button class="btn" onclick={restoreBackup}>Restore a backup</button></div>
        </div>
      </div>
      <div class="modal-f"><button class="btn ghost" onclick={() => (step = 'start')}>Back</button><span class="grow"></span><button class="btn" onclick={() => (step = 'spaces')}>Set up as new instead</button></div>

    {:else if step === 'spaces'}
      <div class="modal-h"><div><h3 id="wT">Your spaces</h3><p>A space is one part of your life. Each calendar and mailbox belongs to one, so switching space shows only what belongs there. Keep the ones you need, rename them, and say when you are usually in each.</p></div></div>
      <div class="modal-b">
        <div class="wlist">
          {#each drafts as d (d.space.id)}
            <div class="wspace" class:off={!d.keep}>
              <input type="checkbox" bind:checked={d.keep} aria-label="Keep {d.space.name}" />
              <span class="dot" style="--c:{d.space.color}"></span>
              <input class="sinput" maxlength="24" bind:value={d.name} disabled={!d.keep} aria-label="Name of {d.space.name}" />
              <select class="ssel" bind:value={d.preset} disabled={!d.keep} aria-label="Active hours for {d.space.name}">
                {#if !presetOf(d.space.schedule)}<option value="">Your own hours</option>{/if}
                {#each SCHEDULE_PRESETS as [k, l] (k)}<option value={k}>{l}</option>{/each}
              </select>
            </div>
          {/each}
        </div>
        <div class="srow"><div class="tx"><b>Switch spaces on a schedule</b><span>At the start of a space’s active hours, TimeStack switches to it.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.autoSwitch} onchange={changed} aria-label="Switch spaces on a schedule" /></div></div>
        {#if !kept}<p class="err-text" style="margin:0">Keep at least one space.</p>{/if}
        <p class="whint">More spaces, colors and weekly goals: Settings › Spaces.</p>
      </div>
      <div class="modal-f"><button class="btn ghost" onclick={() => (step = 'start')}>Back</button><span class="grow"></span><button class="btn primary" disabled={!kept || savingSpaces} onclick={saveSpaces}>{savingSpaces ? 'Saving…' : 'Next'}</button></div>

    {:else if step === 'accounts'}
      <div class="modal-h"><div><h3 id="wT">Calendars and mail</h3><p>Connect the accounts you use. Sign-in opens in your browser; passwords and tokens are kept in Windows Credential Manager. You can add more later in Settings › Accounts.</p></div></div>
      <div class="modal-b">
        <div class="wchoices">
          {#each CHOICES as [k, l, sub] (k)}
            <button type="button" class="wchoice" onclick={() => (app.dialog = { kind: 'account', pick: k })}><b>{l}</b><span>{sub}</span></button>
          {/each}
        </div>
        <div class="wconnected" aria-live="polite">
          <h5>Connected</h5>
          {#each app.accounts as a (a.id)}
            <div class="wacct"><Icon name="check" size={14} /><b>{a.name}</b><span>{KIND[a.kind] ?? a.kind}{a.user ? ' · ' + a.user : ''}</span></div>
          {:else}
            <span class="whint">No accounts yet. TimeStack works without one: events and tasks you add stay on this PC.</span>
          {/each}
        </div>
      </div>
      <div class="modal-f"><button class="btn ghost" onclick={() => (step = 'spaces')}>Back</button><span class="grow"></span><button class="btn primary" onclick={() => (step = 'startup')}>{app.accounts.length ? 'Next' : 'Skip for now'}</button></div>

    {:else if step === 'startup'}
      <div class="modal-h"><div><h3 id="wT">Reminders and startup</h3><p>TimeStack runs in the tray, so reminders arrive even when the window is closed.</p></div></div>
      <div class="modal-b wrows">
        <div class="srow"><div class="tx"><b>Start with Windows</b><span>Reminders arrive from the moment you sign in.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.autostart} onchange={changed} aria-label="Start with Windows" /></div></div>
        {#if S.autostart}<div class="srow"><div class="tx"><b>When Windows starts</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.startMode} onchange={changed} aria-label="When Windows starts"><option value="tray">Start quietly in the tray</option><option value="open">Open the window</option></select></div></div>{/if}
        <div class="srow"><div class="tx"><b>Event reminders</b><span>A notification before each event, with Snooze and, for calls, Join.</span></div><div class="ctl">{#if S.remind}<select class="ssel" bind:value={app.settings.lead} onchange={changed} aria-label="Reminder time">{#each [[0, 'At the start'], [5, '5 minutes before'], [10, '10 minutes before'], [15, '15 minutes before'], [30, '30 minutes before']] as [v, l] (v)}<option value={v}>{l}</option>{/each}</select>{/if}<input type="checkbox" class="switch" role="switch" bind:checked={app.settings.remind} onchange={changed} aria-label="Event reminders" /></div></div>
        <div class="srow"><div class="tx"><b>Morning digest</b><span>Today across every space, as one notification.</span></div><div class="ctl">{#if S.digest}<select class="ssel" bind:value={app.settings.digestAt} onchange={changed} aria-label="Digest time">{#each ['06:30', '07:00', '07:30', '08:00', '08:30'] as v (v)}<option value={v}>{v}</option>{/each}</select>{/if}<input type="checkbox" class="switch" role="switch" bind:checked={app.settings.digest} onchange={changed} aria-label="Morning digest" /></div></div>
        <div class="srow"><div class="tx"><b>Quiet hours</b><span>{S.quiet ? `No notifications from ${t(S.quietFrom * 60)} to ${t(S.quietTo * 60)}. Change the hours in Settings › Notifications.` : 'Notifications at any hour.'}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.quiet} onchange={changed} aria-label="Quiet hours" /></div></div>
      </div>
      <div class="modal-f"><button class="btn ghost" onclick={() => (step = 'accounts')}>Back</button><span class="grow"></span><button class="btn primary" onclick={() => (step = 'backup')}>Next</button></div>

    {:else if step === 'backup'}
      <div class="modal-h"><div><h3 id="wT">Keep your things safe</h3><p>Calendars and mail are kept by their accounts. Backups keep the rest: your settings, spaces, habits, countdowns and the events kept only on this PC. They are encrypted with a password you choose.</p></div></div>
      <div class="modal-b">
        {#if bkDone}
          <div class="wacct"><Icon name="check" size={14} /><b>{bkDone}</b></div>
        {:else}
          <div class="form">
            <label for="w-bkdir">Backup folder</label><input id="w-bkdir" class="sinput" bind:value={bkDir} />
            <span></span><small class="whint">Best on a USB drive, a OneDrive or Dropbox folder, or a shared folder on your home server.</small>
            <label for="w-bkpw">Backup password</label><input id="w-bkpw" class="sinput" type="password" autocomplete="new-password" bind:value={bkPw} />
            <span></span><small class="whint">At least 8 characters. Write it down somewhere safe: without it, nobody can open a backup, including you.</small>
          </div>
        {/if}
      </div>
      <div class="modal-f"><button class="btn ghost" onclick={() => (step = 'startup')}>Back</button><span class="grow"></span>
        {#if bkDone}<button class="btn primary" onclick={() => (step = 'done')}>Next</button>
        {:else}<button class="btn" onclick={() => (step = 'done')}>Not now</button><button class="btn primary" disabled={bkBusy || !bkDir.trim() || !bkPw} onclick={turnOnBackups}>{bkBusy ? 'Backing up…' : 'Turn on backups'}</button>{/if}
      </div>

    {:else}
      <div class="whero">
        <div class="wlogo"><Icon name="check" size={28} /></div>
        <h2 id="wT">You are ready</h2>
        <p>A few things worth knowing:</p>
      </div>
      <div class="modal-b">
        <div class="wtips">
          <div><span class="kbd">{S.keys.quick}</span><span>Add an event or task in plain words, such as “Lunch with Sam fri 12:30”. From any app: <span class="kbd">{S.keys.global}</span></span></div>
          <div><span class="kbd">{S.keys.palette}</span><span>Find anything: events, tasks, settings and actions.</span></div>
          <div><Icon name="info" size={16} /><span>Closing the window keeps TimeStack in the tray. Right-click its icon for Quit TimeStack.</span></div>
          <div><Icon name="gear" size={16} /><span>Everything you chose here is in Settings, which can also run this setup again.</span></div>
        </div>
      </div>
      <div class="modal-f"><span class="grow"></span><button class="btn primary" onclick={() => finish()}>Start using TimeStack</button></div>
    {/if}
  </div>
</div>

<style>
  .welcome-scrim{place-items:center; padding:16px}
  .welcome{width:min(640px,100%); max-height:min(92dvh,760px)}
  .wsteps{display:flex; align-items:center; gap:6px; padding:16px 20px 0}
  .wsteps small{margin-left:8px; color:var(--muted); font-size:12px}
  .wdot{width:24px; height:4px; border-radius:2px; background:var(--line-strong)}
  .wdot.on{background:var(--accent)}
  .whero{padding:32px 28px 8px; display:flex; flex-direction:column; align-items:center; text-align:center; gap:8px}
  .whero h2{margin:8px 0 0; font-family:var(--font-display); font-size:28px; font-weight:600; letter-spacing:-.4px}
  .whero p{margin:0; color:var(--muted); max-width:52ch}
  .wlogo{width:56px; height:56px; border-radius:8px; display:grid; place-items:center; background:var(--accent); color:var(--on-accent)}
  .wfoot{flex-wrap:wrap; padding-top:24px}
  .wlist{display:flex; flex-direction:column; gap:8px}
  .wspace{display:grid; grid-template-columns:auto auto minmax(0,1fr) minmax(0,1.1fr); gap:10px; align-items:center; padding:10px 12px; border:1px solid var(--line); border-radius:4px}
  .wspace.off{opacity:.6}
  .wspace .sinput,.wspace .ssel{width:100%}
  .wchoices{display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:8px}
  .wchoice{display:flex; flex-direction:column; gap:2px; align-items:flex-start; text-align:left; padding:12px 14px; border:1px solid var(--line-strong); border-radius:4px; background:var(--surface)}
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
  @media (max-width:560px){ .wchoices{grid-template-columns:minmax(0,1fr)} .wspace{grid-template-columns:auto auto minmax(0,1fr)} .wspace .ssel{grid-column:1 / -1} }
</style>
