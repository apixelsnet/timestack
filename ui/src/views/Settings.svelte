<script lang="ts">
  import MailTemplates from '../components/MailTemplates.svelte';
  import SigProfiles from '../components/SigProfiles.svelte';
  import EncryptionKeys from '../components/EncryptionKeys.svelte';
  import Icon from '../components/Icon.svelte';
  import SpaceEditor from '../components/SpaceEditor.svelte';
  import Help from '../components/Help.svelte';
  import Companion from '../components/Companion.svelte';
  import Status from '../components/Status.svelte';
  import { KINDS } from '../lib/companion';
  import { aiSig, aiConn, accountTone, backupTone, attention } from '../lib/health';
  import { HELP } from '../lib/help';
  import { app, emails, fileSize as mb, loadOlder, mailAccounts, OFFLINE, settingsChanged, settingsSaved, toast, fail, saveUi, reloadData, spaceName, loadMail, companionStage, companionColor } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import { resetSample } from '../lib/backend/sample';
  import { applyLook } from '../lib/look';
  import { SECTION_GROUPS, SECTION_NAME, SET_INDEX, PROVIDERS, PALETTE, REPO, SUPPORT } from '../lib/settings-index';
  import { fmtT, nowMinutes } from '../lib/time';
  import { LEADS, DIGESTS, remindValue, setRemind, digestValue, setDigest } from '../lib/notify';
  import { comboOf, isModifier } from '../lib/keys';
  import { KEY_DEFAULTS, defaultSettings, type BackupStatus, type OlderStatus, type TbProfile, type Keys, type Tone } from '../lib/types';

  // Feature docs: 03-window-shell, 09-spaces, 12-command-palette, 13-accessibility-and-language, 31-ai, 30-packaging-and-updates
  const S = $derived(app.settings);
  const t = (m: number) => fmtT(m, app.settings.h12);
  const changed = () => settingsChanged();
  const go = (sec: string) => { app.section = sec; app.setq = ''; saveUi(); };
  const hits = $derived(app.setq.trim() ? SET_INDEX.filter(([l]) => l.toLowerCase().includes(app.setq.trim().toLowerCase())) : []);

  // ---------------- app lock (docs/features/36-app-lock.md)
  let lockAvailable = $state(false);
  let lockBusy = $state(false);
  $effect(() => { if (app.section === 'privacy') void backend.lockStatus().then((l) => (lockAvailable = l.available)).catch(() => {}); });
  async function setLock(on: boolean, box: HTMLInputElement) {
    if (!on) { app.settings.appLock = false; changed(); void settingsSaved(); return; }
    lockBusy = true;
    try {
      // Confirm with Windows Hello first, so the lock is known to open again.
      if (await backend.lockVerify()) { app.settings.appLock = true; changed(); await settingsSaved(); toast('App lock is on.'); }
      else { box.checked = false; toast('Windows Hello did not confirm it is you; the lock stays off.'); }
    } catch (e) { box.checked = false; fail(e); } finally { lockBusy = false; }
  }

  // ---------------- keyboard (docs/features/12-command-palette.md)
  const KEY_ROWS: [keyof Keys, string, string][] = [
    ['palette', 'Command palette', 'Search everything or run a command.'],
    ['quick', 'Quick add', 'Add an event or task in plain words, inside TimeStack.'],
    ['global', 'Quick add from any app', 'Works while another app is in front, as long as TimeStack runs in the tray.'],
  ];
  const FIXED: [string, string][] = [['Esc', 'Close a dialog or the details pane'], ['0 to 9', 'Switch space (0 is All)'], ['↑ ↓ and Enter', 'Move and run in the command palette']];
  let rec = $state<keyof Keys | null>(null);
  let recMsg = $state('');
  function record(k: keyof Keys) {
    rec = k; recMsg = 'Press the new keys. Esc cancels.';
    (window as unknown as { __recording?: boolean }).__recording = true;
    const h = (e: KeyboardEvent) => {
      if (isModifier(e)) return;
      e.preventDefault(); e.stopPropagation();
      const stop = () => { window.removeEventListener('keydown', h, true); (window as unknown as { __recording?: boolean }).__recording = false; rec = null; };
      if (e.key === 'Escape') { recMsg = ''; stop(); return; }
      const c = comboOf(e);
      if (k === 'global' && !(e.ctrlKey || e.altKey)) { recMsg = 'A shortcut for any app needs Ctrl or Alt.'; return; }
      if (/^[0-9]$/.test(c) || c === 'Escape') { recMsg = `${c} is already used by TimeStack.`; return; }
      const other = (Object.keys(app.settings.keys) as (keyof Keys)[]).find((x) => x !== k && app.settings.keys[x] === c);
      if (other) { recMsg = `${c} is already the shortcut for ${KEY_ROWS.find((r) => r[0] === other)?.[1]}.`; return; }
      app.settings.keys[k] = c; recMsg = ''; stop(); changed();
    };
    window.addEventListener('keydown', h, true);
  }

  // ---------------- AI
  const prov = $derived(PROVIDERS.find((p) => p.id === app.settings.aiProvider) ?? PROVIDERS[0]);
  let keyText = $state('');
  // ---------------- settings file (docs/features/29-storage-backup-and-import.md)
  async function exportSettings() {
    try { const p = await backend.exportSettings(); toast(`Saved ${p.split(/[\\/]/).pop()} in Downloads.`); } catch (e) { fail(e); }
  }
  async function importSettings(e: Event) {
    const input = e.target as HTMLInputElement;
    const f = input.files?.[0];
    input.value = '';
    if (!f) return;
    try {
      await settingsSaved();
      const r = await backend.importSettings(await f.text());
      await reloadData();
      toast(`Imported your settings and ${r.spaces} ${r.spaces === 1 ? 'space' : 'spaces'}. Sign in to your accounts under Accounts.`);
    } catch (x) { fail(x); }
  }
  // ---------------- AI (docs/features/31-ai.md)
  let hasKey = $state(false);
  let aiChecking = $state(false);
  // The last check, as long as the provider, address and model are still the ones it checked.
  const conn = $derived(aiConn());
  const aiTone = $derived<[Tone, string]>(aiChecking ? ['wait', 'Checking…'] : conn ? (conn.ok ? ['ok', 'Connected'] : ['bad', 'Not connected']) : ['off', 'Not checked']);
  const aiDetail = $derived(aiChecking ? 'Asking the provider about the model…'
    : conn ? (conn.ok ? `${conn.said} Checked at ${t(new Date(conn.at).getHours() * 60 + new Date(conn.at).getMinutes())}.` : conn.said)
    : app.aiConn ? 'Not checked since the provider, address, model or key changed.' : 'Sends no email or event: it asks the provider about the model.');
  let exePath = $state('timestack.exe');
  $effect(() => { const id = app.settings.aiProvider; void backend.aiHasKey(id).then((h) => (hasKey = h)).catch(() => {}); });
  $effect(() => { if (app.section === 'ai') void backend.programPath().then((p) => (exePath = p)).catch(() => {}); });
  const mcpConfig = $derived(JSON.stringify({ mcpServers: { timestack: { command: exePath, args: ['mcp'] } } }, null, 2));
  async function saveKey() {
    try { await backend.aiKey(app.settings.aiProvider, keyText); hasKey = !!keyText.trim(); app.aiConn = app.aiConn && { ...app.aiConn, sig: '' }; toast(keyText.trim() ? 'The key is saved.' : 'The key is removed.'); keyText = ''; } catch (e) { fail(e); }
  }
  async function aiCheckNow() {
    aiChecking = true;
    const sig = aiSig();
    try {
      await settingsSaved(); // check what is on screen, not a setting still waiting to be saved
      app.aiConn = { sig, ok: true, said: `${await backend.aiCheck()} answers.`, at: Date.now() };
    } catch (e) {
      app.aiConn = { sig, ok: false, said: errText(e), at: Date.now() };
    } finally { aiChecking = false; }
  }
  const errText = (e: unknown) => (typeof e === 'string' ? e : e instanceof Error ? e.message : 'The check did not succeed.');

  // ---------------- about
  let check = $state<'idle' | 'checking' | 'done'>('idle');
  let updateSaid = $state('');
  let updateTone = $state<[Tone, string]>(['off', 'Not checked']);
  async function checkUpdates() {
    check = 'checking';
    try {
      const offer = await backend.updateCheck();
      if (offer) { app.update = offer; updateSaid = `TimeStack ${offer.version} is available.`; updateTone = ['new', 'Update available']; }
      else { updateSaid = `TimeStack ${app.version} is up to date.`; updateTone = ['ok', 'Up to date']; }
    } catch (e) { updateSaid = errText(e); updateTone = ['bad', 'Check failed']; }
    check = 'done';
  }
  async function resetAll() {
    try {
      await backend.resetSettings();
      app.settings = { ...defaultSettings(), welcomed: true };
      settingsChanged();
      if (app.sample) resetSample();
      applyLook();
      toast('Settings are back to how they started.');
    } catch (e) { fail(e); }
  }
  const open = (url: string) => { backend.openLink(url).catch(fail); };
  // Reading view (docs/features/14-mail-accounts-and-reading.md)
  const VIEW_SAID = {
    stacked: 'The emails of a conversation on one page, divided by lines; earlier ones fold to a line. Email text takes the colors of TimeStack, and the sun button shows an email on white.',
    cards: 'Each email on its own card, with its text on white as it was sent.',
    chat: 'Short emails as bubbles, yours on the right. Open as email shows the whole email.',
  };
  // World clocks and the second time zone (docs/features/42-world-clock.md): every zone the system knows.
  const ZONES: string[] = (() => { try { return (Intl as unknown as { supportedValuesOf(k: string): string[] }).supportedValuesOf('timeZone'); } catch { return ['UTC', 'America/New_York', 'America/Los_Angeles', 'Europe/London', 'Europe/Berlin', 'Asia/Manila', 'Asia/Tokyo', 'Australia/Sydney']; } })();
  const zoneName = (z: string) => z.replace(/_/g, ' ').replace('/', ' · ');
  /** The time now in a zone; a zone the system does not know (from an imported settings file) shows a dash. */
  const timeIn = (zone: string) => { try { return new Date().toLocaleTimeString('en-US', { timeZone: zone, hour: 'numeric', minute: '2-digit', hour12: app.settings.h12 }); } catch { return '—'; } };
  let clockZone = $state('Europe/London');
  let clockLabel = $state('');
  function addClock() {
    if (!ZONES.includes(clockZone) && clockZone !== 'UTC') return;
    app.settings.clocks = [...(app.settings.clocks ?? []), { zone: clockZone, label: clockLabel.trim().slice(0, 40) }];
    clockLabel = '';
    changed();
  }
  const RULE_THEN: [string, string][] = [['archive', 'Archive it'], ['read', 'Mark it read'], ['star', 'Star it'], ['mute', 'Mute it'], ['trash', 'Delete it'], ['stack:newsletters', 'Put it in Newsletters'], ['stack:receipts', 'Put it in Receipts'], ['stack:updates', 'Put it in Updates'], ['stack:people', 'Put it in People']];
  let ruleField = $state<'from' | 'subject'>('from');
  let ruleWords = $state('');
  let ruleThen = $state('archive');
  function addRule() {
    if (!ruleWords.trim()) { toast('Type the words to look for.'); return; }
    app.settings.mailRules = [...S.mailRules, { field: ruleField, contains: ruleWords.trim(), then: ruleThen }];
    ruleWords = '';
    changed();
  }
  const trip = $derived(app.items.find((i) => (i.icon === 'travel' || i.tags.includes('travel')) && i.start === null && i.date >= app.today));
  async function setOoo(patch: Partial<typeof app.settings.ooo>) {
    app.settings.ooo = { ...S.ooo, ...patch };
    changed();
    if (!app.accounts.some((a) => a.mail && (a.kind === 'google' || a.kind === 'microsoft'))) return;
    const o = app.settings.ooo;
    const problems = await backend.mailAutoReply(o.on, o.from, o.to, o.msg, []).catch((e) => [String(e)]);
    if (problems.length) toast(problems.join(' '));
  }
  // ---------------- import (docs/features/29-storage-backup-and-import.md)
  const mailboxes = $derived(app.accounts.filter((a) => a.mail));
  let importBox = $state('');
  $effect(() => { if (!mailboxes.some((a) => a.id === importBox)) importBox = mailboxes[0]?.id ?? ''; });
  let tb = $state<TbProfile[] | null>(null);
  $effect(() => { if (app.section === 'import' && tb === null) void backend.thunderbirdScan().then((p) => (tb = p)).catch(() => (tb = [])); });
  const said = ([added, skipped]: [number, number]) => `Imported ${added} ${added === 1 ? 'email' : 'emails'}${skipped ? `; ${skipped} were here already` : ''}.`;
  async function pickMail(e: Event) {
    const input = e.target as HTMLInputElement;
    const files = [...(input.files ?? [])];
    input.value = '';
    try {
      const enc = await Promise.all(files.map(async (f) => {
        const bytes = new Uint8Array(await f.arrayBuffer());
        let bin = '';
        for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
        return [f.name, btoa(bin)] as [string, string];
      }));
      toast(said(await backend.importMail(importBox, enc)));
      await loadMail();
    } catch (err) { fail(err); }
  }
  async function importTb(path: string) {
    try { toast(said(await backend.importMailPath(importBox, path))); await loadMail(); } catch (err) { fail(err); }
  }
  // ---------------- storage and backup (docs/features/29-storage-backup-and-import.md)
  let bk = $state<BackupStatus | null>(null);
  let mailStore = $state<[number, number] | null>(null);
  let pw1 = $state('');
  let pw2 = $state('');
  let restoring = $state('');
  let backingUp = $state(false);
  async function loadBackups() { bk = await backend.backupStatus().catch(() => null); }
  $effect(() => { if (app.section === 'backup') void loadBackups(); if (app.section === 'storage') void backend.mailStorage().then((m) => (mailStore = m)).catch(() => {}); });
  async function savePassword() {
    if (pw1.length < 8) { toast('Use at least 8 characters.'); return; }
    try { await backend.backupPassword(pw1); pw1 = ''; toast('Backup password set.'); await loadBackups(); } catch (e) { fail(e); }
  }
  let backupFailed = $state('');
  const bkTone = $derived<[Tone, string] | null>(backingUp ? ['wait', 'Backing up…'] : backupFailed ? ['bad', 'Failed'] : bk ? backupTone(bk, S.backupAuto, S.backupEvery) : null);
  async function backupNow() {
    backingUp = true;
    try { const p = await backend.backupNow(); backupFailed = ''; toast(`Backed up to ${p.split(/[\\/]/).pop()}.`); await loadBackups(); } catch (e) { backupFailed = errText(e); fail(e); } finally { backingUp = false; }
  }
  async function restore(path: string) {
    try {
      const r = await backend.backupRestore(path, pw2);
      restoring = ''; pw2 = '';
      await reloadData();
      toast(`Restored ${r.items} ${r.items === 1 ? 'event or task' : 'events and tasks'}, ${r.spaces} spaces and ${r.others} habits and countdowns.`);
      await loadBackups();
    } catch (e) { fail(e); }
  }
  // ---------------- older email (docs/features/29-storage-backup-and-import.md)
  /** A longer period is set in the dialog, once its cost was shown; a shorter one at once. */
  function pickOffline(e: Event & { currentTarget: HTMLSelectElement }) {
    const to = e.currentTarget.value, at = (p: string) => OFFLINE.findIndex(([v]) => v === p);
    if (at(to) > at(app.settings.offlineMail) && mailAccounts().length) {
      e.currentTarget.value = app.settings.offlineMail;
      app.dialog = { kind: 'older', period: to };
      return;
    }
    app.settings.offlineMail = to;
    changed();
  }
  function olderText(o: OlderStatus): string {
    if (o.state === 'counting') return 'Counting the email to download…';
    if (o.state === 'downloading') return `Downloading ${o.done.toLocaleString('en-US')} of ${emails(o.total)}…`;
    if (o.state === 'tomorrow') return 'About 1 GB was downloaded today. It goes on tomorrow.';
    if (o.state === 'done') return o.failed ? `Finished. The server did not send ${emails(o.failed)}. Use Download older email to ask again.` : 'Finished.';
    return o.error ? `Waiting: ${o.error} TimeStack tries again in about 5 minutes.` : 'Waiting to start…';
  }
  async function stopOlder(o: OlderStatus) {
    try { await backend.mailOlderStop(o.account); await loadOlder(); toast(`Stopped. The email already downloaded for ${o.name} stays on this PC.`); } catch (e) { fail(e); }
  }
  async function freeSpace() {
    try { const n = await backend.mailFreeSpace(); mailStore = await backend.mailStorage(); toast(n ? `Removed the bodies of ${n.toLocaleString('en-US')} older emails.` : 'Nothing to remove.'); } catch (e) { fail(e); }
  }
  // ---------------- task imports (docs/features/21-tasks.md)
  let importFrom = $state('todoist');
  let importToken = $state('');
  let importSpace = $state(app.spaces[0]?.id ?? '');
  let importing = $state(false);
  async function importNow() {
    importing = true;
    try {
      const todoist = importFrom === 'todoist';
      const r = await backend.importTasks(todoist ? null : importFrom, todoist ? importToken : null, importSpace || null);
      importToken = '';
      await reloadData();
      toast(r.added === 0 && r.skipped === 0 ? 'No open tasks to import.' : `Imported ${r.added} ${r.added === 1 ? 'task' : 'tasks'} into ${spaceName(importSpace)}${r.skipped ? `; ${r.skipped} were here already` : ''}.`);
    } catch (e) { fail(e); } finally { importing = false; }
  }
  // ---------------- copies (docs/features/24-live-sync.md, 25-busy-holds-and-export.md)
  const copyAccounts = $derived(app.accounts.filter((a) => a.kind === 'google' || a.kind === 'microsoft' || a.kind === 'caldav'));
  let copyKind = $state<'live' | 'busy'>('live');
  let copySpace = $state(app.spaces[0]?.id ?? '');
  let copyTarget = $state('');
  let copyBusy = $state(false);
  const copyTargets = $derived.by((): [string, string][] => {
    const out: [string, string][] = [];
    for (const a of copyAccounts) {
      if (copyKind === 'live' && a.kind !== 'caldav') out.push([`new:${a.id}`, `New “TimeStack · ${spaceName(copySpace)}” at ${a.name} (${a.user})`]);
      for (const c of app.calendars.filter((c) => c.id.startsWith(a.id + ':') && !c.readOnly)) out.push([`cal:${a.id}:${c.remote}`, `${c.name} (${a.name})`]);
    }
    return out;
  });
  $effect(() => { if (!copyTargets.some(([v]) => v === copyTarget)) copyTarget = copyTargets[0]?.[0] ?? ''; });
  async function startCopy() {
    if (!copyTarget) return;
    copyBusy = true;
    try {
      let account: string, calendar: string, name: string;
      if (copyTarget.startsWith('new:')) {
        account = copyTarget.slice(4);
        name = `TimeStack · ${spaceName(copySpace)}`;
        calendar = await backend.mirrorCalendar(account, name);
      } else {
        const rest = copyTarget.slice(4), i = rest.indexOf(':');
        account = rest.slice(0, i); calendar = rest.slice(i + 1);
        name = app.calendars.find((c) => c.remote === calendar)?.name ?? 'Calendar';
      }
      app.settings.mirrors = [...S.mirrors, { id: `${Date.now().toString(36)}`, kind: copyKind, space: copySpace, account, calendar, name }];
      changed();
      await new Promise((r) => setTimeout(r, 300));
      const problems = await backend.mirrorNow();
      toast(problems.length ? problems.join(' ') : copyKind === 'live' ? `${spaceName(copySpace)} is copied to ${name}.` : `${spaceName(copySpace)} shows as busy in ${name}.`);
    } catch (e) { fail(e); } finally { copyBusy = false; }
  }
  let syncing = $state(false);
  async function syncAll() {
    syncing = true;
    try {
      const problems = await backend.syncNow();
      await reloadData();
      // An account already syncing (a long first sync) is not read twice; say so rather than "up to date".
      const busy = app.accounts.filter((a) => a.syncing).map((a) => a.name);
      const still = busy.length ? `${busy.join(', ')} ${busy.length === 1 ? 'is' : 'are'} still syncing.` : '';
      toast([...problems, still].filter(Boolean).join(' ') || 'Everything is up to date.');
    } catch (e) { fail(e); } finally { syncing = false; }
  }
  const busyNames = $derived(app.accounts.filter((a) => a.syncing).map((a) => a.name));
  async function removeAccount(id: string, name: string) {
    try { await backend.removeAccount(id); await reloadData(); toast(`Removed ${name} and its calendars.`); } catch (e) { fail(e); }
  }
  const needs = $derived(attention());
  const acctBad = $derived(app.accounts.filter((a) => a.error).length);
  const acctTone = $derived<[Tone, string]>(syncing || busyNames.length ? ['wait', 'Syncing…'] : acctBad ? ['bad', acctBad === app.accounts.length ? 'Not working' : 'Problem'] : app.accounts.some((a) => !a.synced) ? ['wait', 'Not synced yet'] : ['ok', 'All connected']);
  const acctSummary = $derived(syncing ? 'Syncing every account now…' : busyNames.length ? `Syncing ${busyNames.join(', ')}. A first sync of a large mailbox can take a few minutes.` : acctBad ? `${acctBad} of ${app.accounts.length} ${app.accounts.length === 1 ? 'account has' : 'accounts have'} a problem. The reason is under ${acctBad === 1 ? 'its' : 'each'} name below.` : app.accounts.some((a) => !a.synced) ? 'Waiting for the first sync. Sync now starts it.' : `${app.accounts.length} ${app.accounts.length === 1 ? 'account syncs' : 'accounts sync'} without problems.`);
  function ago(ms: number) { const m = Math.round((Date.now() - ms) / 60000); return m < 1 ? 'just now' : m < 60 ? `${m} min ago` : `${Math.round(m / 60)} h ago`; }
</script>

<nav class="snav" aria-label="Settings sections">
  <h2>Settings</h2>
  <div class="ssearch"><Icon name="search" size={14} /><input class="sinput" type="search" placeholder="Find a setting" aria-label="Find a setting" autocomplete="off" bind:value={app.setq} /></div>
  {#if app.setq.trim()}
    {#each hits as [l, sec] (l)}<button type="button" class="sres" onclick={() => go(sec)}><span>{l.split(',')[0]}</span><small>{SECTION_NAME[sec]}</small></button>
    {:else}<div class="sempty">No setting matches “{app.setq}”.</div>{/each}
  {:else}
    {#each SECTION_GROUPS as [g, list] (g)}
      {#if g}<div class="sgh">{g}</div>{:else}<div class="sabout"></div>{/if}
      {#each list as [id, l, icon] (id)}<button type="button" aria-current={app.section === id} onclick={() => go(id)}><Icon name={icon} size={16} />{l}{#if needs[id]}<span class="navmark" title={needs[id]}><Icon name="stBad" size={12} /><span class="sr">: {needs[id]}</span></span>{/if}</button>{/each}
    {/each}
  {/if}
</nav>

<div class="sbody">
  {#if app.section === 'general'}
    <h2>General</h2><p class="sintro">How TimeStack starts, quick add, and the taskbar. Time formats are under <button class="linkbtn" onclick={() => go('lang')}>Language and time</button>.</p>
    <div class="sgroup"><h3>Startup</h3>
      <div class="srow"><div class="tx"><b>Start with Windows</b><span>TimeStack starts when you sign in to Windows, so reminders arrive from the first minute.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.autostart} onchange={changed} aria-label="Start with Windows" /></div></div>
      {#if S.autostart}<div class="srow"><div class="tx"><b>When Windows starts</b><span>The tray takes a few MB and opens the window when you need it.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.startMode} onchange={changed} aria-label="When Windows starts"><option value="tray">Start quietly in the tray</option><option value="open">Open the window</option></select></div></div>{/if}
      <div class="srow"><div class="tx"><b>When you close the window</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.onClose} onchange={changed} aria-label="When you close the window"><option value="tray">Keep running in the tray</option><option value="quit">Quit TimeStack, no reminders</option></select></div></div>
      {#if S.onClose === 'tray'}<div class="srow"><div class="tx"><b>Keep the window ready</b><span>Closing hides the window instead, so it opens instantly. Uses more memory while hidden.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.keepReady} onchange={changed} aria-label="Keep the window ready" /></div></div>{/if}
      <div class="srow"><div class="tx"><b>Open on</b><span>The screen TimeStack shows when it starts.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.startView} onchange={changed} aria-label="Open on"><option value="today">Today</option><option value="calendar">Calendar</option><option value="mail">Mail</option></select></div></div>
    </div>
    <div class="sgroup"><h3>Setup</h3>
      <div class="srow"><div class="tx"><b>Run setup again</b><span>The steps from the first start: spaces, accounts, reminders and backups. Nothing is removed unless you untick a space.</span></div><div class="ctl"><button class="btn" onclick={() => { app.settings.welcomed = false; changed(); }}>Run setup</button></div></div>
    </div>
    <div class="sgroup"><h3>Quick add</h3>
      <div class="srow"><div class="tx"><b>New items go to</b><span>Typing a space, like “gym 7pm #life”, still wins.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.qaSpace} onchange={changed} aria-label="Quick add space"><option value="active">The space you are in</option>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Shortcuts</b><span>Change them under Keyboard.</span></div><div class="ctl"><button class="btn" onclick={() => go('keys')}>Open Keyboard</button></div></div>
    </div>
    <div class="sgroup"><h3>Taskbar and Widgets</h3>
      <div class="srow"><div class="tx"><b>Jump list</b><span>Right-click the TimeStack icon on the taskbar for New event, New email, Today and Start focus.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.jumplist} onchange={changed} aria-label="Jump list" /></div></div>
      <div class="notyet"><Icon name="info" size={14} /><span>A Widgets card (Win+W) needs a packaged (MSIX) TimeStack, and this one is not packaged. The tray icon shows what is next instead.</span></div>
    </div>
  {:else if app.section === 'appearance'}
    <h2>Appearance</h2><p class="sintro">How TimeStack looks. Changes apply right away. Space colors are under <button class="linkbtn" onclick={() => go('spaces')}>Spaces</button>.</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>Theme</b><span>Follow Windows, or always light or dark.</span></div><div class="ctl"><div class="seg" role="group" aria-label="Theme">{#each [['system', 'Windows setting'], ['light', 'Light'], ['dark', 'Dark']] as [v, l] (v)}<button type="button" aria-pressed={S.theme === v} onclick={() => { app.settings.theme = v as typeof S.theme; changed(); }}>{l}</button>{/each}</div></div></div>
      {#if S.theme !== 'light'}<div class="srow"><div class="tx"><b>Black background</b><span>Pure black instead of dark gray when the theme is dark. Saves power on OLED screens.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.black} onchange={changed} aria-label="Black background" /></div></div>{/if}
      <div class="srow"><div class="tx"><b>Accent color</b><span>The main button, the selection, today’s date and the progress ring.</span></div><div class="ctl"><div class="accents"><button type="button" class="def" aria-pressed={!S.accent} onclick={() => { app.settings.accent = ''; changed(); }}>Windows blue</button>{#each PALETTE.filter((c) => c !== '#0F6CBD' && c !== '#7A7574') as c (c)}<button type="button" class="sw" style="background:{c}" aria-label="Accent {c}" aria-pressed={S.accent === c} onclick={() => { app.settings.accent = c; changed(); }}></button>{/each}</div></div></div>
      <div class="srow"><div class="tx"><b>Density</b><span>Compact fits more on screen.</span></div><div class="ctl"><div class="seg" role="group" aria-label="Density">{#each [['comfortable', 'Comfortable'], ['compact', 'Compact']] as [v, l] (v)}<button type="button" aria-pressed={S.density === v} onclick={() => { app.settings.density = v as typeof S.density; changed(); }}>{l}</button>{/each}</div></div></div>
    </div>
  {:else if app.section === 'progress'}
    <!-- docs/features/37-progress.md -->
    <h2>Progress</h2><p class="sintro">Records, milestones, streaks and small moments that show how far you have come. They are worked out on this PC from your own history and never compared with anyone else.</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>Progress features</b><span>{S.progress ? 'Turn off to hide records, milestones, the mosaic, closing the day and the short messages. Streaks then count every missed day.' : 'Off: streaks count every missed day, and records, milestones, the mosaic and closing the day are hidden.'}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.progress} onchange={changed} aria-label="Progress features" /></div></div>
    </div>
    {#if S.progress}
      <div class="sgroup"><h3>Companion</h3>
        <div class="srow"><div class="tx"><b>Companion</b><span>A pixel friend beside the progress ring. It works with you while the focus timer runs, jumps when something is done, and naps until you start the day or after you close it. Sprout grows from a seed to a bloom with your focus hours.</span></div><div class="ctl">{#if S.companion !== 'off'}<Companion kind={S.companion} pose="idle" scale={2} stage={companionStage()} color={companionColor()} />{/if}<select class="ssel" bind:value={app.settings.companion} onchange={changed} aria-label="Companion"><option value="off">Off</option>{#each KINDS as k (k.id)}<option value={k.id}>{k.name}, {k.what}</option>{/each}</select></div></div>
        {#if S.companion !== 'off'}<div class="srow"><div class="tx"><b>Show it</b><span>On Today only, or also beside the focus timer at the top of the window while it runs.</span></div><div class="ctl"><select class="ssel" value={S.companionBar ? 'bar' : 'today'} onchange={(e) => { app.settings.companionBar = (e.target as HTMLSelectElement).value === 'bar'; changed(); }} aria-label="Show the companion"><option value="today">On Today</option><option value="bar">On Today and beside the focus timer</option></select></div></div>{/if}
      </div>
      <div class="sgroup"><h3>Streaks</h3>
        <div class="srow"><div class="tx"><b>Rest days</b><span>Missed days each month that keep a daily streak going; they do not add to it. With rest days on, a weekly habit may also miss one week in four.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.restDays} onchange={changed} aria-label="Rest days"><option value={0}>None, every day counts</option><option value={1}>1 a month</option><option value={2}>2 a month</option><option value={3}>3 a month</option></select></div></div>
      </div>
      <div class="sgroup"><h3>Insights</h3>
        <div class="srow"><div class="tx"><b>Records and milestones</b><span>Your bests and the milestones you earned, on Insights, and a short message when you set a new one.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.records} onchange={changed} aria-label="Records and milestones" /></div></div>
        <div class="srow"><div class="tx"><b>Mosaic</b><span>On Insights, a colored tile for every 25 minutes of focus, every task done and every habit logged.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.mosaic} onchange={changed} aria-label="Mosaic" /></div></div>
      </div>
      <div class="sgroup"><h3>Today</h3>
        <div class="srow"><div class="tx"><b>Close the day</b><span>From this time, Today shows what got done and offers to move open tasks to tomorrow.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.dayClose} onchange={changed} aria-label="Close the day"><option value="">Never</option>{#each Array.from({ length: 13 }, (_, i) => 960 + i * 30) as m (m)}<option value={`${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`}>{t(m)}</option>{/each}</select></div></div>
        <div class="srow"><div class="tx"><b>Celebrations</b><span>A short message when everything for today is done, a habit’s week is met, or the inbox is empty.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.celebrate} onchange={changed} aria-label="Celebrations" /></div></div>
      </div>
    {/if}
  {:else if app.section === 'privacy'}
    <h2>Privacy and security</h2><p class="sintro">How TimeStack keeps what is on this PC to you.</p>
    <div class="sgroup"><h3>App lock</h3>
      <div class="srow"><div class="tx"><b>Lock TimeStack</b><span>{lockAvailable ? 'Ask for Windows Hello (your PIN, fingerprint or face) before the window shows anything: when it opens, after it was hidden, and after a time away. Reminders still arrive.' : 'Needs Windows Hello. Set up a PIN, fingerprint or face in Windows Settings › Accounts › Sign-in options.'}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" checked={S.appLock} disabled={lockBusy || (!lockAvailable && !S.appLock)} onchange={(e) => setLock((e.target as HTMLInputElement).checked, e.target as HTMLInputElement)} aria-label="Lock TimeStack" /></div></div>
      {#if S.appLock}
        <div class="srow"><div class="tx"><b>Lock after</b><span>Without a key press or mouse movement in TimeStack.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.lockAfter} onchange={() => { changed(); void settingsSaved(); }} aria-label="Lock after">{#each [[1, '1 minute'], [5, '5 minutes'], [15, '15 minutes'], [30, '30 minutes'], [60, '1 hour'], [0, 'Only when the window opens']] as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
        <div class="srow"><div class="tx"><b>Lock now</b><span>Also locks when you close the window to the tray.</span></div><div class="ctl"><button class="btn" onclick={() => settingsSaved().then(() => backend.lockNow()).catch(fail)}><Icon name="lock" size={14} />Lock now</button></div></div>
      {/if}
    </div>
    <div class="sgroup"><h3>Data on this PC</h3>
      <div class="srow"><div class="tx"><b>Encryption</b><span>{app.encrypted ? 'Your events, tasks, mail and settings on this PC are encrypted. A copy of them cannot be read on another PC.' : app.portable ? 'Not encrypted: this is a portable copy, made to be carried to other PCs, and the key would stay behind on this one. Install TimeStack to have it encrypted.' : 'Not encrypted yet. TimeStack encrypts your data the next time it starts.'}</span></div><div class="ctl"><Status tone={app.encrypted ? 'ok' : 'wait'} label={app.encrypted ? 'Encrypted' : 'Not encrypted'} /></div></div>
      <div class="srow"><div class="tx"><b>Passwords and keys</b><span>Account passwords, sign-in tokens, AI keys and the backup password are protected by Windows and sent only over encrypted connections.</span></div></div>
      <div class="provnote"><Icon name="info" size={14} /><span>To move to a new PC, use Export settings and a backup under Backup and restore.</span></div>
    </div>
  {:else if app.section === 'access'}
    <h2>Accessibility</h2><p class="sintro">TimeStack follows Windows contrast themes. These make it easier to read and use.</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>Text size</b><span>Everything in the window grows with it.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.textSize} onchange={changed} aria-label="Text size">{#each [100, 110, 125, 150, 175, 200] as n (n)}<option value={n}>{n} %</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Reduce motion</b><span>No sliding or fading.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.reduceMotion} onchange={changed} aria-label="Reduce motion" /></div></div>
      <div class="srow"><div class="tx"><b>Stronger borders</b><span>Darker lines around cards, rows and buttons.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.strongBorders} onchange={changed} aria-label="Stronger borders" /></div></div>
      <div class="srow"><div class="tx"><b>Underline links</b></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.underlineLinks} onchange={changed} aria-label="Underline links" /></div></div>
    </div>
  {:else if app.section === 'lang'}
    <h2>Language and time</h2><p class="sintro">How dates and times are written.</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>Language</b><span>TimeStack is in English (United States).</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.lang} onchange={changed} aria-label="Language"><option value="en-US">English (United States)</option></select></div></div>
      <div class="srow"><div class="tx"><b>Time format</b><span>Now: {t(nowMinutes())}</span></div><div class="ctl"><div class="seg" role="group" aria-label="Time format">{#each [[false, '24-hour'], [true, '12-hour']] as [v, l] (l)}<button type="button" aria-pressed={S.h12 === v} onclick={() => { app.settings.h12 = v as boolean; changed(); }}>{l}</button>{/each}</div></div></div>
      <div class="srow"><div class="tx"><b>Date format</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.dateFmt} onchange={changed} aria-label="Date format"><option value="us">Tue, Nov 24</option><option value="eu">Tue 24 Nov</option><option value="iso">2026-11-24</option></select></div></div>
      <div class="srow"><div class="tx"><b>First day of the week</b></div><div class="ctl"><div class="seg" role="group" aria-label="Week starts on">{#each [[1, 'Monday'], [0, 'Sunday'], [6, 'Saturday']] as [v, l] (v)}<button type="button" aria-pressed={S.weekStart === v} onclick={() => { app.settings.weekStart = v as number; changed(); }}>{l}</button>{/each}</div></div></div>
    </div>
  {:else if app.section === 'keys'}
    <h2>Keyboard</h2><p class="sintro">Click a shortcut, then press the new keys.</p>
    <div class="sgroup">
      {#each KEY_ROWS as [k, l, d] (k)}
        <div class="srow"><div class="tx"><b>{l}</b><span>{rec === k ? recMsg : d}</span></div><div class="ctl">
          <span class="kbds">{#each app.settings.keys[k].split('+') as p, i (i)}{#if i}+{/if}<span class="kbd">{p}</span>{/each}</span>
          <button class="btn" onclick={() => record(k)} aria-pressed={rec === k}>{rec === k ? 'Recording…' : 'Change'}</button></div></div>
      {/each}
      {#if recMsg && !rec}<div class="smsg">{recMsg}</div>{/if}
      <div class="srow"><div class="tx"><b>Reset shortcuts</b></div><div class="ctl"><button class="btn" onclick={() => { app.settings.keys = { ...KEY_DEFAULTS }; changed(); toast('Shortcuts reset.'); }}>Reset</button></div></div>
    </div>
    <table class="stbl"><thead><tr><th>Key</th><th>What it does</th></tr></thead><tbody>{#each FIXED as [k, d] (k)}<tr><td><span class="kbd">{k}</span></td><td>{d}</td></tr>{/each}</tbody></table>
  {:else if app.section === 'notifications'}
    <h2>Notifications</h2><p class="sintro">TimeStack uses Windows notifications, so the Windows notification settings apply too.</p>
    <div class="sgroup"><h3>Events</h3>
      <div class="srow"><div class="tx"><b>Event reminders</b><span>A notification before each event, with Snooze and, for calls, Join. Missed while the PC slept: shown for 10 minutes after.</span></div><div class="ctl"><select class="ssel" value={remindValue(S)} onchange={(e) => { setRemind(app.settings, Number((e.target as HTMLSelectElement).value)); changed(); }} aria-label="Event reminders">{#each LEADS as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Morning digest</b><span>Today across every space, as one notification.</span></div><div class="ctl"><select class="ssel" value={digestValue(S)} onchange={(e) => { setDigest(app.settings, (e.target as HTMLSelectElement).value); changed(); }} aria-label="Morning digest">{#each DIGESTS as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
    </div>
    <div class="sgroup"><h3>Do not disturb</h3>
      <div class="srow"><div class="tx"><b>Do not disturb hours</b><span>{S.quiet ? `No notifications from ${t(S.quietFrom * 60)} to ${t(S.quietTo * 60)}.` : 'Turn on to pick the hours.'}</span></div><div class="ctl">
        {#if S.quiet}<select class="ssel" bind:value={app.settings.quietFrom} onchange={changed} aria-label="Do not disturb from">{#each Array.from({ length: 24 }, (_, i) => i) as h (h)}<option value={h}>{t(h * 60)}</option>{/each}</select><span style="color:var(--muted);font-size:12.5px">to</span><select class="ssel" bind:value={app.settings.quietTo} onchange={changed} aria-label="Do not disturb until">{#each Array.from({ length: 24 }, (_, i) => i) as h (h)}<option value={h}>{t(h * 60)}</option>{/each}</select>{/if}
        <input type="checkbox" class="switch" role="switch" bind:checked={app.settings.quiet} onchange={changed} aria-label="Do not disturb hours" /></div></div>
      <div class="srow"><div class="tx"><b>Sound</b></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.sound} onchange={changed} aria-label="Sound" /></div></div>
      <div class="srow"><div class="tx"><b>Try it</b><span>Shows a sample reminder the way Windows will.</span></div><div class="ctl"><button type="button" class="btn" onclick={() => backend.testReminder().then(() => toast('Sent a test reminder.')).catch(fail)}>Send a test reminder</button></div></div>
    </div>
  {:else if app.section === 'spaces'}
    <h2>Spaces</h2><p class="sintro">Spaces split your calendars, mail and reminders into parts of your life. A space’s color is used for its events, dots and icons. Switch space at the top of the window, or with the keys 1 to 9 (0 shows all).</p>
    <SpaceEditor />
  {:else if app.section === 'accounts'}
    <h2>Accounts</h2><p class="sintro">Your connected accounts, and the space each calendar belongs to. Calendars sync every 2 minutes; calendar links every hour.</p>
    <div class="sgroup"><h3>Sync</h3>
      {#if app.accounts.length}<div class="srow"><div class="tx"><b>Status</b><span>{acctSummary}</span></div><div class="ctl"><Status tone={acctTone[0]} label={acctTone[1]} busy={syncing || busyNames.length > 0} live /><button type="button" class="btn" disabled={syncing} onclick={syncAll}>Sync now</button></div></div>{/if}
      <div class="srow"><div class="tx"><b>Add an account</b><span>Google, Microsoft 365 or Outlook.com, iCloud, Fastmail, any CalDAV server, a calendar link, or a calendar file.</span></div><div class="ctl"><button type="button" class="btn primary" onclick={() => (app.dialog = { kind: 'account' })}>Add account</button></div></div>
    </div>
    <div class="sgroup" role="list" aria-labelledby="acct-list-h"><h3 id="acct-list-h">Connected accounts</h3>
      {#each app.accounts as a (a.id)}
        {@const [tone, word] = accountTone(a, syncing)}
        <div class="srow acct-row" role="listitem" class:bad={tone === 'bad'}>
          <span class="acct-ic {a.space ? 'sp-' + a.space : ''}" title={a.space ? spaceName(a.space) : 'Every space'}><Icon name={a.mail ? 'mail' : a.kind === 'ics' ? 'globe' : 'cal'} size={16} /></span>
          <div class="tx"><b>{a.name}</b><span>{a.kind === 'imap' ? 'Mailbox (IMAP)' : a.kind === 'ics' ? 'Calendar link' : a.kind === 'caldav' ? 'CalDAV' : a.kind === 'google' ? 'Google Calendar' : a.kind === 'microsoft' ? 'Outlook calendar' : a.kind}{a.user ? ' · ' + a.user : ''}{a.login ? ` (signs in as ${a.login})` : ''}{a.aliases?.length ? ` · ${a.aliases.length} other ${a.aliases.length === 1 ? 'address' : 'addresses'}` : ''}</span><span>{a.space ? `${spaceName(a.space)} space` : 'Every space'}{a.synced ? ` · ${a.error ? 'Last synced' : 'Synced'} ${ago(a.synced)}` : ''}</span>{#if a.error}<span class="err-text">{a.error}</span>{/if}</div>
          <div class="ctl"><Status {tone} label={word} busy={syncing || !!a.syncing} />{#if a.kind === 'imap'}<button type="button" class="btn" onclick={() => (app.dialog = { kind: 'addresses', account: a })}>Addresses</button>{/if}<button type="button" class="btn ghost" onclick={() => removeAccount(a.id, a.name)}>Remove</button></div></div>
      {:else}
        <div class="notyet" role="listitem"><Icon name="info" size={14} /><span>No account yet. Add one above to bring in your calendars and mail.</span></div>
      {/each}
    </div>
    <div class="sgroup"><h3>Import tasks</h3>
      <p class="sintro" style="margin:0 0 8px">Brings open tasks from Google Tasks, Microsoft To Do or Todoist into TimeStack once; importing again adds only new ones. Nothing is changed there.</p>
      <div class="srow"><div class="tx"><b>From<Help about="Import from" text={HELP.importFrom} /></b><span>{importFrom === 'todoist' ? 'Todoist › Settings › Integrations › Developer has your API token. It is used once and not kept.' : 'Uses the account’s sign-in. Accounts added before this version sign in again first.'}</span></div><div class="ctl">
        <select class="ssel" aria-label="Import from" bind:value={importFrom}>{#each app.accounts.filter((a) => a.kind === 'google' || a.kind === 'microsoft') as a (a.id)}<option value={a.id}>{a.kind === 'google' ? 'Google Tasks' : 'Microsoft To Do'} ({a.user})</option>{/each}<option value="todoist">Todoist</option></select>
        {#if importFrom === 'todoist'}<input class="sinput" type="password" aria-label="Todoist API token" placeholder="API token" bind:value={importToken} />{/if}
        <select class="ssel" aria-label="Import into space" bind:value={importSpace}>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select>
        <button class="btn" disabled={importing} onclick={importNow}>{importing ? 'Importing…' : 'Import tasks'}</button></div></div>
    </div>
    <div class="sgroup"><h3>Copies in other calendars</h3>
      <p class="sintro" style="margin:0 0 8px">Live sync keeps a space’s own events in a “TimeStack · Space” calendar at Google, Microsoft or a CalDAV account, so your phone shows them. Busy holds put “Busy” at the times of one space’s events into another calendar, without details. Copies are brought up to date after every sync.</p>
      {#each S.mirrors as m (m.id)}
        <div class="srow"><div class="tx"><b>{m.kind === 'live' ? 'Live sync' : 'Busy holds'} · {spaceName(m.space)}</b><span>{m.kind === 'live' ? 'Into' : 'As busy time in'} {m.name} ({app.accounts.find((a) => a.id === m.account)?.name ?? 'account removed'})</span></div><div class="ctl"><button class="btn ghost sm" onclick={() => { app.settings.mirrors = S.mirrors.filter((x) => x.id !== m.id); changed(); }}>Stop</button></div></div>
      {/each}
      {#if copyAccounts.length}
        <div class="srow"><div class="tx"><b>Start a copy<Help about="Start a copy" text={HELP.startCopy} /></b><span>{copyKind === 'live' ? 'Your phone sees this space’s events.' : 'Others see you as busy, with no details.'}</span></div><div class="ctl">
          <select class="ssel" aria-label="Copy kind" bind:value={copyKind}><option value="live">Live sync</option><option value="busy">Busy holds</option></select>
          <select class="ssel" aria-label="Copy space" bind:value={copySpace}>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select>
          <select class="ssel" aria-label="Copy target" bind:value={copyTarget}>{#each copyTargets as [v, l] (v)}<option value={v}>{l}</option>{/each}</select>
          <button class="btn" disabled={copyBusy} onclick={startCopy}>{copyBusy ? 'Starting…' : 'Start'}</button></div></div>
      {:else}<div class="notyet"><Icon name="info" size={14} /><span>Add a Google, Microsoft or CalDAV account to keep copies there.</span></div>{/if}
    </div>
    <div class="sgroup"><h3>Calendars and spaces</h3>
    <table class="stbl"><thead><tr><th>Calendar</th><th>Account</th><th>Space</th></tr></thead><tbody>
      {#each app.calendars as c (c.id)}<tr><td><span class="dot {c.space ? 'sp-' + c.space : ''}" style={c.color && !c.space ? `--c:${c.color}` : ''}></span> {c.name}</td><td>{c.source === 'local' ? 'TimeStack' : c.account}<small>{c.source === 'local' ? 'on this PC' : c.source === 'ics' ? 'link, read-only' : c.source}</small></td>
        <td>{#if c.source === 'local'}<span style="color:var(--muted);font-size:12.5px">Each event keeps the space it was added in</span>{:else}<select class="ssel" aria-label="Space for {c.name}" value={c.space ?? ''} onchange={(e) => { c.space = (e.target as HTMLSelectElement).value || null; backend.saveCalendar($state.snapshot(c)).catch(fail); }}><option value="">Shared (every space)</option>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select>{/if}</td></tr>{/each}
    </tbody></table></div>
  {:else if app.section === 'calset'}
    <h2>Calendar</h2><p class="sintro">How the calendar is laid out.</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>Week starts on</b></div><div class="ctl"><div class="seg" role="group" aria-label="Week starts on">{#each [[1, 'Monday'], [0, 'Sunday'], [6, 'Saturday']] as [v, l] (v)}<button type="button" aria-pressed={S.weekStart === v} onclick={() => { app.settings.weekStart = v as number; changed(); }}>{l}</button>{/each}</div></div></div>
      <div class="srow"><div class="tx"><b>Open the calendar in</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.calView} onchange={changed} aria-label="Calendar view"><option value="last">The view you used last</option><option value="day">Day</option><option value="week">Week</option><option value="month">Month</option><option value="agenda">Agenda</option></select></div></div>
      <div class="srow"><div class="tx"><b>Default event length</b><span>For new events, and for quick add when no length is given.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.evLen} onchange={changed} aria-label="Default event length">{#each [[15, '15 minutes'], [30, '30 minutes'], [45, '45 minutes'], [60, '1 hour'], [90, '1 hour 30 minutes']] as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Second time zone</b><span>A second clock beside the hours of the day and week views.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.tz2} onchange={changed} aria-label="Second time zone"><option value="">Off</option>{#if !ZONES.includes('UTC')}<option value="UTC">UTC</option>{/if}{#each ZONES as z (z)}<option value={z}>{zoneName(z)}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Travel time</b><span>Kept free before a new event that has a place. Each event can change it.</span></div><div class="ctl"><select class="ssel" aria-label="Travel time" value={S.travelDefault ?? 0} onchange={(e) => { app.settings.travelDefault = Number(e.currentTarget.value); changed(); }}>{#each [0, 10, 15, 20, 30, 45, 60] as m (m)}<option value={m}>{m ? `${m} minutes` : 'None'}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Time between events</b><span>Kept free after each event when TimeStack looks for free time, such as for habits, Plan my day and free times in replies.</span></div><div class="ctl"><select class="ssel" aria-label="Time between events" value={S.bufferMin ?? 0} onchange={(e) => { app.settings.bufferMin = Number(e.currentTarget.value); changed(); }}>{#each [0, 5, 10, 15, 30] as m (m)}<option value={m}>{m ? `${m} minutes` : 'None'}</option>{/each}</select></div></div>
    </div>
    <div class="sgroup"><h3>World clock</h3>
      <p class="sintro">Clocks for the places you work with, on Today.</p>
      {#each S.clocks ?? [] as c, i (i)}<div class="srow"><div class="tx"><b>{c.label || zoneName(c.zone)}</b><span>{zoneName(c.zone)} · {timeIn(c.zone)}</span></div><div class="ctl"><button class="btn ghost sm" onclick={() => { app.settings.clocks = (S.clocks ?? []).filter((_, j) => j !== i); changed(); }}>Remove</button></div></div>{/each}
      <div class="srow"><div class="tx"><b>Add a clock</b></div><div class="ctl"><select class="ssel" aria-label="Clock time zone" bind:value={clockZone}>{#each ZONES as z (z)}<option value={z}>{zoneName(z)}</option>{/each}</select><input class="sinput" maxlength="40" aria-label="Clock name" placeholder="Name, such as Office" bind:value={clockLabel} /><button class="btn" disabled={(S.clocks ?? []).length >= 12} onclick={addClock}>Add</button></div></div>
    </div>
  {:else if app.section === 'mailset'}
    <h2>Mail</h2><p class="sintro">Reading and sending. These apply once a mailbox is connected.</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>Reading view</b><span>{VIEW_SAID[S.mailView ?? 'stacked']}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.mailView} onchange={changed} aria-label="Reading view"><option value="stacked">Stacked</option><option value="cards">Cards</option><option value="chat">Chat</option></select></div></div>
      <div class="srow"><div class="tx"><b>Block remote images</b><span>Senders can’t tell you opened their email. You can still show images in a single email, or always from a sender.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.blockImages} onchange={changed} aria-label="Block remote images" /></div></div>
      {#if S.blockImages}{#each S.imagesFrom ?? [] as a (a)}<div class="srow"><div class="tx"><b>{a}</b><span>Images always show</span></div><div class="ctl"><button class="btn ghost sm" aria-label="Block images from {a} again" onclick={() => { app.settings.imagesFrom = (S.imagesFrom ?? []).filter((x) => x !== a); changed(); }}>Remove</button></div></div>{/each}{/if}
      <div class="srow"><div class="tx"><b>Undo send</b><span>How long a sent email waits so you can take it back.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.undoSecs} onchange={changed} aria-label="Undo send">{#each [0, 5, 10, 20, 30] as v (v)}<option value={v}>{v ? `${v} seconds` : 'Off (sends at once)'}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Mark as read</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.markRead} onchange={changed} aria-label="Mark as read">{#each ['When opened', 'After 3 seconds', 'Never'] as v (v)}<option value={v}>{v}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Remind me if no reply</b><span>What a new email starts with. The email waits in Mail › Waiting for reply, and a notification comes if nobody answers in time.</span></div><div class="ctl"><select class="ssel" aria-label="Remind me if no reply" value={S.followUpDays ?? 0} onchange={(e) => { app.settings.followUpDays = Number(e.currentTarget.value); changed(); }}>{#each [[0, 'Off'], [1, 'After 1 day'], [2, 'After 2 days'], [3, 'After 3 days'], [7, 'After 1 week'], [14, 'After 2 weeks']] as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
    </div>
    <div class="sgroup"><h3>Automatic replies</h3>
      {#if trip && !S.ooo.on}<div class="provnote"><Icon name="travel" size={14} /><span>Away for {trip.title} ({trip.date} to {trip.endDate ?? trip.date})?</span><span class="grow"></span><button class="btn sm" onclick={() => { app.settings.ooo = { ...S.ooo, from: trip.date, to: trip.endDate ?? trip.date }; changed(); }}>Use those dates</button></div>{/if}
      <div class="srow"><div class="tx"><b>Automatic replies</b><span>{S.ooo.on ? `On ${S.ooo.from || 'from now'} to ${S.ooo.to || 'until you turn it off'}. Gmail and Outlook answer on their servers; TimeStack answers IMAP mail while it runs, once per sender.` : 'Answer email while you are away.'}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" checked={S.ooo.on} onchange={(e) => setOoo({ on: (e.target as HTMLInputElement).checked })} aria-label="Automatic replies" /></div></div>
      <div class="srow"><div class="tx"><b>Dates</b></div><div class="ctl"><input type="date" class="sinput" aria-label="Away from" value={S.ooo.from} onchange={(e) => setOoo({ from: (e.target as HTMLInputElement).value })} /><span style="color:var(--muted);font-size:12.5px">to</span><input type="date" class="sinput" aria-label="Away until" value={S.ooo.to} onchange={(e) => setOoo({ to: (e.target as HTMLInputElement).value })} /></div></div>
      <div class="srow"><div class="tx"><b>Message</b></div><div class="ctl"><textarea class="ssig" rows="2" aria-label="Automatic reply message" value={S.ooo.msg} onchange={(e) => setOoo({ msg: (e.target as HTMLTextAreaElement).value })}></textarea></div></div>
    </div>
    <div class="sgroup"><h3>Rules</h3>
      {#each S.mailRules as r, i (i)}<div class="srow"><div class="tx"><b>When {r.field === 'from' ? 'the sender' : 'the subject'} contains “{r.contains}”</b><span>{RULE_THEN.find((t) => t[0] === r.then)?.[1]}</span></div><div class="ctl"><button class="btn ghost sm" onclick={() => { app.settings.mailRules = S.mailRules.filter((_, j) => j !== i); changed(); }}>Remove</button></div></div>{/each}
      <div class="srow"><div class="tx"><b>New rule<Help about="New rule" text={HELP.newRule} /></b><span>For new email in your inboxes.</span></div><div class="ctl">
        <select class="ssel" aria-label="Rule field" bind:value={ruleField}><option value="from">Sender</option><option value="subject">Subject</option></select>
        <input class="sinput" aria-label="Rule words" placeholder="contains…" bind:value={ruleWords} />
        <select class="ssel" aria-label="Rule action" bind:value={ruleThen}>{#each RULE_THEN as [v, l] (v)}<option value={v}>{l}</option>{/each}</select>
        <button class="btn" onclick={addRule}>Add rule</button></div></div>
    </div>
    <div class="sgroup"><h3>Your name</h3>
      <p class="sintro">Shown with your address on email you send. Email with a name is less often taken for spam.</p>
      {#each app.accounts.filter((a) => a.mail) as a (a.id)}<div class="srow"><div class="tx"><b>{a.name}</b><span>{a.user}</span></div><div class="ctl"><input class="sinput" maxlength="80" aria-label="Your name for {a.name}" placeholder="Such as Alex Morgan" value={S.senderNames?.[a.id] ?? ''} onchange={(e) => { app.settings.senderNames = { ...(S.senderNames ?? {}), [a.id]: (e.target as HTMLInputElement).value.trim() }; changed(); }} /></div></div>
      {:else}<p class="sintro">Add a mailbox under Accounts to set your name.</p>{/each}
    </div>
    <SigProfiles />
    <div class="sgroup"><h3>Plain-text signature</h3>
      <p class="sintro">A few lines for new email from an address without a signature above.</p>
      {#each app.accounts.filter((a) => a.mail) as a (a.id)}<div class="srow"><div class="tx"><b>{a.name}</b><span>{a.user}</span></div><div class="ctl"><textarea class="ssig" rows="2" aria-label="Signature for {a.name}" placeholder="No signature" value={S.sigs[a.id] ?? ''} onchange={(e) => { app.settings.sigs = { ...S.sigs, [a.id]: (e.target as HTMLTextAreaElement).value }; changed(); }}></textarea></div></div>
      {:else}<p class="sintro">Add a mailbox under Accounts to set its signature.</p>{/each}
    </div>
    <MailTemplates />
    <EncryptionKeys />
  {:else if app.section === 'ai'}
    <h2>AI</h2><p class="sintro">Optional AI features: thread summaries, reply drafts, help writing email, a daily brief, dates found in email, and questions about your plans. Use any provider with your own key, or a model running on this PC. Nothing is sent, accepted or moved without your click.</p>
    <div class="sgroup"><div class="srow"><div class="tx"><b>AI features</b><span>Off by default. Every other part of TimeStack works without it.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.aiOn} onchange={changed} aria-label="AI features" /></div></div></div>
    <div class="sgroup"><h3>Provider</h3>
      <div class="srow"><div class="tx"><b>Provider<Help about="Provider" text={HELP.aiProvider} /></b><span>Who runs the model.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.aiProvider} onchange={changed} aria-label="AI provider">{#each PROVIDERS as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select></div></div>
      {#if prov.key}<div class="srow"><div class="tx"><b>{prov.id === 'custom' ? 'API key' : `${prov.short} API key`}<Help about="API key" text={HELP.aiKey} /></b><span>Kept safe on this PC.</span></div><div class="ctl"><input type="password" class="sinput wide" placeholder={prov.key} aria-label="API key" autocomplete="off" bind:value={keyText} onchange={saveKey} />{#if hasKey}<span class="muted">A key is set.</span>{/if}</div></div>{/if}
      <div class="srow aiconn" class:bad={aiTone[0] === 'bad'}><div class="tx"><b>Check connection</b><span role="status" class:err-text={aiTone[0] === 'bad'}><span class="sr">{aiTone[1]}. </span>{aiDetail}</span></div><div class="ctl"><Status tone={aiTone[0]} label={aiTone[1]} busy={aiChecking} /><button class="btn" disabled={aiChecking} onclick={aiCheckNow}>{conn ? 'Check again' : 'Check connection'}</button></div></div>
      {#if prov.url}<div class="srow"><div class="tx"><b>Server address<Help about="Server address" text={prov.local ? HELP.aiUrlLocal : HELP.aiUrlCustom} /></b><span>{prov.local ? 'Where the model server on this PC listens.' : 'The base address of the OpenAI-compatible API.'}</span></div><div class="ctl"><input class="sinput wide" aria-label="Server address" value={S.aiUrl[prov.id] ?? prov.url} onchange={(e) => { app.settings.aiUrl = { ...S.aiUrl, [prov.id]: (e.target as HTMLInputElement).value }; changed(); }} /></div></div>{/if}
      <div class="srow"><div class="tx"><b>Model<Help about="Model" text={prov.id === 'ollama' ? HELP.aiModelOllama : prov.id === 'lmstudio' ? HELP.aiModelLmStudio : HELP.aiModelOnline} /></b><span>{prov.id === 'anthropic' ? 'Claude Opus 5.5 is the default.' : prov.id === 'ollama' ? 'As ollama list shows it, such as qwen3:4b.' : 'The model to use.'}</span></div><div class="ctl"><input class="sinput" aria-label="Model" value={S.aiModel[prov.id] ?? ''} placeholder="Model name" onchange={(e) => { app.settings.aiModel = { ...S.aiModel, [prov.id]: (e.target as HTMLInputElement).value }; changed(); }} /></div></div>
      <div class="provnote"><Icon name={prov.local ? 'lock' : 'shield'} size={14} /><span>{prov.local ? `Runs on this PC through ${prov.short}. Nothing leaves your computer.` : `Requests go to ${prov.short} under your own account and its data terms. Only the item you point at is sent.`}</span>{#if prov.local}<span class="grow"></span><button class="btn sm" onclick={() => open(REPO + '/blob/main/docs/LOCAL-AI.md')}><Icon name="ext" size={14} />How to set it up</button>{/if}</div>
    </div>
    <div class="sgroup"><h3>Where it can help</h3>
      <div class="srow"><div class="tx"><b>Spaces</b><span>AI only sees mail and events from the spaces ticked here.</span></div><div class="ctl"><div class="aispaces">{#each app.spaces as sp (sp.id)}<label><input type="checkbox" checked={S.aiSpaces[sp.id] !== false} onchange={(e) => { app.settings.aiSpaces = { ...S.aiSpaces, [sp.id]: (e.target as HTMLInputElement).checked }; changed(); }} /><span class="dot sp-{sp.id}"></span>{sp.name}</label>{/each}</div></div></div>
      <div class="srow"><div class="tx"><b>Suggest as I write<Help about="Suggest as I write" text={HELP.aiSuggest} /></b><span>Without a click: the next few words in gray while you write an email (Tab takes them), reply ideas under an email you open, and what needs you in the inbox. Each kind shows what it sends once first when Show what will be sent is on.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.aiSuggest} onchange={changed} aria-label="Suggest as I write" /></div></div>
      <div class="srow"><div class="tx"><b>Suggest how to begin</b><span>In an empty email, a first line in gray from the subject and the email you answer, and the first reply idea in an empty quick reply. Tab takes it. When Show what will be sent is on, the first one waits for Tab.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.aiOpening} onchange={changed} aria-label="Suggest how to begin" /></div></div>
      <div class="srow"><div class="tx"><b>Show what will be sent</b><span>The first time each kind of request runs, see exactly what leaves your PC. Off sends every AI request directly.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.aiPreview} onchange={changed} aria-label="Show what will be sent" /></div></div>
    </div>
    <div class="sgroup"><h3>Local MCP server</h3>
      <div class="srow"><div class="tx"><b>Local MCP server<Help about="Local MCP server" text={HELP.mcp} /></b><span>Lets AI apps on this PC, such as Claude Desktop, read your agenda and tasks through <code>timestack mcp</code>. Read-only, and only the spaces ticked above.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.mcpOn} onchange={changed} aria-label="Local MCP server" /></div></div>
      {#if app.settings.mcpOn}<div class="srow"><div class="tx"><b>Add it to your AI app</b><span>In Claude Desktop: Settings › Developer › Edit config, then add:</span><pre class="mcpcfg">{mcpConfig}</pre></div><div class="ctl"><button class="btn" onclick={() => navigator.clipboard.writeText(mcpConfig).then(() => toast('Copied.'))}>Copy</button></div></div>{/if}
    </div>
  {:else if app.section === 'storage'}
    <h2>Storage</h2><p class="sintro">What TimeStack keeps on this PC.</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>Database</b><span>Your events, tasks, habits, spaces and settings: {mb(app.dbBytes)}.</span></div><div class="ctl"><button class="btn" onclick={() => backend.openDataFolder().catch(fail)}>Open folder</button></div></div>
      <div class="srow"><div class="tx"><b>Offline mail</b><span>How much mail is kept on this PC for search and reading offline. Choosing a longer period shows what downloading older email costs, and you decide.</span></div><div class="ctl"><select class="ssel" value={app.settings.offlineMail} onchange={pickOffline} aria-label="Offline mail">{#each OFFLINE as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Older email</b><span>For IMAP and Gmail, syncs read at most the last 90 days. Older email in the Offline mail period is downloaded only for the mailboxes you choose.</span></div><div class="ctl"><button class="btn" disabled={!mailAccounts().length} onclick={() => (app.dialog = { kind: 'older', period: app.settings.offlineMail })}>Download older email</button></div></div>
      {#each app.older as o (o.account)}
        <div class="srow" role="group" aria-label="Older email of {o.name}"><div class="tx"><b>{o.name}</b><span>{olderText(o)}</span></div><div class="ctl">{#if o.state !== 'done'}<button class="btn" aria-label="Stop downloading the older email of {o.name}" onclick={() => stopOlder(o)}>Stop</button>{/if}</div></div>
      {/each}
      <div class="srow"><div class="tx"><b>Mail on this PC</b><span>{mailStore ? `${emails(mailStore[0])}, ${mb(mailStore[1])}. Mail older than the offline period keeps its line in the list; its body is removed and read again from the server when opened.` : 'Counting…'}</span></div><div class="ctl"><button class="btn" onclick={freeSpace}>Free up space</button></div></div>
      <div class="srow"><div class="tx"><b>Download attachments</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.attDl} onchange={changed} aria-label="Download attachments"><option value="opened">When I open them</option><option value="all">All, for offline use</option></select></div></div>
    </div>
  {:else if app.section === 'backup'}
    <h2>Backup and restore</h2><p class="sintro">Backups hold your settings, spaces, habits and the events kept on this PC. Calendars and mail come back from their accounts.</p>
    <div class="sgroup"><h3>Settings file</h3>
      <p class="sintro" style="margin:0 0 8px">Set up another PC the same way: export here, import there, then sign in to your accounts on it. The file holds your settings and spaces, not passwords or accounts.</p>
      <div class="srow"><div class="tx"><b>Export settings</b><span>Saves “TimeStack settings” with today’s date in Downloads.</span></div><div class="ctl"><button class="btn" onclick={exportSettings}><Icon name="export" size={14} />Export settings</button></div></div>
      <div class="srow"><div class="tx"><b>Import settings</b><span>From a file exported on another PC. This PC’s own choices, such as start with Windows, the backup folder and the app lock, stay as they are.</span></div><div class="ctl"><label class="btn"><Icon name="import" size={14} />Import settings<input type="file" accept=".json,application/json" aria-label="Settings file" hidden onchange={importSettings} /></label></div></div>
    </div>
    <div class="sgroup"><h3>Password</h3>
      <div class="srow"><div class="tx"><b>Backup password<Help about="Backup password" text={HELP.backupPassword} /></b><span>{bk?.hasPassword ? 'Set. Backups are encrypted with it; keep it somewhere safe, as a backup cannot be opened without it.' : 'Backups are encrypted with a password of your choice.'}</span></div><div class="ctl">
        <input type="password" class="sinput" aria-label="New backup password" placeholder={bk?.hasPassword ? 'New password' : 'Password'} autocomplete="new-password" bind:value={pw1} />
        <button class="btn" onclick={savePassword}>{bk?.hasPassword ? 'Change' : 'Set password'}</button></div></div>
    </div>
    <div class="sgroup"><h3>Where</h3>
      <div class="srow"><div class="tx"><b>Backup folder<Help about="Backup folder" text={HELP.backupFolder} /></b><span>A folder on this PC, a USB drive, or a shared folder on your home server (\\server\share).</span></div><div class="ctl"><input class="sinput wide" aria-label="Backup folder" value={S.backupDir || bk?.dir || ''} onchange={(e) => { app.settings.backupDir = (e.target as HTMLInputElement).value.trim(); changed(); setTimeout(loadBackups, 600); }} /></div></div>
      <div class="srow" class:bad={bkTone?.[0] === 'bad'}><div class="tx"><b>Back up now</b><span>{bk?.last ? `Last backup ${new Date(bk.last).toLocaleString('en-US', { dateStyle: 'medium', timeStyle: 'short' })}.` : 'No backup yet.'}</span>{#if backupFailed && !backingUp}<span class="err-text">{backupFailed}</span>{/if}</div><div class="ctl">{#if bkTone}<Status tone={bkTone[0]} label={bkTone[1]} busy={backingUp} live />{/if}<button class="btn primary" disabled={!bk?.hasPassword || backingUp} onclick={backupNow}>{backingUp ? 'Backing up…' : 'Back up now'}</button></div></div>
    </div>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>Back up automatically</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.backupEvery} onchange={changed} aria-label="How often"><option value="daily">Every day</option><option value="weekly">Every week</option></select><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.backupAuto} onchange={changed} aria-label="Back up automatically" /></div></div>
      <div class="srow"><div class="tx"><b>Keep</b><span>Older backups are removed.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.backupKeep} onchange={changed} aria-label="Keep backups">{#each [['7', 'The last 7'], ['30', 'The last 30'], ['all', 'All of them']] as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
    </div>
    <div class="sgroup"><h3>Restore</h3>
      {#each bk?.files ?? [] as f (f.path)}
        <div class="srow bkrow"><div class="tx"><b>{f.name}</b><span>{mb(f.bytes)}</span></div><div class="ctl">
          {#if restoring === f.path}<input type="password" class="sinput" aria-label="Password for {f.name}" placeholder="Backup password" bind:value={pw2} /><button class="btn primary" onclick={() => restore(f.path)}>Restore</button><button class="btn ghost" onclick={() => (restoring = '')}>Cancel</button>
          {:else}<button class="btn" onclick={() => { restoring = f.path; pw2 = ''; }}>Restore…</button>{/if}</div></div>
      {:else}<p class="sintro">No backups in this folder. On a new PC, set the folder to where your backups are, then restore one.</p>{/each}
      <div class="provnote"><Icon name="shield" size={14} /><span>Restoring puts back settings, spaces, habits, countdowns and TimeStack’s own events and tasks, over the ones with the same names. Add your accounts again to bring back their calendars and mail.</span></div>
    </div>
  {:else if app.section === 'import'}
    <h2>Import</h2><p class="sintro">Bring in calendars and mail from other apps. Imported email goes to the Archive of the mailbox you choose and stays on this PC.</p>
    <div class="sgroup"><h3>Files</h3>
      <div class="srow"><div class="tx"><b>Calendar (.ics)</b><span>Events from a calendar file, such as one saved from Outlook (File › Save Calendar) or Thunderbird (Events and Tasks › Export).</span></div><div class="ctl"><button class="btn" onclick={() => (app.dialog = { kind: 'account', pick: 'file' })}><Icon name="import" size={14} />Import .ics</button></div></div>
      <div class="srow"><div class="tx"><b>Email (.eml, .mbox)</b><span>Single emails (.eml, as Outlook and most apps save them) or whole mailboxes (.mbox).</span></div><div class="ctl">
        {#if mailboxes.length}<select class="ssel" aria-label="Import email into" bind:value={importBox}>{#each mailboxes as a (a.id)}<option value={a.id}>{a.name} ({a.user})</option>{/each}</select>
        <label class="btn"><Icon name="import" size={14} />Choose files<input type="file" multiple accept=".eml,.mbox,message/rfc822,application/mbox" aria-label="Email files" hidden onchange={pickMail} /></label>
        {:else}<span class="muted">Add a mailbox under Accounts first.</span>{/if}</div></div>
    </div>
    <div class="sgroup"><h3>Thunderbird</h3>
      {#if tb === null}<p class="sintro">Looking for Thunderbird…</p>
      {:else if !tb.length}<p class="sintro">Thunderbird is not set up on this PC.</p>
      {:else}{#each tb as p (p.name)}
        {#each p.accounts as a (a.address + a.imap)}<div class="srow"><div class="tx"><b>{a.name}</b><span>{a.address} · {a.imap.replace(/^imaps?:\/\//, '')}</span></div><div class="ctl">{#if app.accounts.some((x) => x.user === a.address)}<span class="muted">Added</span>{:else}<button class="btn" onclick={() => (app.dialog = { kind: 'account', pick: 'imap', mailbox: { name: a.name, address: a.address, imap: a.imap, smtp: a.smtp } })}>Add mailbox</button>{/if}</div></div>{/each}
        {#each p.folders as [name, path, bytes] (path)}<div class="srow"><div class="tx"><b>Local Folders › {name}</b><span>{mb(bytes)}</span></div><div class="ctl"><button class="btn" disabled={!mailboxes.length} onclick={() => importTb(path)}>Import</button></div></div>{/each}
      {/each}
      <div class="provnote"><Icon name="info" size={14} /><span>Mail on IMAP servers comes in by adding the mailbox; its password is not read from Thunderbird. Local Folders are copied into the Archive of {mailboxes.find((a) => a.id === importBox)?.name ?? 'the mailbox chosen above'}.</span></div>{/if}
    </div>
    <div class="sgroup"><h3>Outlook</h3>
      <div class="srow"><div class="tx"><b>Outlook.com and Microsoft 365</b><span>Mail and calendars come in when you add the account. Nothing needs importing.</span></div><div class="ctl"><button class="btn" onclick={() => go('accounts')}>Accounts</button></div></div>
      <div class="provnote"><Icon name="info" size={14} /><span>Outlook data files (.pst) cannot be read. From classic Outlook, save a calendar as .ics and emails as .eml, then import them above.</span></div>
    </div>
  {:else if app.section === 'about'}
    <h2>About</h2>
    <div class="sgroup"><div class="abouthd"><span class="logo"><Icon name="cal" size={26} /></span><div class="tx"><b>TimeStack</b><span>Version {app.version} · {app.store ? 'Microsoft Store' : app.version.includes('-') ? 'Preview build' : 'Release'} · Windows 11, 64-bit</span><span>All your calendars and mail, sorted into spaces.</span></div><button class="btn" onclick={() => open(REPO + '/blob/main/CHANGELOG.md')}><Icon name="ext" size={14} />What’s new</button></div></div>
    {#if app.store}<div class="sgroup"><h3>Updates</h3>
      <div class="srow"><div class="tx"><b>Updates</b><span>The Microsoft Store keeps TimeStack up to date. Updates never touch your settings, mail or calendars.</span></div><div class="ctl"><button class="btn" onclick={() => open('ms-windows-store://downloadsandupdates')}><Icon name="ext" size={14} />Open the Store</button></div></div>
    </div>{:else}
    <div class="sgroup"><h3>Updates</h3>
      <div class="srow"><div class="tx"><b>Check for updates</b><span role="status" class:err-text={check === 'done' && updateTone[0] === 'bad'}>{check === 'checking' ? 'Checking for updates…' : check === 'done' ? updateSaid : 'Not checked yet.'}</span></div><div class="ctl"><Status tone={check === 'checking' ? 'wait' : updateTone[0]} label={check === 'checking' ? 'Checking…' : updateTone[1]} busy={check === 'checking'} /><button type="button" class="btn" disabled={check === 'checking'} onclick={checkUpdates}>{check === 'checking' ? 'Checking…' : 'Check for updates'}</button></div></div>
      <div class="srow"><div class="tx"><b>Automatic updates</b><span>{{ ask: 'TimeStack checks once a day and asks before installing.', install: 'TimeStack checks once a day and installs when you are not busy.', off: 'No automatic checks. Use Check for updates.' }[S.updates]}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.updates} onchange={changed} aria-label="Automatic updates"><option value="ask">Ask before installing</option><option value="install">Install automatically</option><option value="off">Off</option></select></div></div>
      <div class="srow"><div class="tx"><b>Get preview builds</b><span>Also offer pre-releases, such as 0.2.0-beta.1, before the release. They can have rough edges. A pre-release works on its own copy of your data, so the release you had is not changed; the next release continues from the pre-release’s data.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.beta} onchange={changed} aria-label="Get preview builds" /></div></div>
      <div class="provnote"><Icon name="shield" size={14} /><span>Every update is signed. TimeStack checks the signature and the file before installing, and an update never touches your settings, mail or calendars.</span></div>
    </div>{/if}
    <div class="sgroup"><h3>Support TimeStack</h3>
      <div class="srow"><div class="tx"><b>Star on GitHub</b><span>Stars help other people find TimeStack.</span></div><div class="ctl"><button class="btn" onclick={() => open(REPO)}><Icon name="starO" size={14} />Star on GitHub</button></div></div>
      {#if !app.store}<div class="srow"><div class="tx"><b>Buy me a coffee</b><span>TimeStack is free, with every feature.</span></div><div class="ctl"><button class="btn primary" onclick={() => open(SUPPORT)}><Icon name="heart" size={14} />Support</button></div></div>{/if}
      <div class="srow"><div class="tx"><b>Report a problem or suggest a feature</b><span>Opens a new issue on GitHub. Nothing is sent by itself.</span></div><div class="ctl"><button class="btn" onclick={() => open(REPO + '/issues/new/choose')}><Icon name="ext" size={14} />Open an issue</button></div></div>
    </div>
    <div class="sgroup"><h3>Details</h3>
      <div class="srow"><div class="tx"><b>License</b><span>Free and open source under the Apache License 2.0.</span></div><div class="ctl"><button class="btn" onclick={() => open(REPO + '/blob/main/LICENSE')}>License</button></div></div>
      <div class="srow"><div class="tx"><b>Your data</b><span>Kept on this PC. No telemetry.</span></div><div class="ctl"><button class="btn" onclick={() => backend.openDataFolder().catch(fail)}>Open folder</button></div></div>
      <div class="srow"><div class="tx"><b>Built with</b><span>Rust, Tauri 2, WebView2 and Svelte.</span></div><div class="ctl"></div></div>
      <div class="srow"><div class="tx"><b>Reset settings</b><span>Put every setting back the way it started. Spaces and events stay.</span></div><div class="ctl"><button type="button" class="btn" onclick={resetAll}>Reset</button></div></div>
    </div>
  {/if}
</div>

<style>
  .linkbtn { border: 0; background: none; padding: 0; color: var(--accent); font: inherit; cursor: pointer; text-decoration: underline; }
</style>
