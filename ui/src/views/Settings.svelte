<script lang="ts">
  import { tick, type Component } from 'svelte';
  import Lazy from '../components/Lazy.svelte';
  import Icon from '../components/Icon.svelte';
  import SpaceEditor from '../components/SpaceEditor.svelte';
  import EmptyList from '../components/EmptyList.svelte';
  import PageBar from '../components/PageBar.svelte';
  import RowMenu from '../components/RowMenu.svelte';
  import Help from '../components/Help.svelte';
  import Companion from '../components/Companion.svelte';
  import Status from '../components/Status.svelte';
  import { KINDS } from '../lib/companion';
  import { aiSig, aiConn, accountTone, backupTone, attention } from '../lib/health';
  import { HELP } from '../lib/help';
  import { app, emails, fileSize as mb, loadOlder, loadRemoved, removeAccount as removeIt, mailAccounts, OFFLINE, settingsChanged, settingsSaved, toast, fail, saveUi, reloadData, signInAgain, spaceName, tasksOf, loadMail, companionStage, companionColor } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import { resetSample } from '../lib/backend/sample';
  import { applyLook } from '../lib/look';
  import { setReplies } from '../lib/replies';
  import { SECTION_GROUPS, SECTION_NAME, SET_INDEX, SUBPAGES, PROVIDERS, PALETTE, REPO, STORE, SUPPORT } from '../lib/settings-index';
  import { fmtT, nowMinutes, zoneName, zones } from '../lib/time';
  import { LEADS, DIGESTS, MAIL_EVERY, remindValue, setRemind, digestValue, setDigest } from '../lib/notify';
  import { comboOf, isModifier } from '../lib/keys';
  import { tr, i18n, LANGUAGES, NOTICE, languageOf, resolveLanguage, reportUrl, setLanguage } from '../lib/i18n.svelte';
  import { KEY_DEFAULTS, defaultSettings, type Account, type BackupStatus, type OlderStatus, type RemovedMail, type TbProfile, type Keys, type Tone } from '../lib/types';

  // Feature docs: 03-window-shell, 09-spaces, 12-command-palette, 13-accessibility-and-language, 31-ai, 30-packaging-and-updates
  const S = $derived(app.settings);
  const t = (m: number) => fmtT(m, app.settings.h12);
  // The language shows at once; its notice is under the menu, so the one of the first start is not needed.
  async function pickLanguage() {
    changed();
    await setLanguage(app.settings.lang);
    if (i18n.lang !== 'en-US' && !app.settings.langNoticeSeen.includes(i18n.lang)) { app.settings.langNoticeSeen = [...app.settings.langNoticeSeen, i18n.lang]; changed(); }
  }
  /** Opens the Translation problem form on GitHub; the app sends nothing. */
  const reportProblem = (page: string) => backend.openUrl(reportUrl(page)).catch(fail);
  const changed = () => settingsChanged();
  let body = $state<HTMLElement>();
  const go = (sec: string) => { app.section = sec; app.setq = ''; saveUi(); body?.scrollTo(0, 0); };
  const count = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString('en-US')} ${n === 1 ? one : many}`;

  /** " · 5 senders" after a description; nothing for none. */
  const tail = (n: number, one: string, many?: string) => (n ? ` · ${count(n, one, many)}` : '');

  // ---------------- pages opened from a page, each loaded when it is opened (docs/features/03-window-shell.md)
  const PAGES: Record<string, () => Promise<{ default: Component }>> = {
    'notice-mail': () => import('./settings/MailNotices.svelte'),
    'notice-sounds': () => import('./settings/NoticeSounds.svelte'),
    'mail-images': () => import('./settings/ImageSenders.svelte'),
    'mail-searches': () => import('./settings/SavedSearches.svelte'),
    'mail-rules': () => import('./settings/MailRules.svelte'),
    'mail-names': () => import('./settings/MailNames.svelte'),
    'mail-signature': () => import('./settings/SignatureEditor.svelte'),
    'mail-templates': () => import('../components/MailTemplates.svelte'),
    'mail-encryption': () => import('../components/EncryptionKeys.svelte'),
    'cal-clocks': () => import('./settings/WorldClock.svelte'),
    'acct-calendars': () => import('./settings/CalendarSpaces.svelte'),
    'acct-copies': () => import('./settings/CalendarCopies.svelte'),
    'backup-restore': () => import('./settings/RestoreBackup.svelte'),
  };
  const sub = $derived(SUBPAGES[app.section]);
  /** The page in the list at the left, also from a page two levels down. */
  const top = $derived(sub ? (SUBPAGES[sub.parent]?.parent ?? sub.parent) : app.section);
  const parentName = $derived(sub ? (SUBPAGES[sub.parent]?.name ?? SECTION_NAME[sub.parent]) : '');
  $effect(() => { void app.section; body?.scrollTo(0, 0); });
  /** Back to the page it was opened from, at the button that opened it. */
  async function back() {
    const from = app.section;
    go(sub.parent);
    await tick();
    // A page that is itself opened from a page shows a little later.
    let el = document.getElementById(`open-${from}`);
    for (let i = 0; !el && i < 10; i++) { await new Promise((r) => requestAnimationFrame(r)); el = document.getElementById(`open-${from}`); }
    el?.focus();
  }
  // The button that opened the page goes: the keyboard goes on from Back.
  const focusBack = (el: HTMLElement) => { const at = document.activeElement; if (at === document.body || at?.id.startsWith('open-')) el.focus(); };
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
  $effect(() => { const id = app.settings.aiProvider; if (app.section === 'ai' && !app.dialog) void backend.aiHasKey(id).then((h) => (hasKey = h)).catch(() => {}); });
  $effect(() => { if (app.section === 'ai') void backend.programPath().then((p) => (exePath = p)).catch(() => {}); });
  const mcpConfig = $derived(JSON.stringify({ mcpServers: { timestack: { command: exePath, args: ['mcp'] } } }, null, 2));
  function removeKey() {
    const provider = app.settings.aiProvider;
    app.dialog = {
      kind: 'confirm', title: 'Remove this API key?', about: prov.name, button: 'Remove key', working: 'Removing…',
      text: 'AI features that use this provider stop until you add a key again. The key stays valid at the provider.',
      run: async () => { await backend.aiKey(provider, ''); app.aiConn = app.aiConn && { ...app.aiConn, sig: '' }; toast('The key is removed.'); },
    };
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
    stacked: 'One continuous page with earlier messages collapsed. Messages follow your theme; use the sun button to view one on white.',
    cards: 'A separate card for each message, with its original formatting on white.',
    chat: 'Short messages appear as chat bubbles. Use Open as email for the full message.',
  };
  const trip = $derived(app.items.find((i) => (i.icon === 'travel' || i.tags.includes('travel')) && i.start === null && i.date >= app.today));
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
  let backingUp = $state(false);
  async function loadBackups() { bk = await backend.backupStatus().catch(() => null); }
  // Read again when a window closes, as it may have changed the password or the folder.
  $effect(() => { if (app.section === 'backup' && !app.dialog) void loadBackups(); });
  // Counted again when a download of older email starts or ends, not with each of its steps.
  const olderStates = $derived(app.older.map((o) => o.state).join());
  const removedStates = $derived(app.removed.map((r) => r.account + r.deleting).join());
  $effect(() => { void olderStates; void removedStates; if (app.section === 'storage') void backend.mailStorage().then((m) => (mailStore = m)).catch(() => {}); });
  let backupFailed = $state('');
  const bkTone = $derived<[Tone, string] | null>(backingUp ? ['wait', 'Backing up…'] : backupFailed ? ['bad', 'Failed'] : bk ? backupTone(bk, S.backupAuto, S.backupEvery) : null);
  async function backupNow() {
    backingUp = true;
    try { const p = await backend.backupNow(); backupFailed = ''; toast(`Backed up to ${p.split(/[\\/]/).pop()}.`); await loadBackups(); } catch (e) { backupFailed = errText(e); fail(e); } finally { backingUp = false; }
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
  let syncing = $state(false);
  /** Accounts synced one by one now, from their menu. */
  let syncingOne = $state<string[]>([]);
  async function syncOne(a: Account) {
    if (syncingOne.includes(a.id)) return;
    syncingOne = [...syncingOne, a.id];
    try {
      const problem = await backend.syncOne(a.id);
      await reloadData();
      toast(problem ?? `${a.name} is up to date.`);
    } catch (e) { fail(e); } finally { syncingOne = syncingOne.filter((x) => x !== a.id); }
  }
  /** Accounts being signed in again, from their row or menu. */
  let renewing = $state<string[]>([]);
  async function renew(a: Account) {
    if (renewing.includes(a.id)) return;
    renewing = [...renewing, a.id];
    try { await signInAgain(a); } finally { renewing = renewing.filter((x) => x !== a.id); }
  }
  async function setManual(a: Account, manual: boolean) {
    try {
      await backend.setManualSync(a.id, manual);
      app.accounts = app.accounts.map((x) => (x.id === a.id ? { ...x, manual } : x));
      toast(manual ? `${a.name} now syncs only when you choose Sync now.` : `${a.name} now syncs automatically.`, { action: 'Undo', fn: () => { void setManual(a, !manual); } });
    } catch (e) { fail(e); }
  }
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
  function removeAccount(id: string, name: string) {
    const mail = app.accounts.find((a) => a.id === id)?.mail;
    app.dialog = {
      kind: 'confirm', title: 'Remove this account?', about: name, button: 'Remove account', working: 'Removing…',
      text: mail
        ? 'Its calendars and events no longer show here. Its saved sign-in and its email are deleted from this PC, with drafts kept only here and emails waiting to be sent. This cannot be undone. Email you imported from files into it may be only on this PC. Nothing is deleted from the account itself. If you add it again, it syncs from the start.'
        : 'Its calendars and events no longer show here, and its saved sign-in is deleted from this PC. Nothing is deleted from the account itself. If you add it again, it syncs from the start.',
      run: async () => { await removeIt(id); toast(mail ? `Removed ${name}. Its email is being deleted in the background.` : `Removed ${name}.`); },
    };
  }
  // ---------------- the email of removed accounts (docs/features/14-mail-accounts-and-reading.md)
  const removedName = (r: RemovedMail) => (r.name && r.address && r.name !== r.address ? `${r.name} (${r.address})` : r.name || r.address || 'A removed account');
  const leftOver = $derived(app.removed.filter((r) => !r.deleting));
  // Accounts whose tasks are kept in step (docs/features/21-tasks.md).
  let taskSync = $state<string[]>([]);
  $effect(() => { if (app.section === 'accounts' && !app.dialog) void backend.taskSyncAccounts().then((t) => (taskSync = t)).catch(() => {}); });
  async function stopTaskSync(id: string, name: string) {
    try {
      await backend.stopTaskSync(id);
      taskSync = taskSync.filter((t) => t !== id);
      await reloadData();
      toast(`Tasks of ${name} are no longer kept in step. They stay here as they are.`);
    } catch (e) { fail(e); }
  }
  const leftCount = $derived(leftOver.reduce((n, r) => n + r.emails, 0));
  const leftNames = $derived(leftOver.map(removedName).join(', '));
  /** Only what is named in the question is deleted, also when more shows by the time of the answer. */
  function deleteLeftOver() {
    const ids = leftOver.map((r) => r.account);
    app.dialog = {
      kind: 'confirm', title: `Delete ${emails(leftCount)} from this PC?`, about: leftNames, button: 'Delete email', working: 'Deleting…',
      text: 'These accounts were removed, but their email is still on this PC. Their drafts kept only here and emails waiting to be sent are deleted too. This cannot be undone. Email you imported from files may be only on this PC. Nothing is deleted from the accounts themselves.',
      run: async () => { await backend.mailRemovedDelete(ids); await loadRemoved(); toast('The email is being deleted in the background.'); },
    };
  }
  const needs = $derived(attention());
  const acctBad = $derived(app.accounts.filter((a) => a.error).length);
  const acctTone = $derived<[Tone, string]>(syncing || busyNames.length ? ['wait', 'Syncing…'] : acctBad ? ['bad', acctBad === app.accounts.length ? 'Not working' : 'Problem'] : app.accounts.some((a) => !a.synced) ? ['wait', 'Not synced yet'] : ['ok', 'All connected']);
  const acctSummary = $derived(syncing ? 'Syncing every account now…' : busyNames.length ? `Syncing ${busyNames.join(', ')}. A first sync of a large mailbox can take a few minutes.` : acctBad ? `${acctBad} of ${app.accounts.length} ${app.accounts.length === 1 ? 'account has' : 'accounts have'} a problem. The reason is under ${acctBad === 1 ? 'its' : 'each'} name below.` : app.accounts.some((a) => !a.synced) ? 'Waiting for the first sync. Sync now starts it.' : `${app.accounts.length} ${app.accounts.length === 1 ? 'account syncs' : 'accounts sync'} without problems.`);
  function ago(ms: number) { const m = Math.round((Date.now() - ms) / 60000); return m < 1 ? 'just now' : m < 60 ? `${m} min ago` : `${Math.round(m / 60)} h ago`; }
</script>

<nav class="snav" aria-label={tr('Settings sections')}>
  <h2>{tr('Settings')}</h2>
  <div class="ssearch"><Icon name="search" size={14} /><input class="sinput" type="search" placeholder={tr('Find a setting')} aria-label={tr('Find a setting')} autocomplete="off" bind:value={app.setq} /></div>
  {#if app.setq.trim()}
    {#each hits as [l, sec] (l)}<button type="button" class="sres" onclick={() => go(sec)}><span>{l.split(',')[0]}</span><small>{SECTION_NAME[sec]}</small></button>
    {:else}<div class="sempty">{tr('No setting matches “{text}”.', { text: app.setq })}</div>{/each}
  {:else}
    {#each SECTION_GROUPS as [g, list] (g)}
      {#if g}<div class="sgh">{tr(g)}</div>{:else}<div class="sabout"></div>{/if}
      {#each list as [id, l, icon] (id)}<button type="button" aria-current={top === id} onclick={() => go(id)}><Icon name={icon} size={16} />{tr(l)}{#if needs[id]}<span class="navmark" title={needs[id]}><Icon name="stBad" size={12} /><span class="sr">: {needs[id]}</span></span>{/if}</button>{/each}
    {/each}
  {/if}
</nav>

{#snippet more(id: string, text: string, label = 'Manage')}
  <div class="srow"><div class="tx"><b>{SUBPAGES[id].name}</b><span>{text}</span></div><div class="ctl"><button class="btn" id="open-{id}" aria-label="{label}: {SUBPAGES[id].name}" onclick={() => go(id)}>{label}</button></div></div>
{/snippet}

<div class="sbody" bind:this={body}>
  {#if sub}
    {#key app.section}<button type="button" class="btn ghost sm sback" aria-label="Back to {parentName}" onclick={back} {@attach focusBack}><Icon name="back" size={14} />{parentName}</button>{/key}
    <h2>{sub.name}</h2>
    {#key app.section}<Lazy load={PAGES[app.section]} />{/key}
  {:else if app.section === 'general'}
    <h2>General</h2><p class="sintro">Set up startup, quick add and taskbar shortcuts. For time formats, see <button class="linkbtn" onclick={() => go('lang')}>Language and time</button>.</p>
    <div class="sgroup"><h3>Startup</h3>
      <div class="srow"><div class="tx"><b>Start with Windows</b><span>TimeStack starts when you sign in to Windows, so reminders arrive from the first minute.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.autostart} onchange={changed} aria-label="Start with Windows" /></div></div>
      {#if S.autostart}<div class="srow"><div class="tx"><b>When Windows starts</b><span>The tray takes a few MB and opens the window when you need it.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.startMode} onchange={changed} aria-label="When Windows starts"><option value="tray">Start quietly in the tray</option><option value="open">Open the window</option></select></div></div>{/if}
      <div class="srow"><div class="tx"><b>When you close the window</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.onClose} onchange={changed} aria-label="When you close the window"><option value="tray">Keep running in the tray</option><option value="quit">Quit TimeStack, no reminders</option></select></div></div>
      {#if S.onClose === 'tray'}<div class="srow"><div class="tx"><b>Keep the window ready</b><span>Closing hides the window instead, so it opens instantly. Uses more memory while hidden.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.keepReady} onchange={changed} aria-label="Keep the window ready" /></div></div>{/if}
      <div class="srow"><div class="tx"><b>Open on</b><span>The screen TimeStack shows when it starts.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.startView} onchange={changed} aria-label="Open on"><option value="today">Today</option><option value="calendar">Calendar</option><option value="mail">Mail</option></select></div></div>
    </div>
    <div class="sgroup"><h3>Help</h3>
      <div class="srow"><div class="tx"><b>Show tips</b><span>A short tip on each page the first time you open it.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.showTips} onchange={changed} aria-label="Show tips" /></div></div>
      {#if app.settings.tipsSeen.length}<div class="srow"><div class="tx"><b>Show the tips again</b><span>{app.settings.tipsSeen.length === 1 ? '1 tip is closed.' : `${app.settings.tipsSeen.length} tips are closed.`}</span></div><div class="ctl"><button class="btn" onclick={() => { app.settings.tipsSeen = []; app.settings.showTips = true; changed(); toast('The tips show again.'); }}>Show again</button></div></div>{/if}
      <div class="srow"><div class="tx"><b>Keyboard shortcuts</b><span>Press ? or Ctrl+/ on any page.</span></div><div class="ctl"><button class="btn" onclick={() => { app.dialog = { kind: 'shortcuts' }; }}>Show shortcuts</button></div></div>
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
      {#if app.store}<div class="srow"><div class="tx"><b>Widgets card</b><span>Open Widgets (Win+W), choose Add widgets, then TimeStack: Today. It shows what is next today, with Today and New event buttons.</span></div></div>
      {:else}<div class="notyet"><Icon name="info" size={14} /><span>A Widgets card (Win+W) comes with TimeStack from the Microsoft Store. This copy is from GitHub; the tray icon shows what is next instead.</span></div>{/if}
    </div>
  {:else if app.section === 'appearance'}
    <h2>Appearance</h2><p class="sintro">Personalize the look of TimeStack. Changes apply immediately. For space colors, see <button class="linkbtn" onclick={() => go('spaces')}>Spaces</button>.</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>Theme</b><span>Follow Windows, or always light or dark.</span></div><div class="ctl"><div class="seg" role="group" aria-label="Theme">{#each [['system', 'Windows setting'], ['light', 'Light'], ['dark', 'Dark']] as [v, l] (v)}<button type="button" aria-pressed={S.theme === v} onclick={() => { app.settings.theme = v as typeof S.theme; changed(); }}>{l}</button>{/each}</div></div></div>
      {#if S.theme !== 'light'}<div class="srow"><div class="tx"><b>Black background</b><span>Pure black instead of dark gray when the theme is dark. Saves power on OLED screens.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.black} onchange={changed} aria-label="Black background" /></div></div>{/if}
      <div class="srow"><div class="tx"><b>Accent color</b><span>Highlights primary actions, selections, today’s date and progress.</span></div><div class="ctl"><div class="accents"><button type="button" class="def" aria-pressed={!S.accent} onclick={() => { app.settings.accent = ''; changed(); }}>Windows blue</button>{#each PALETTE.filter((c) => c !== '#0F6CBD' && c !== '#7A7574') as c (c)}<button type="button" class="sw" style="background:{c}" aria-label="Accent {c}" aria-pressed={S.accent === c} onclick={() => { app.settings.accent = c; changed(); }}></button>{/each}</div></div></div>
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
    <h2>Privacy and security</h2><p class="sintro">Control access to your data on this PC.</p>
    <div class="sgroup"><h3>App lock</h3>
      <div class="srow"><div class="tx"><b>Lock TimeStack</b><span>{lockAvailable ? 'Ask for Windows Hello (your PIN, fingerprint or face) before the window shows anything: when it opens, after it was hidden, and after a time away. Reminders still arrive.' : 'Needs Windows Hello. Set up a PIN, fingerprint or face in Windows Settings › Accounts › Sign-in options.'}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" checked={S.appLock} disabled={lockBusy || (!lockAvailable && !S.appLock)} onchange={(e) => setLock((e.target as HTMLInputElement).checked, e.target as HTMLInputElement)} aria-label="Lock TimeStack" /></div></div>
      {#if S.appLock}
        <div class="srow"><div class="tx"><b>Lock after</b><span>Counts time without keyboard or mouse activity in TimeStack.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.lockAfter} onchange={() => { changed(); void settingsSaved(); }} aria-label="Lock after">{#each [[1, '1 minute'], [5, '5 minutes'], [15, '15 minutes'], [30, '30 minutes'], [60, '1 hour'], [0, 'Only when the window opens']] as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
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
      <div class="srow"><div class="tx"><b>Text size</b><span>Scales text and controls throughout TimeStack.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.textSize} onchange={changed} aria-label="Text size">{#each [100, 110, 125, 150, 175, 200] as n (n)}<option value={n}>{n} %</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Reduce motion</b><span>Replaces sliding and fading effects with instant changes.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.reduceMotion} onchange={changed} aria-label="Reduce motion" /></div></div>
      <div class="srow"><div class="tx"><b>Stronger borders</b><span>Makes cards, rows and buttons easier to tell apart.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.strongBorders} onchange={changed} aria-label="Stronger borders" /></div></div>
      <div class="srow"><div class="tx"><b>Underline links</b></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.underlineLinks} onchange={changed} aria-label="Underline links" /></div></div>
    </div>
  {:else if app.section === 'lang'}
    <h2>{tr('Language and time')}</h2><p class="sintro">{tr('Set the language of TimeStack and your preferred date and time formats.')}</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>{tr('Language')}</b><span>{tr('English (United States) is the original. The other languages are previews.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.lang} onchange={pickLanguage} aria-label={tr('Language')}>
        <option value="system">{tr('Windows language ({language})', { language: languageOf(resolveLanguage('system')).name })}</option>
        {#each LANGUAGES as l (l.id)}<option value={l.id} lang={l.id}>{l.name}{l.id === 'en-US' ? '' : ` · ${l.english}`}{l.preview ? ` · ${tr('Preview')}` : ''}</option>{/each}
      </select></div></div>
      {#if i18n.lang !== 'en-US'}
        <div class="notyet langnote" role="note"><Icon name="info" size={14} /><span><span>{tr(NOTICE)}</span>{#if tr(NOTICE) !== NOTICE}<span class="en" lang="en-US" dir="ltr">{NOTICE}</span>{/if}<button type="button" class="linkbtn" onclick={() => reportProblem('Settings › Language and time')}>{tr('Report a translation problem')}</button></span></div>
      {/if}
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
    <div class="sgroup"><h3>Email</h3>
      <div class="srow"><div class="tx"><b>New email</b><span>Emails that arrive close together become one notification, such as “5 new emails”. A longer time means fewer interruptions.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.mailEvery} onchange={changed} aria-label="New email">{#each MAIL_EVERY as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
      {@render more('notice-mail', 'Get notifications for all email, only people, or none.')}
    </div>
    <div class="sgroup"><h3>Do not disturb</h3>
      <div class="srow"><div class="tx"><b>Do not disturb hours</b><span>{S.quiet ? `No notifications from ${t(S.quietFrom * 60)} to ${t(S.quietTo * 60)}.` : 'Turn on to pick the hours.'}</span></div><div class="ctl">
        {#if S.quiet}<select class="ssel" bind:value={app.settings.quietFrom} onchange={changed} aria-label="Do not disturb from">{#each Array.from({ length: 24 }, (_, i) => i) as h (h)}<option value={h}>{t(h * 60)}</option>{/each}</select><span style="color:var(--muted);font-size:12.5px">to</span><select class="ssel" bind:value={app.settings.quietTo} onchange={changed} aria-label="Do not disturb until">{#each Array.from({ length: 24 }, (_, i) => i) as h (h)}<option value={h}>{t(h * 60)}</option>{/each}</select>{/if}
        <input type="checkbox" class="switch" role="switch" bind:checked={app.settings.quiet} onchange={changed} aria-label="Do not disturb hours" /></div></div>
    </div>
    <div class="sgroup"><h3>Sound</h3>
      <div class="srow"><div class="tx"><b>Notification sounds</b><span>When off, notifications show without a sound.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.sound} onchange={changed} aria-label="Notification sounds" /></div></div>
      {@render more('notice-sounds', 'Give reminders, email and other notifications a sound from Windows or your own.')}
      <div class="srow"><div class="tx"><b>Try it</b><span>Shows a sample reminder the way Windows will.</span></div><div class="ctl"><button type="button" class="btn" onclick={() => backend.testReminder().then(() => toast('Sent a test reminder.')).catch(fail)}>Send a test reminder</button></div></div>
    </div>
  {:else if app.section === 'spaces'}
    <h2>Spaces</h2>
    <SpaceEditor text="Spaces split your calendars, mail and reminders into parts of your life. A space’s color is used for its events, dots and icons. Switch space at the top of the window, or with the keys 1 to 9 (0 shows all)." />
  {:else if app.section === 'accounts'}
    <h2>Accounts</h2>
    <PageBar text="Connect your calendars and mail. Calendars sync every 2 minutes, and calendar links every hour." add="Add account" onadd={() => { app.dialog = { kind: 'account' }; }} />
    {#if app.accounts.length}<div class="sgroup"><h3>Sync</h3>
      <div class="srow"><div class="tx"><b>Status</b><span>{acctSummary}</span></div><div class="ctl"><Status tone={acctTone[0]} label={acctTone[1]} busy={syncing || busyNames.length > 0} live /><button type="button" class="btn" disabled={syncing} onclick={syncAll}>Sync now</button></div></div>
    </div>{/if}
    {#if leftOver.length}<div class="sgroup"><div class="provnote"><Icon name="info" size={14} /><span>Email of accounts you removed earlier is still on this PC. <button type="button" class="linkbtn" onclick={() => go('storage')}>Review it in Storage</button></span></div></div>{/if}
    <div class="sgroup"><h3 id="acct-list-h">Connected accounts</h3>
      {#if app.accounts.length}<div class="glist" role="list" aria-labelledby="acct-list-h">
      {#each app.accounts as a (a.id)}
        {@const [tone, word] = accountTone(a, syncing || syncingOne.includes(a.id))}
        <div class="srow acct-row" role="listitem" class:bad={tone === 'bad'}>
          <span class="acct-ic {a.space ? 'sp-' + a.space : ''}" title={a.space ? spaceName(a.space) : 'Every space'}><Icon name={a.mail ? 'mail' : a.kind === 'ics' ? 'globe' : 'cal'} size={16} /></span>
          <div class="tx"><b>{a.name}</b><span>{a.kind === 'imap' ? 'Mailbox (IMAP)' : a.kind === 'ics' ? 'Calendar link' : a.kind === 'caldav' ? 'CalDAV' : a.kind === 'google' ? 'Google Calendar' : a.kind === 'microsoft' ? 'Outlook calendar' : a.kind}{a.user ? ' · ' + a.user : ''}{a.login ? ` (signs in as ${a.login})` : ''}{a.aliases?.length ? ` · ${a.aliases.length} other ${a.aliases.length === 1 ? 'address' : 'addresses'}` : ''}</span><span>{a.space ? `${spaceName(a.space)} space` : 'Every space'}{a.synced ? ` · ${a.error ? 'Last synced' : 'Synced'} ${ago(a.synced)}` : ''}{a.manual ? ' · Syncs only when you ask' : ''}</span>{#if a.error}<span class="err-text">{a.error}</span>{/if}{#if a.renew === 'tasks'}<span class="renew-text">Sign in again to keep tasks in step with {tasksOf(a)}. Changes you make here wait on this PC until then. <button type="button" class="linkbtn" disabled={renewing.includes(a.id)} onclick={() => renew(a)}>{renewing.includes(a.id) ? 'Signing in…' : 'Sign in again'}</button></span>{/if}</div>
          <div class="ctl"><Status {tone} label={word} busy={syncing || !!a.syncing || syncingOne.includes(a.id)} /><RowMenu about={a.name} actions={[...(a.kind === 'google' || a.kind === 'microsoft' ? [{ text: 'Sign in again', run: () => { void renew(a); }, off: renewing.includes(a.id) }] : []), { text: 'Sync now', run: () => { void syncOne(a); }, off: syncing || !!a.syncing || syncingOne.includes(a.id) }, a.manual ? { text: 'Sync automatically', run: () => { void setManual(a, false); } } : { text: 'Sync only when I ask', run: () => { void setManual(a, true); } }, ...(a.kind === 'imap' ? [{ text: 'Edit addresses', run: () => { app.dialog = { kind: 'addresses', account: a }; } }] : []), ...(taskSync.includes(a.id) ? [{ text: 'Stop syncing tasks', run: () => stopTaskSync(a.id, a.name) }] : []), { text: 'Remove', danger: true, run: () => removeAccount(a.id, a.name) }]} /></div></div>
      {/each}
      </div>{:else}<EmptyList icon="person" title="No accounts yet" text="Add Google, Microsoft 365 or Outlook.com, iCloud, Fastmail, any mailbox or CalDAV server, a calendar link, or a calendar file." />{/if}
    </div>
    <div class="sgroup"><h3>Tasks</h3>
      <div class="srow"><div class="tx"><b>Import tasks</b><span>Copy open tasks from Google Tasks, Microsoft To Do or Todoist. The originals stay unchanged.</span></div><div class="ctl"><button type="button" class="btn" onclick={() => { app.dialog = { kind: 'tasks' }; }}>Import tasks</button></div></div>
    </div>
    <div class="sgroup"><h3>Calendars</h3>
      {@render more('acct-calendars', `Choose where each calendar’s events appear${tail(app.calendars.length, 'calendar')}`)}
      {@render more('acct-copies', `See a space’s events on your phone, or block the time in another calendar${tail(S.mirrors.length, 'copy', 'copies')}`)}
    </div>
  {:else if app.section === 'calset'}
    <h2>Calendar</h2><p class="sintro">Set defaults for new events, time zones and scheduling.</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>Week starts on</b></div><div class="ctl"><div class="seg" role="group" aria-label="Week starts on">{#each [[1, 'Monday'], [0, 'Sunday'], [6, 'Saturday']] as [v, l] (v)}<button type="button" aria-pressed={S.weekStart === v} onclick={() => { app.settings.weekStart = v as number; changed(); }}>{l}</button>{/each}</div></div></div>
      <div class="srow"><div class="tx"><b>Open the calendar in</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.calView} onchange={changed} aria-label="Calendar view"><option value="last">The view you used last</option><option value="day">Day</option><option value="week">Week</option><option value="month">Month</option><option value="agenda">Agenda</option></select></div></div>
      <div class="srow"><div class="tx"><b>Default event length</b><span>For new events, and for quick add when no length is given.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.evLen} onchange={changed} aria-label="Default event length">{#each [[15, '15 minutes'], [30, '30 minutes'], [45, '45 minutes'], [60, '1 hour'], [90, '1 hour 30 minutes']] as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Second time zone</b><span>A second clock beside the hours of the day and week views.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.tz2} onchange={changed} aria-label="Second time zone"><option value="">Off</option>{#if !zones().includes('UTC')}<option value="UTC">UTC</option>{/if}{#each zones() as z (z)}<option value={z}>{zoneName(z)}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Travel time</b><span>Kept free before a new event that has a place. Each event can change it.</span></div><div class="ctl"><select class="ssel" aria-label="Travel time" value={S.travelDefault ?? 0} onchange={(e) => { app.settings.travelDefault = Number(e.currentTarget.value); changed(); }}>{#each [0, 10, 15, 20, 30, 45, 60] as m (m)}<option value={m}>{m ? `${m} minutes` : 'None'}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Time between events</b><span>Kept free after each event when TimeStack looks for free time, such as for habits, Plan my day and free times in replies.</span></div><div class="ctl"><select class="ssel" aria-label="Time between events" value={S.bufferMin ?? 0} onchange={(e) => { app.settings.bufferMin = Number(e.currentTarget.value); changed(); }}>{#each [0, 5, 10, 15, 30] as m (m)}<option value={m}>{m ? `${m} minutes` : 'None'}</option>{/each}</select></div></div>
    </div>
    <div class="sgroup">
      {@render more('cal-clocks', `Compare local times at a glance on Today${tail((S.clocks ?? []).length, 'clock')}`)}
    </div>
  {:else if app.section === 'mailset'}
    <h2>Mail</h2><p class="sintro">Choose how mail is displayed, sent and organized.</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>Folder counts</b><span>{S.folderCounts === 'unread' ? 'Unread emails only.' : 'Unread and total emails, as in 14 / 41.'}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.folderCounts} onchange={changed} aria-label="Folder counts"><option value="both">Unread and total</option><option value="unread">Unread</option></select></div></div>
      {@render more('mail-searches', (S.savedSearches ?? []).length ? `Shown in the folder pane${tail((S.savedSearches ?? []).length, 'search', 'searches')}` : 'Searches kept under a name, shown in the folder pane.')}
      <div class="srow"><div class="tx"><b>Reading view</b><span>{VIEW_SAID[S.mailView ?? 'stacked']}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.mailView} onchange={changed} aria-label="Reading view"><option value="stacked">Stacked</option><option value="cards">Cards</option><option value="chat">Chat</option></select></div></div>
      <div class="srow"><div class="tx"><b>Block remote images</b><span>Helps prevent senders from tracking when you open their mail. You can load images for one message or a trusted sender.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.blockImages} onchange={changed} aria-label="Block remote images" /></div></div>
      {#if S.blockImages}{@render more('mail-images', `Remote images load automatically${tail((S.imagesFrom ?? []).length, 'sender')}`)}{/if}
      <div class="srow"><div class="tx"><b>Undo send</b><span>Delays delivery so you can cancel after choosing Send.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.undoSecs} onchange={changed} aria-label="Undo send">{#each [0, 5, 10, 20, 30] as v (v)}<option value={v}>{v ? `${v} seconds` : 'Off (sends at once)'}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Mark as read</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.markRead} onchange={changed} aria-label="Mark as read">{#each ['When opened', 'After 3 seconds', 'Never'] as v (v)}<option value={v}>{v}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Remind me if no reply</b><span>Default for new messages. Track them in Waiting for reply and get a notification if no one responds in time.</span></div><div class="ctl"><select class="ssel" aria-label="Remind me if no reply" value={S.followUpDays ?? 0} onchange={(e) => { app.settings.followUpDays = Number(e.currentTarget.value); changed(); }}>{#each [[0, 'Off'], [1, 'After 1 day'], [2, 'After 2 days'], [3, 'After 3 days'], [7, 'After 1 week'], [14, 'After 2 weeks']] as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
    </div>
    <div class="sgroup"><h3>Automatic replies</h3>
      {#if trip && !S.ooo.on}<div class="provnote"><Icon name="travel" size={14} /><span>Away for {trip.title} ({trip.date} to {trip.endDate ?? trip.date})?</span><span class="grow"></span><button class="btn sm" onclick={() => { app.settings.ooo = { ...S.ooo, from: trip.date, to: trip.endDate ?? trip.date }; changed(); }}>Use those dates</button></div>{/if}
      <div class="srow"><div class="tx"><b>Automatic replies</b><span>{S.ooo.on ? `${S.ooo.from ? `From ${S.ooo.from}` : 'On now'}${S.ooo.to ? ` to ${S.ooo.to}` : ' until you turn it off'}. Gmail and Outlook reply from their servers. For IMAP, TimeStack must be running and replies once to each sender.` : 'Let people know when you are away and when to expect a reply.'}</span></div><div class="ctl"><button type="button" class="btn" aria-label="Edit automatic replies" onclick={() => { app.dialog = { kind: 'replies' }; }}>Edit</button><input type="checkbox" class="switch" role="switch" checked={S.ooo.on} onchange={(e) => setReplies({ on: (e.target as HTMLInputElement).checked })} aria-label="Automatic replies" /></div></div>
    </div>
    <div class="sgroup"><h3>More</h3>
      {@render more('mail-rules', `Sort, archive and prioritize new mail automatically${tail(S.mailRules.length, 'rule')}`)}
      {@render more('mail-names', `Personalize how recipients see your messages${tail((S.sigProfiles ?? []).length, 'signature')}`)}
      {@render more('mail-templates', `Reuse messages you send often${tail((S.templates ?? []).length, 'template')}`)}
      {@render more('mail-encryption', 'Protect messages and verify their sender with OpenPGP.')}
    </div>
  {:else if app.section === 'ai'}
    <h2>AI</h2><p class="sintro">Optional AI features: thread summaries, reply drafts, help writing email, a daily brief, dates found in email, and questions about your plans. Use any provider with your own key, or a model running on this PC. Nothing is sent, accepted or moved without your click.</p>
    <div class="sgroup"><div class="srow"><div class="tx"><b>AI features</b><span>Off by default. Every other part of TimeStack works without it.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.aiOn} onchange={changed} aria-label="AI features" /></div></div></div>
    <div class="sgroup"><h3>Provider</h3>
      <div class="srow"><div class="tx"><b>Provider<Help about="Provider" text={HELP.aiProvider} /></b><span>Handles your AI requests. Ollama and LM Studio run on this PC.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.aiProvider} onchange={changed} aria-label="AI provider">{#each PROVIDERS as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select></div></div>
      {#if prov.key}<div class="srow"><div class="tx"><b>{prov.id === 'custom' ? 'API key' : `${prov.short} API key`}</b><span>{hasKey ? 'Set, and kept safe on this PC.' : 'Not set. It is kept safe on this PC.'}</span></div><div class="ctl"><button type="button" class="btn" onclick={() => { app.dialog = { kind: 'aikey', provider: prov.id, name: prov.name, hint: prov.key, again: hasKey }; }}>{hasKey ? 'Change key' : 'Add key'}</button>{#if hasKey}<RowMenu about="the API key" actions={[{ text: 'Remove', danger: true, run: removeKey }]} />{/if}</div></div>{/if}
      <div class="srow aiconn" class:bad={aiTone[0] === 'bad'}><div class="tx"><b>Check connection</b><span role="status" class:err-text={aiTone[0] === 'bad'}><span class="sr">{aiTone[1]}. </span>{aiDetail}</span></div><div class="ctl"><Status tone={aiTone[0]} label={aiTone[1]} busy={aiChecking} /><button class="btn" disabled={aiChecking} onclick={aiCheckNow}>{conn ? 'Check again' : 'Check connection'}</button></div></div>
      {#if prov.url}<div class="srow"><div class="tx"><b>Server address<Help about="Server address" text={prov.local ? HELP.aiUrlLocal : HELP.aiUrlCustom} /></b><span>{prov.local ? 'Where the model server on this PC listens.' : 'The base address of the OpenAI-compatible API.'}</span></div><div class="ctl"><input class="sinput wide" aria-label="Server address" value={S.aiUrl[prov.id] ?? prov.url} onchange={(e) => { app.settings.aiUrl = { ...S.aiUrl, [prov.id]: (e.target as HTMLInputElement).value }; changed(); }} /></div></div>{/if}
      <div class="srow"><div class="tx"><b>Model<Help about="Model" text={prov.id === 'ollama' ? HELP.aiModelOllama : prov.id === 'lmstudio' ? HELP.aiModelLmStudio : HELP.aiModelOnline} /></b><span>{prov.id === 'anthropic' ? 'Claude Opus 5.5 is the default.' : prov.id === 'ollama' ? 'As ollama list shows it, such as qwen3:4b.' : 'Enter a model name from your provider.'}</span></div><div class="ctl"><input class="sinput" aria-label="Model" value={S.aiModel[prov.id] ?? ''} placeholder="Model name" onchange={(e) => { app.settings.aiModel = { ...S.aiModel, [prov.id]: (e.target as HTMLInputElement).value }; changed(); }} /></div></div>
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
    <h2>Storage</h2><p class="sintro">Manage local data and the mail available offline.</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>Database</b><span>{mb(app.dbBytes)} of mail, events, tasks, habits, spaces and settings.</span></div><div class="ctl"><button class="btn" onclick={() => backend.openDataFolder().catch(fail)}>Open folder</button></div></div>
      <div class="srow"><div class="tx"><b>Offline mail</b><span>Sets how far back message text is kept on this PC. Before you choose a longer period, TimeStack estimates the space and data needed to download older mail.</span></div><div class="ctl"><select class="ssel" value={app.settings.offlineMail} onchange={pickOffline} aria-label="Offline mail">{#each OFFLINE as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>Older email</b><span>IMAP and Gmail sync up to 90 days automatically. Download older mail from your Offline mail period only for the mailboxes you choose.</span></div><div class="ctl"><button class="btn" disabled={!mailAccounts().length} onclick={() => (app.dialog = { kind: 'older', period: app.settings.offlineMail })}>Download older email</button></div></div>
      {#each app.older as o (o.account)}
        <div class="srow" role="group" aria-label="Older email of {o.name}"><div class="tx"><b>{o.name}</b><span>{olderText(o)}</span>{#if o.state === 'downloading' && o.total}<div class="prep-bar" role="progressbar" aria-label="Download of the older email of {o.name}" aria-valuemin="0" aria-valuemax={o.total} aria-valuenow={o.done}><i style="width:{Math.min(100, (o.done / o.total) * 100)}%"></i></div>{/if}</div><div class="ctl">{#if o.state !== 'done'}<button class="btn" aria-label="Stop downloading the older email of {o.name}" onclick={() => stopOlder(o)}>Stop</button>{/if}</div></div>
      {/each}
      <div class="srow"><div class="tx"><b>Mail on this PC</b><span>{mailStore ? `${emails(mailStore[0])}, ${mb(mailStore[1])}. Mail older than the offline period keeps its line in the list; its body is removed and read again from the server when opened.` : 'Counting…'}</span></div><div class="ctl"><button class="btn" onclick={freeSpace}>Free up space</button></div></div>
      {#each app.removed.filter((r) => r.deleting) as r (r.account)}
        <div class="srow" role="group" aria-label="Email of {removedName(r)}"><div class="tx"><b>{removedName(r)}</b><span>This account was removed. {emails(r.emails)} left to delete. You can keep using TimeStack.</span></div><div class="ctl"><Status tone="wait" label="Deleting…" busy /></div></div>
      {/each}
      {#if leftOver.length}
        <div class="srow"><div class="tx"><b>Email of removed accounts</b><span>{emails(leftCount)} of {leftNames} {leftCount === 1 ? 'is' : 'are'} still on this PC. Earlier versions kept email when an account was removed.</span></div><div class="ctl"><button type="button" class="btn" onclick={deleteLeftOver}>Delete email</button></div></div>
      {/if}
      <div class="srow"><div class="tx"><b>Download attachments</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.attDl} onchange={changed} aria-label="Download attachments"><option value="opened">When I open them</option><option value="all">All, for offline use</option></select></div></div>
    </div>
  {:else if app.section === 'backup'}
    <h2>Backup and restore</h2><p class="sintro">Protect your settings, spaces, habits and the events kept on this PC. Calendars and mail come back from their accounts.</p>
    <div class="sgroup"><h3>Settings file</h3>
      <p class="sintro" style="margin:0 0 8px">Use the same settings and spaces on another PC. The file does not include passwords or accounts, so sign in again there.</p>
      <div class="srow"><div class="tx"><b>Export settings</b><span>Saves “TimeStack settings” with today’s date in Downloads.</span></div><div class="ctl"><button class="btn" onclick={exportSettings}><Icon name="export" size={14} />Export settings</button></div></div>
      <div class="srow"><div class="tx"><b>Import settings</b><span>Keeps this PC’s own choices, such as start with Windows, the backup folder and the app lock.</span></div><div class="ctl"><label class="btn"><Icon name="import" size={14} />Import settings<input type="file" accept=".json,application/json" aria-label="Settings file" hidden onchange={importSettings} /></label></div></div>
    </div>
    <div class="sgroup"><h3>Password</h3>
      <div class="srow"><div class="tx"><b>Backup password</b><span>{bk?.hasPassword ? 'Set. A backup cannot be opened without its password, so keep it somewhere safe.' : 'Required before your first backup. It encrypts your backups.'}</span></div><div class="ctl"><button type="button" class="btn" disabled={!bk} onclick={() => { app.dialog = { kind: 'backuppass', again: !!bk?.hasPassword }; }}>{bk?.hasPassword ? 'Change password' : 'Set password'}</button></div></div>
    </div>
    <div class="sgroup"><h3>Where</h3>
      <div class="srow"><div class="tx"><b>Backup folder</b><span class="path">{S.backupDir || bk?.dir || ''}</span></div><div class="ctl"><button type="button" class="btn" aria-label="Change the backup folder" disabled={!bk} onclick={() => { app.dialog = { kind: 'backupdir', dir: S.backupDir || bk?.dir || '' }; }}>Change</button></div></div>
      <div class="srow" class:bad={bkTone?.[0] === 'bad'}><div class="tx"><b>Back up now</b><span>{bk?.last ? `Last backup ${new Date(bk.last).toLocaleString('en-US', { dateStyle: 'medium', timeStyle: 'short' })}.` : 'No backup yet.'}</span>{#if backupFailed && !backingUp}<span class="err-text">{backupFailed}</span>{/if}</div><div class="ctl">{#if bkTone}<Status tone={bkTone[0]} label={bkTone[1]} busy={backingUp} live />{/if}<button class="btn primary" disabled={!bk?.hasPassword || backingUp} onclick={backupNow}>{backingUp ? 'Backing up…' : 'Back up now'}</button></div></div>
    </div>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>Back up automatically</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.backupEvery} onchange={changed} aria-label="How often"><option value="daily">Every day</option><option value="weekly">Every week</option></select><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.backupAuto} onchange={changed} aria-label="Back up automatically" /></div></div>
      <div class="srow"><div class="tx"><b>Keep</b><span>Older backups are deleted automatically.</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.backupKeep} onchange={changed} aria-label="Keep backups">{#each [['7', 'The last 7'], ['30', 'The last 30'], ['all', 'All of them']] as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
    </div>
    <div class="sgroup">
      {@render more('backup-restore', `Recover settings, spaces, habits and events saved on this PC${bk ? tail(bk.files.length, 'backup') : ''}`, 'View backups')}
    </div>
  {:else if app.section === 'import'}
    <h2>Import</h2><p class="sintro">Bring in calendars and mail from other apps. Imported email goes to the Archive of the mailbox you choose and stays on this PC.</p>
    <div class="sgroup"><h3>Files</h3>
      <div class="srow"><div class="tx"><b>Calendar (.ics)</b><span>Events from a calendar file, such as one saved from Outlook (File › Save Calendar) or Thunderbird (Events and Tasks › Export).</span></div><div class="ctl"><button class="btn" onclick={() => (app.dialog = { kind: 'account', pick: 'file' })}><Icon name="import" size={14} />Import .ics</button></div></div>
      {#if mailboxes.length}<div class="srow"><div class="tx"><b>Mailbox for imported email</b><span>Also used for Local Folders from Thunderbird.</span></div><div class="ctl"><select class="ssel" aria-label="Import email into" bind:value={importBox}>{#each mailboxes as a (a.id)}<option value={a.id}>{a.name} ({a.user})</option>{/each}</select></div></div>{/if}
      <div class="srow"><div class="tx"><b>Email (.eml, .mbox)</b><span>Single emails (.eml, as Outlook and most apps save them) or whole mailboxes (.mbox).</span></div><div class="ctl">
        {#if mailboxes.length}<label class="btn"><Icon name="import" size={14} />Choose files<input type="file" multiple accept=".eml,.mbox,message/rfc822,application/mbox" aria-label="Email files" hidden onchange={pickMail} /></label>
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
    <div class="sgroup"><div class="abouthd"><span class="logo"><Icon name="cal" size={26} /></span><div class="tx"><b>TimeStack</b><span>Version {app.version} · {app.store ? 'Microsoft Store' : app.version.includes('-') ? 'Preview build' : 'Release'} · Windows 11, 64-bit</span><span>All your calendars and mail, sorted into spaces.</span></div><button class="btn" onclick={() => { app.dialog = { kind: 'whatsnew' }; }}>What’s new</button></div></div>
    <div class="sgroup"><h3>{tr('Translations')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Report a translation problem')}</b><span>{tr('Opens a form on GitHub with the language filled in. Nothing is sent from TimeStack.')}</span></div><div class="ctl"><button class="btn" onclick={() => reportProblem('Settings › About')}>{tr('Report')}</button></div></div>
    </div>
    {#if !app.store}<div class="sgroup"><h3>Microsoft Store</h3>
      <div class="banner assist" role="group" aria-label="TimeStack in the Microsoft Store"><span class="ic"><Icon name="download" size={18} /></span><div class="tx"><b>Get TimeStack from the Microsoft Store</b><span>New releases are available there first, and the Store keeps TimeStack up to date. Your purchase supports its development. The Store version requires Windows 11.</span></div><button type="button" class="btn primary" onclick={() => open(STORE)}><Icon name="ext" size={14} />View in Microsoft Store</button></div>
      <div class="srow"><div class="tx"><b>Switch to the Microsoft Store version</b><span>It keeps its own data on this PC. The guide shows what you can bring with you and what to check before you uninstall this version. The GitHub version remains free, and preview builds are available only there.</span></div><div class="ctl"><button type="button" class="btn" onclick={() => open(REPO + '/blob/main/docs/SETUP.md#switch-to-the-microsoft-store-version')}><Icon name="ext" size={14} />View guide</button></div></div>
    </div>{/if}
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
      {#if !app.store}<div class="srow"><div class="tx"><b>Buy me a coffee</b><span>This version is free, with every feature.</span></div><div class="ctl"><button class="btn" onclick={() => open(SUPPORT)}><Icon name="heart" size={14} />Support</button></div></div>{/if}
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
