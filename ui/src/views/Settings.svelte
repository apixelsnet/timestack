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
  import { app, showLanguage, matchWindows, emails, fileSize as mb, loadOlder, loadRemoved, removeAccount as removeIt, mailAccounts, OFFLINE, settingsChanged, settingsSaved, toast, fail, saveUi, reloadData, signInAgain, spaceName, tasksOf, contactsOf, hasContacts, loadPeople, loadMail, companionStage, companionColor } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import { resetSample } from '../lib/backend/sample';
  import { applyLook } from '../lib/look';
  import { setReplies } from '../lib/replies';
  import { SECTION_GROUPS, SECTION_NAME, SET_INDEX, SUBPAGES, pageName, PROVIDERS, PALETTE, PRIVACY, REPO, STORE, SUPPORT } from '../lib/settings-index';
  import { fmtT, nowMinutes, zoneName, zones, dayIn } from '../lib/time';
  import { LEADS, DIGESTS, MAIL_EVERY, remindValue, setRemind, digestValue, setDigest } from '../lib/notify';
  import { comboOf, isModifier } from '../lib/keys';
  import { tr, trn, msg, langNow, around, i18n, LANGUAGES, NOTICE, languageOf, resolveLanguage, reportUrl } from '../lib/i18n.svelte';
  import { KEY_DEFAULTS, defaultSettings, type Account, type BackupStatus, type OlderStatus, type RemovedMail, type TbProfile, type Keys, type Tone } from '../lib/types';

  // Feature docs: 03-window-shell, 09-spaces, 12-command-palette, 13-accessibility-and-language, 31-ai, 30-packaging-and-updates
  const S = $derived(app.settings);
  const t = (m: number) => fmtT(m, app.settings.h12);
  // The language shows at once; its notice is under the menu, so the one of the first start is not needed.
  async function pickLanguage() {
    changed();
    await showLanguage(app.settings.lang);
    if (i18n.lang !== 'en-US' && !app.settings.langNoticeSeen.includes(i18n.lang)) { app.settings.langNoticeSeen = [...app.settings.langNoticeSeen, i18n.lang]; changed(); }
  }
  /** Opens the Translation problem form on GitHub; the app sends nothing. */
  const reportProblem = (page: string) => backend.openUrl(reportUrl(page)).catch(fail);
  const changed = () => settingsChanged();
  let body = $state<HTMLElement>();
  const go = (sec: string) => { app.section = sec; app.setq = ''; saveUi(); body?.scrollTo(0, 0); };

  /** " · 5 senders" after a description; nothing for none. */
  const tail = (n: number, text: string) => (n ? ` · ${text}` : '');
  /** The day the date format examples show. */
  const SAMPLE_DAY = new Date(2026, 10, 24);
  const mcpText = $derived(around(tr('Lets AI apps on this PC, such as Claude Desktop, read your agenda and tasks through {command}. Read-only, and only the spaces ticked above.'), 'command'));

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
  const parentName = $derived(sub ? (SUBPAGES[sub.parent] ? tr(SUBPAGES[sub.parent].name) : tr(SECTION_NAME[sub.parent])) : '');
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
      if (await backend.lockVerify()) { app.settings.appLock = true; changed(); await settingsSaved(); toast(tr('App lock is on.')); }
      else { box.checked = false; toast(tr('Windows Hello did not confirm it is you; the lock stays off.')); }
    } catch (e) { box.checked = false; fail(e); } finally { lockBusy = false; }
  }

  // ---------------- keyboard (docs/features/12-command-palette.md)
  const KEY_ROWS: [keyof Keys, string, string][] = [
    ['palette', msg('Command palette'), msg('Search everything or run a command.')],
    ['quick', msg('Quick add'), msg('Add an event or task in plain words, inside TimeStack.')],
    ['global', msg('Quick add from any app'), msg('Works while another app is in front, as long as TimeStack runs in the tray.')],
  ];
  const FIXED: [string, string][] = [[msg('Esc'), msg('Close a dialog or the details pane')], [msg('0 to 9'), msg('Switch space (0 is All)')], [msg('↑ ↓ and Enter'), msg('Move and run in the command palette')]];
  let rec = $state<keyof Keys | null>(null);
  let recMsg = $state('');
  function record(k: keyof Keys) {
    rec = k; recMsg = tr('Press the new keys. Esc cancels.');
    (window as unknown as { __recording?: boolean }).__recording = true;
    const h = (e: KeyboardEvent) => {
      if (isModifier(e)) return;
      e.preventDefault(); e.stopPropagation();
      const stop = () => { window.removeEventListener('keydown', h, true); (window as unknown as { __recording?: boolean }).__recording = false; rec = null; };
      if (e.key === 'Escape') { recMsg = ''; stop(); return; }
      const c = comboOf(e);
      if (k === 'global' && !(e.ctrlKey || e.altKey)) { recMsg = tr('A shortcut for any app needs Ctrl or Alt.'); return; }
      if (/^[0-9]$/.test(c) || c === 'Escape') { recMsg = tr('{key} is already used by TimeStack.', { key: c }); return; }
      const other = (Object.keys(app.settings.keys) as (keyof Keys)[]).find((x) => x !== k && app.settings.keys[x] === c);
      if (other) { recMsg = tr('{key} is already the shortcut for {action}.', { key: c, action: tr(KEY_ROWS.find((r) => r[0] === other)?.[1] ?? '') }); return; }
      app.settings.keys[k] = c; recMsg = ''; stop(); changed();
    };
    window.addEventListener('keydown', h, true);
  }

  // ---------------- AI
  const prov = $derived(PROVIDERS.find((p) => p.id === app.settings.aiProvider) ?? PROVIDERS[0]);
  // ---------------- settings file (docs/features/29-storage-backup-and-import.md)
  async function exportSettings() {
    try { const p = await backend.exportSettings(); toast(tr('Saved {file} in Downloads.', { file: p.split(/[\\/]/).pop() ?? '' })); } catch (e) { fail(e); }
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
      toast(tr('Imported your settings and {spaces}. Sign in to your accounts under Accounts.', { spaces: trn(r.spaces, '{n} space', '{n} spaces') }));
    } catch (x) { fail(x); }
  }
  // ---------------- AI (docs/features/31-ai.md)
  let hasKey = $state(false);
  let aiChecking = $state(false);
  // The last check, as long as the provider, address and model are still the ones it checked.
  const conn = $derived(aiConn());
  const aiTone = $derived<[Tone, string]>(aiChecking ? ['wait', tr('Checking…')] : conn ? (conn.ok ? ['ok', tr('Connected')] : ['bad', tr('Not connected')]) : ['off', tr('Not checked')]);
  const aiDetail = $derived(aiChecking ? tr('Asking the provider about the model…')
    : conn ? (conn.ok ? `${conn.said} ${tr('Checked at {time}.', { time: t(new Date(conn.at).getHours() * 60 + new Date(conn.at).getMinutes()) })}` : conn.said)
    : app.aiConn ? tr('Not checked since the provider, address, model or key changed.') : tr('Sends no email or event: it asks the provider about the model.'));
  let exePath = $state('timestack.exe');
  $effect(() => { const id = app.settings.aiProvider; if (app.section === 'ai' && !app.dialog) void backend.aiHasKey(id).then((h) => (hasKey = h)).catch(() => {}); });
  $effect(() => { if (app.section === 'ai') void backend.programPath().then((p) => (exePath = p)).catch(() => {}); });
  const mcpConfig = $derived(JSON.stringify({ mcpServers: { timestack: { command: exePath, args: ['mcp'] } } }, null, 2));
  function removeKey() {
    const provider = app.settings.aiProvider;
    app.dialog = {
      kind: 'confirm', title: tr('Remove this API key?'), about: prov.name, button: tr('Remove key'), working: tr('Removing…'),
      text: tr('AI features that use this provider stop until you add a key again. The key stays valid at the provider.'),
      run: async () => { await backend.aiKey(provider, ''); app.aiConn = app.aiConn && { ...app.aiConn, sig: '' }; toast(tr('The key is removed.')); },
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
  const errText = (e: unknown) => (typeof e === 'string' ? e : e instanceof Error ? e.message : tr('The check did not succeed.'));

  // ---------------- about
  let check = $state<'idle' | 'checking' | 'done'>('idle');
  let updateSaid = $state('');
  let updateTone = $state<[Tone, string]>(['off', tr('Not checked')]);
  async function checkUpdates() {
    check = 'checking';
    try {
      const offer = await backend.updateCheck();
      if (offer) { app.update = offer; updateSaid = tr('TimeStack {version} is available.', { version: offer.version }); updateTone = ['new', tr('Update available')]; }
      else { updateSaid = tr('TimeStack {version} is up to date.', { version: app.version }); updateTone = ['ok', tr('Up to date')]; }
    } catch (e) { updateSaid = errText(e); updateTone = ['bad', tr('Check failed')]; }
    check = 'done';
  }
  async function resetAll() {
    try {
      await backend.resetSettings();
      app.settings = { ...defaultSettings(), welcomed: true };
      settingsChanged();
      if (app.sample) resetSample();
      applyLook();
      toast(tr('Settings are back to how they started.'));
    } catch (e) { fail(e); }
  }
  const open = (url: string) => { backend.openLink(url).catch(fail); };
  // Reading view (docs/features/14-mail-accounts-and-reading.md)
  const VIEW_SAID = {
    stacked: 'One continuous page with earlier messages collapsed. Messages follow your theme; use the sun button to view one on white.',
    cards: msg('A separate card for each message, with its original formatting on white.'),
    chat: msg('Short messages appear as chat bubbles. Use Open as email for the full message.'),
  };
  const trip = $derived(app.items.find((i) => (i.icon === 'travel' || i.tags.includes('travel')) && i.start === null && i.date >= app.today));
  // ---------------- import (docs/features/29-storage-backup-and-import.md)
  const mailboxes = $derived(app.accounts.filter((a) => a.mail));
  let importBox = $state('');
  $effect(() => { if (!mailboxes.some((a) => a.id === importBox)) importBox = mailboxes[0]?.id ?? ''; });
  let tb = $state<TbProfile[] | null>(null);
  $effect(() => { if (app.section === 'import' && tb === null) void backend.thunderbirdScan().then((p) => (tb = p)).catch(() => (tb = [])); });
  const said = ([added, skipped]: [number, number]) => (skipped ? tr('Imported {emails}; {n} were here already.', { emails: emails(added), n: skipped }) : tr('Imported {emails}.', { emails: emails(added) }));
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
  const bkTone = $derived<[Tone, string] | null>(backingUp ? ['wait', tr('Backing up…')] : backupFailed ? ['bad', tr('Failed')] : bk ? backupTone(bk, S.backupAuto, S.backupEvery) : null);
  async function backupNow() {
    backingUp = true;
    try { const p = await backend.backupNow(); backupFailed = ''; toast(tr('Backed up to {file}.', { file: p.split(/[\\/]/).pop() ?? '' })); await loadBackups(); } catch (e) { backupFailed = errText(e); fail(e); } finally { backingUp = false; }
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
    if (o.state === 'counting') return tr('Counting the email to download…');
    if (o.state === 'downloading') return tr('Downloading {done} of {emails}…', { done: o.done.toLocaleString(langNow()), emails: emails(o.total) });
    if (o.state === 'tomorrow') return tr('About 1 GB was downloaded today. It goes on tomorrow.');
    if (o.state === 'done') return o.failed ? tr('Finished. The server did not send {emails}. Use Download older email to ask again.', { emails: emails(o.failed) }) : tr('Finished.');
    return o.error ? tr('Waiting: {error} TimeStack tries again in about 5 minutes.', { error: o.error }) : tr('Waiting to start…');
  }
  async function stopOlder(o: OlderStatus) {
    try { await backend.mailOlderStop(o.account); await loadOlder(); toast(tr('Stopped. The email already downloaded for {account} stays on this PC.', { account: o.name })); } catch (e) { fail(e); }
  }
  async function freeSpace() {
    try { const n = await backend.mailFreeSpace(); mailStore = await backend.mailStorage(); toast(n ? trn(n, 'Removed the body of {n} older email.', 'Removed the bodies of {n} older emails.') : tr('Nothing to remove.')); } catch (e) { fail(e); }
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
      toast(problem ?? tr('{account} is up to date.', { account: a.name }));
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
      toast(manual ? tr('Automatic sync is off for {account}. Use Sync now to sync it.', { account: a.name }) : tr('Automatic sync is on for {account}.', { account: a.name }), { action: tr('Undo'), fn: () => { void setManual(a, !manual); } });
    } catch (e) { fail(e); }
  }
  async function syncAll() {
    syncing = true;
    try {
      const problems = await backend.syncNow();
      await reloadData();
      // An account already syncing (a long first sync) is not read twice; say so rather than "up to date".
      const busy = app.accounts.filter((a) => a.syncing).map((a) => a.name);
      const still = busy.length ? trn(busy.length, '{names} is still syncing.', '{names} are still syncing.', { names: busy.join(', ') }) : '';
      toast([...problems, still].filter(Boolean).join(' ') || tr('Everything is up to date.'));
    } catch (e) { fail(e); } finally { syncing = false; }
  }
  const busyNames = $derived(app.accounts.filter((a) => a.syncing).map((a) => a.name));
  function removeAccount(id: string, name: string) {
    const mail = app.accounts.find((a) => a.id === id)?.mail;
    app.dialog = {
      kind: 'confirm', title: tr('Remove this account?'), about: name, button: tr('Remove account'), working: tr('Removing…'),
      text: mail
        ? tr('Its calendars and events no longer show here. Its saved sign-in and its email are deleted from this PC, with drafts kept only here and emails waiting to be sent. This cannot be undone. Email you imported from files into it may be only on this PC. Nothing is deleted from the account itself. If you add it again, it syncs from the start.')
        : tr('Its calendars and events no longer show here, and its saved sign-in is deleted from this PC. Nothing is deleted from the account itself. If you add it again, it syncs from the start.'),
      run: async () => { await removeIt(id); toast(mail ? tr('Removed {name}. Its email is being deleted in the background.', { name }) : tr('Removed {name}.', { name })); },
    };
  }
  // ---------------- the email of removed accounts (docs/features/14-mail-accounts-and-reading.md)
  const removedName = (r: RemovedMail) => (r.name && r.address && r.name !== r.address ? `${r.name} (${r.address})` : r.name || r.address || tr('A removed account'));
  const leftOver = $derived(app.removed.filter((r) => !r.deleting));
  // Accounts whose tasks are kept in step (docs/features/21-tasks.md).
  let taskSync = $state<string[]>([]);
  $effect(() => { if (app.section === 'accounts' && !app.dialog) void backend.taskSyncAccounts().then((t) => (taskSync = t)).catch(() => {}); });
  async function stopTaskSync(id: string, name: string) {
    try {
      await backend.stopTaskSync(id);
      taskSync = taskSync.filter((t) => t !== id);
      await reloadData();
      toast(tr('Tasks of {name} are no longer kept in step. They stay here as they are.', { name }));
    } catch (e) { fail(e); }
  }
  async function stopContactSync(a: Account) {
    try {
      await backend.contactSyncStop(a.id);
      await Promise.all([reloadData(), loadPeople()]);
      toast(tr('Contacts of {name} are no longer synced. Everyone stays, here and there.', { name: a.name }));
    } catch (e) { fail(e); }
  }
  const leftCount = $derived(leftOver.reduce((n, r) => n + r.emails, 0));
  const leftNames = $derived(leftOver.map(removedName).join(', '));
  /** Only what is named in the question is deleted, also when more shows by the time of the answer. */
  function deleteLeftOver() {
    const ids = leftOver.map((r) => r.account);
    app.dialog = {
      kind: 'confirm', title: tr('Delete {emails} from this PC?', { emails: emails(leftCount) }), about: leftNames, button: tr('Delete email'), working: tr('Deleting…'),
      text: tr('These accounts were removed, but their email is still on this PC. Their drafts kept only here and emails waiting to be sent are deleted too. This cannot be undone. Email you imported from files may be only on this PC. Nothing is deleted from the accounts themselves.'),
      run: async () => { await backend.mailRemovedDelete(ids); await loadRemoved(); toast(tr('The email is being deleted in the background.')); },
    };
  }
  const needs = $derived(attention());
  const acctBad = $derived(app.accounts.filter((a) => a.error).length);
  const acctTone = $derived<[Tone, string]>(syncing || busyNames.length ? ['wait', tr('Syncing…')] : acctBad ? ['bad', acctBad === app.accounts.length ? tr('Not working') : tr('Problem')] : app.accounts.some((a) => !a.synced) ? ['wait', tr('Not synced yet')] : ['ok', tr('All connected')]);
  const acctSummary = $derived(syncing ? tr('Syncing every account now…') : busyNames.length ? tr('Syncing {names}. A first sync of a large mailbox can take a few minutes.', { names: busyNames.join(', ') }) : acctBad ? `${trn(app.accounts.length, '{bad} of {n} account has a problem.', '{bad} of {n} accounts have a problem.', { bad: acctBad })} ${acctBad === 1 ? tr('The reason is under its name below.') : tr('The reason is under each name below.')}` : app.accounts.some((a) => !a.synced) ? tr('Waiting for the first sync. Sync now starts it.') : trn(app.accounts.length, '{n} account syncs without problems.', '{n} accounts sync without problems.'));
  function ago(ms: number) { const m = Math.round((Date.now() - ms) / 60000); return m < 1 ? tr('just now') : m < 60 ? tr('{n} min ago', { n: m }) : tr('{n} h ago', { n: Math.round(m / 60) }); }
</script>

<nav class="snav" aria-label={tr('Settings sections')}>
  <h2>{tr('Settings')}</h2>
  <div class="ssearch"><Icon name="search" size={14} /><input class="sinput" type="search" placeholder={tr('Find a setting')} aria-label={tr('Find a setting')} autocomplete="off" bind:value={app.setq} /></div>
  {#if app.setq.trim()}
    {#each hits as [l, sec] (l)}<button type="button" class="sres" onclick={() => go(sec)}><span>{tr(l.split(',')[0])}</span><small>{pageName(sec)}</small></button>
    {:else}<div class="sempty">{tr('No setting matches “{text}”.', { text: app.setq })}</div>{/each}
  {:else}
    {#each SECTION_GROUPS as [g, list] (g)}
      {#if g}<div class="sgh">{tr(g)}</div>{:else}<div class="sabout"></div>{/if}
      {#each list as [id, l, icon] (id)}<button type="button" aria-current={top === id} onclick={() => go(id)}><Icon name={icon} size={16} />{tr(l)}{#if needs[id]}<span class="navmark" title={needs[id]}><Icon name="stBad" size={12} /><span class="sr">: {needs[id]}</span></span>{/if}</button>{/each}
    {/each}
  {/if}
</nav>

{#snippet more(id: string, text: string, label = tr('Manage'))}
  <div class="srow"><div class="tx"><b>{tr(SUBPAGES[id].name)}</b><span>{text}</span></div><div class="ctl"><button class="btn" id="open-{id}" aria-label="{label}: {tr(SUBPAGES[id].name)}" onclick={() => go(id)}>{label}</button></div></div>
{/snippet}

<div class="sbody" bind:this={body}>
  {#if sub}
    {#key app.section}<button type="button" class="btn ghost sm sback" aria-label={tr('Back to {page}', { page: parentName })} onclick={back} {@attach focusBack}><Icon name="back" size={14} />{parentName}</button>{/key}
    <h2>{tr(sub.name)}</h2>
    {#key app.section}<Lazy load={PAGES[app.section]} />{/key}
  {:else if app.section === 'general'}
    <h2>{tr('General')}</h2>{@const [a, b] = around(tr('Set up startup, quick add and taskbar shortcuts. For time formats, see {page}.'), 'page')}<p class="sintro">{a}<button class="linkbtn" onclick={() => go('lang')}>{tr('Language and time')}</button>{b}</p>
    <div class="sgroup"><h3>{tr('Startup')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Start with Windows')}</b><span>{tr('TimeStack starts when you sign in to Windows, so reminders arrive from the first minute.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.autostart} onchange={changed} aria-label={tr('Start with Windows')} /></div></div>
      {#if S.autostart}<div class="srow"><div class="tx"><b>{tr('When Windows starts')}</b><span>{tr('The tray takes a few MB and opens the window when you need it.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.startMode} onchange={changed} aria-label={tr('When Windows starts')}><option value="tray">{tr('Start quietly in the tray')}</option><option value="open">{tr('Open the window')}</option></select></div></div>{/if}
      <div class="srow"><div class="tx"><b>{tr('When you close the window')}</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.onClose} onchange={changed} aria-label={tr('When you close the window')}><option value="tray">{tr('Keep running in the tray')}</option><option value="quit">{tr('Quit TimeStack, no reminders')}</option></select></div></div>
      {#if S.onClose === 'tray'}<div class="srow"><div class="tx"><b>{tr('Keep the window ready')}</b><span>{tr('Closing hides the window instead, so it opens instantly. Uses more memory while hidden.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.keepReady} onchange={changed} aria-label={tr('Keep the window ready')} /></div></div>{/if}
      <div class="srow"><div class="tx"><b>{tr('Open on')}</b><span>{tr('The screen TimeStack shows when it starts.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.startView} onchange={changed} aria-label={tr('Open on')}><option value="today">{tr('Today')}</option><option value="calendar">{tr('Calendar')}</option><option value="tasks">{tr('Tasks')}</option><option value="mail">{tr('Mail')}</option></select></div></div>
    </div>
    <div class="sgroup"><h3>{tr('Help')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Show tips')}</b><span>{tr('A short tip on each page the first time you open it.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.showTips} onchange={changed} aria-label={tr('Show tips')} /></div></div>
      {#if app.settings.tipsSeen.length}<div class="srow"><div class="tx"><b>{tr('Show the tips again')}</b><span>{trn(app.settings.tipsSeen.length, '{n} tip is closed.', '{n} tips are closed.')}</span></div><div class="ctl"><button class="btn" onclick={() => { app.settings.tipsSeen = []; app.settings.showTips = true; changed(); toast(tr('The tips show again.')); }}>{tr('Show again')}</button></div></div>{/if}
      <div class="srow"><div class="tx"><b>{tr('Keyboard shortcuts')}</b><span>{tr('Press ? or Ctrl+/ on any page.')}</span></div><div class="ctl"><button class="btn" onclick={() => { app.dialog = { kind: 'shortcuts' }; }}>{tr('Show shortcuts')}</button></div></div>
    </div>
    <div class="sgroup"><h3>{tr('Setup')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Run setup again')}</b><span>{tr('The steps from the first start: spaces, accounts, reminders and backups. Nothing is removed unless you untick a space.')}</span></div><div class="ctl"><button class="btn" onclick={() => { app.settings.welcomed = false; changed(); }}>{tr('Run setup')}</button></div></div>
    </div>
    <div class="sgroup"><h3>{tr('Quick add')}</h3>
      <div class="srow"><div class="tx"><b>{tr('New items go to')}</b><span>{tr('Typing a space, like “gym 7pm #life”, still wins.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.qaSpace} onchange={changed} aria-label={tr('Quick add space')}><option value="active">{tr('The space you are in')}</option>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>{tr('Shortcuts')}</b><span>{tr('Change them under Keyboard.')}</span></div><div class="ctl"><button class="btn" onclick={() => go('keys')}>{tr('Open Keyboard')}</button></div></div>
    </div>
    <div class="sgroup"><h3>{tr('Taskbar and Widgets')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Jump list')}</b><span>{tr('Right-click the TimeStack icon on the taskbar for New event, New email, Today and Start focus.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.jumplist} onchange={changed} aria-label={tr('Jump list')} /></div></div>
      <div class="srow"><div class="tx"><b>{tr('Unread email on the icon')}</b><span>{tr('The number Mail shows, on the TimeStack icon while its window is open.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.taskbarBadge} onchange={changed} aria-label={tr('Unread email on the icon')} /></div></div>
      <div class="srow"><div class="tx"><b>{tr('Focus timer on the icon')}</b><span>{tr('The icon fills up as the focus timer or a break runs.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.taskbarFocus} onchange={changed} aria-label={tr('Focus timer on the icon')} /></div></div>
      {#if app.widgets}<div class="srow"><div class="tx"><b>{tr('Widgets card')}</b><span>{tr('Open Widgets (Win+W), choose Add widgets, then TimeStack: Today. It shows what is next today, with Today and New event buttons.')}</span></div></div>
      {:else if !app.store}<div class="notyet"><Icon name="info" size={14} /><span>{tr('A Widgets card (Win+W) comes with TimeStack from the Microsoft Store. This copy is from GitHub; the tray icon shows what is next instead.')}</span></div>{/if}
    </div>
  {:else if app.section === 'appearance'}
    <h2>{tr('Appearance')}</h2>{@const [a, b] = around(tr('Personalize the look of TimeStack. Changes apply immediately. For space colors, see {page}.'), 'page')}<p class="sintro">{a}<button class="linkbtn" onclick={() => go('spaces')}>{tr('Spaces')}</button>{b}</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>{tr('Theme')}</b><span>{tr('Follow Windows, or always light or dark.')}</span></div><div class="ctl"><div class="seg" role="group" aria-label={tr('Theme')}>{#each [['system', tr('Windows setting')], ['light', tr('Light')], ['dark', tr('Dark')]] as [v, l] (v)}<button type="button" aria-pressed={S.theme === v} onclick={() => { app.settings.theme = v as typeof S.theme; changed(); }}>{l}</button>{/each}</div></div></div>
      {#if S.theme !== 'light'}<div class="srow"><div class="tx"><b>{tr('Black background')}</b><span>{tr('Pure black instead of dark gray when the theme is dark. Saves power on OLED screens.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.black} onchange={changed} aria-label={tr('Black background')} /></div></div>{/if}
      <div class="srow"><div class="tx"><b>{tr('Accent color')}</b><span>{tr('Highlights primary actions, selections, today’s date and progress.')}</span></div><div class="ctl"><div class="accents"><button type="button" class="def" aria-pressed={!S.accent} onclick={() => { app.settings.accent = ''; changed(); }}>{tr('Windows blue')}</button><button type="button" class="def" aria-pressed={S.accent === 'windows'} title={tr('Uses the accent color chosen in Windows Settings › Personalization › Colors.')} onclick={() => { app.settings.accent = 'windows'; void matchWindows(); changed(); }}>{tr('Match Windows')}</button>{#each PALETTE.filter((c) => c !== '#0F6CBD' && c !== '#7A7574') as c (c)}<button type="button" class="sw" style="background:{c}" aria-label={tr('Accent {color}', { color: c })} aria-pressed={S.accent === c} onclick={() => { app.settings.accent = c; changed(); }}></button>{/each}</div></div></div>
      <div class="srow"><div class="tx"><b>{tr('Density')}</b><span>{tr('Compact fits more on screen.')}</span></div><div class="ctl"><div class="seg" role="group" aria-label={tr('Density')}>{#each [['comfortable', tr('Comfortable')], ['compact', tr('Compact')]] as [v, l] (v)}<button type="button" aria-pressed={S.density === v} onclick={() => { app.settings.density = v as typeof S.density; changed(); }}>{l}</button>{/each}</div></div></div>
    </div>
  {:else if app.section === 'progress'}
    <!-- docs/features/37-progress.md -->
    <h2>{tr('Progress')}</h2><p class="sintro">{tr('Records, milestones, streaks and small moments that show how far you have come. They are worked out on this PC from your own history and never compared with anyone else.')}</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>{tr('Progress features')}</b><span>{S.progress ? tr('Turn off to hide records, milestones, the mosaic, closing the day and the short messages. Streaks then count every missed day.') : tr('Off: streaks count every missed day, and records, milestones, the mosaic and closing the day are hidden.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.progress} onchange={changed} aria-label={tr('Progress features')} /></div></div>
    </div>
    {#if S.progress}
      <div class="sgroup"><h3>{tr('Companion')}</h3>
        <div class="srow"><div class="tx"><b>{tr('Companion')}</b><span>{tr('A pixel friend beside the progress ring. It works with you while the focus timer runs, jumps when something is done, and naps until you start the day or after you close it. Sprout grows from a seed to a bloom with your focus hours.')}</span></div><div class="ctl">{#if S.companion !== 'off'}<Companion kind={S.companion} pose="idle" scale={2} stage={companionStage()} color={companionColor()} />{/if}<select class="ssel" bind:value={app.settings.companion} onchange={changed} aria-label={tr('Companion')}><option value="off">{tr('Off')}</option>{#each KINDS as k (k.id)}<option value={k.id}>{k.name}, {k.what}</option>{/each}</select></div></div>
        {#if S.companion !== 'off'}<div class="srow"><div class="tx"><b>{tr('Show it')}</b><span>{tr('On Today only, or also beside the focus timer at the top of the window while it runs.')}</span></div><div class="ctl"><select class="ssel" value={S.companionBar ? 'bar' : 'today'} onchange={(e) => { app.settings.companionBar = (e.target as HTMLSelectElement).value === 'bar'; changed(); }} aria-label={tr('Show the companion')}><option value="today">{tr('On Today')}</option><option value="bar">{tr('On Today and beside the focus timer')}</option></select></div></div>{/if}
      </div>
      <div class="sgroup"><h3>{tr('Streaks')}</h3>
        <div class="srow"><div class="tx"><b>{tr('Rest days')}</b><span>{tr('Missed days each month that keep a daily streak going; they do not add to it. With rest days on, a weekly habit may also miss one week in four.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.restDays} onchange={changed} aria-label={tr('Rest days')}><option value={0}>{tr('None, every day counts')}</option><option value={1}>{tr('1 a month')}</option><option value={2}>{tr('2 a month')}</option><option value={3}>{tr('3 a month')}</option></select></div></div>
      </div>
      <div class="sgroup"><h3>{tr('Insights')}</h3>
        <div class="srow"><div class="tx"><b>{tr('Records and milestones')}</b><span>{tr('Your bests and the milestones you earned, on Insights, and a short message when you set a new one.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.records} onchange={changed} aria-label={tr('Records and milestones')} /></div></div>
        <div class="srow"><div class="tx"><b>{tr('Mosaic')}</b><span>{tr('On Insights, a colored tile for every 25 minutes of focus, every task done and every habit logged.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.mosaic} onchange={changed} aria-label={tr('Mosaic')} /></div></div>
      </div>
      <div class="sgroup"><h3>{tr('Today')}</h3>
        <div class="srow"><div class="tx"><b>{tr('Close the day')}</b><span>{tr('From this time, Today shows what got done and offers to move open tasks to tomorrow.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.dayClose} onchange={changed} aria-label={tr('Close the day')}><option value="">{tr('Never')}</option>{#each Array.from({ length: 13 }, (_, i) => 960 + i * 30) as m (m)}<option value={`${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`}>{t(m)}</option>{/each}</select></div></div>
        <div class="srow"><div class="tx"><b>{tr('Celebrations')}</b><span>{tr('A short message when everything for today is done, a habit’s week is met, or the inbox is empty.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.celebrate} onchange={changed} aria-label={tr('Celebrations')} /></div></div>
      </div>
    {/if}
  {:else if app.section === 'privacy'}
    <h2>{tr('Privacy and security')}</h2><p class="sintro">{tr('Control access to your data on this PC.')}</p>
    <div class="sgroup"><h3>{tr('App lock')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Lock TimeStack')}</b><span>{lockAvailable ? tr('Ask for Windows Hello (your PIN, fingerprint or face) before the window shows anything: when it opens, after it was hidden, and after a time away. Reminders still arrive.') : tr('Needs Windows Hello. Set up a PIN, fingerprint or face in Windows Settings › Accounts › Sign-in options.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" checked={S.appLock} disabled={lockBusy || (!lockAvailable && !S.appLock)} onchange={(e) => setLock((e.target as HTMLInputElement).checked, e.target as HTMLInputElement)} aria-label={tr('Lock TimeStack')} /></div></div>
      {#if S.appLock}
        <div class="srow"><div class="tx"><b>{tr('Lock after')}</b><span>{tr('Counts time without keyboard or mouse activity in TimeStack.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.lockAfter} onchange={() => { changed(); void settingsSaved(); }} aria-label={tr('Lock after')}>{#each [[1, tr('1 minute')], [5, tr('5 minutes')], [15, tr('15 minutes')], [30, tr('30 minutes')], [60, tr('1 hour')], [0, tr('Only when the window opens')]] as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
        <div class="srow"><div class="tx"><b>{tr('Lock now')}</b><span>{tr('Also locks when you close the window to the tray.')}</span></div><div class="ctl"><button class="btn" onclick={() => settingsSaved().then(() => backend.lockNow()).catch(fail)}><Icon name="lock" size={14} />{tr('Lock now')}</button></div></div>
      {/if}
    </div>
    <div class="sgroup"><h3>{tr('Data on this PC')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Encryption')}</b><span>{app.encrypted ? tr('Your events, tasks, mail and settings on this PC are encrypted. A copy of them cannot be read on another PC.') : app.portable ? tr('Not encrypted: this is a portable copy, made to be carried to other PCs, and the key would stay behind on this one. Install TimeStack to have it encrypted.') : tr('Not encrypted yet. TimeStack encrypts your data the next time it starts.')}</span></div><div class="ctl"><Status tone={app.encrypted ? 'ok' : 'wait'} label={app.encrypted ? tr('Encrypted') : tr('Not encrypted')} /></div></div>
      <div class="srow"><div class="tx"><b>{tr('Passwords and keys')}</b><span>{tr('Account passwords, sign-in tokens, AI keys and the backup password are protected by Windows and sent only over encrypted connections.')}</span></div></div>
      <div class="provnote"><Icon name="info" size={14} /><span>{tr('To move to a new PC, use Export settings and a backup under Backup and restore.')}</span></div>
    </div>
  {:else if app.section === 'access'}
    <h2>{tr('Accessibility')}</h2><p class="sintro">{tr('TimeStack follows Windows contrast themes. These make it easier to read and use.')}</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>{tr('Text size')}</b><span>{tr('Scales text and controls throughout TimeStack.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.textSize} onchange={changed} aria-label={tr('Text size')}>{#each [100, 110, 125, 150, 175, 200] as n (n)}<option value={n}>{n} %</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>{tr('Reduce motion')}</b><span>{tr('Replaces sliding and fading effects with instant changes.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.reduceMotion} onchange={changed} aria-label={tr('Reduce motion')} /></div></div>
      <div class="srow"><div class="tx"><b>{tr('Stronger borders')}</b><span>{tr('Makes cards, rows and buttons easier to tell apart.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.strongBorders} onchange={changed} aria-label={tr('Stronger borders')} /></div></div>
      <div class="srow"><div class="tx"><b>{tr('Underline links')}</b></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.underlineLinks} onchange={changed} aria-label={tr('Underline links')} /></div></div>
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
      <div class="srow"><div class="tx"><b>{tr('Time format')}</b><span>{tr('Now: {time}', { time: t(nowMinutes()) })}</span></div><div class="ctl"><div class="seg" role="group" aria-label={tr('Time format')}>{#each [[false, msg('24-hour')], [true, msg('12-hour')]] as [v, l] (l)}<button type="button" aria-pressed={S.h12 === v} onclick={() => { app.settings.h12 = v as boolean; changed(); }}>{tr(l as string)}</button>{/each}</div></div></div>
      <div class="srow"><div class="tx"><b>{tr('Date format')}</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.dateFmt} onchange={changed} aria-label={tr('Date format')}><option value="us">{dayIn('us', SAMPLE_DAY)}</option><option value="eu">{dayIn('eu', SAMPLE_DAY)}</option><option value="iso">{dayIn('iso', SAMPLE_DAY)}</option></select></div></div>
      <div class="srow"><div class="tx"><b>{tr('First day of the week')}</b></div><div class="ctl"><div class="seg" role="group" aria-label={tr('Week starts on')}>{#each [[1, tr('Monday')], [0, tr('Sunday')], [6, tr('Saturday')]] as [v, l] (v)}<button type="button" aria-pressed={S.weekStart === v} onclick={() => { app.settings.weekStart = v as number; changed(); }}>{l}</button>{/each}</div></div></div>
    </div>
  {:else if app.section === 'keys'}
    <h2>{tr('Keyboard')}</h2><p class="sintro">{tr('Click a shortcut, then press the new keys.')}</p>
    <div class="sgroup">
      {#each KEY_ROWS as [k, l, d] (k)}
        <div class="srow"><div class="tx"><b>{l}</b><span>{rec === k ? recMsg : d}</span></div><div class="ctl">
          <span class="kbds">{#each app.settings.keys[k].split('+') as p, i (i)}{#if i}+{/if}<span class="kbd">{p}</span>{/each}</span>
          <button class="btn" onclick={() => record(k)} aria-pressed={rec === k}>{rec === k ? tr('Recording…') : tr('Change')}</button></div></div>
      {/each}
      {#if recMsg && !rec}<div class="smsg">{recMsg}</div>{/if}
      <div class="srow"><div class="tx"><b>{tr('Reset shortcuts')}</b></div><div class="ctl"><button class="btn" onclick={() => { app.settings.keys = { ...KEY_DEFAULTS }; changed(); toast(tr('Shortcuts reset.')); }}>{tr('Reset')}</button></div></div>
    </div>
    <table class="stbl"><thead><tr><th>{tr('Key')}</th><th>{tr('What it does')}</th></tr></thead><tbody>{#each FIXED as [k, d] (k)}<tr><td><span class="kbd">{k}</span></td><td>{d}</td></tr>{/each}</tbody></table>
  {:else if app.section === 'notifications'}
    <h2>{tr('Notifications')}</h2><p class="sintro">{tr('TimeStack uses Windows notifications, so the Windows notification settings apply too.')}</p>
    <div class="sgroup"><h3>{tr('Events')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Event reminders')}</b><span>{tr('A notification before each event, with Snooze and, for calls, Join. Missed while the PC slept: shown for 10 minutes after.')}</span></div><div class="ctl"><select class="ssel" value={remindValue(S)} onchange={(e) => { setRemind(app.settings, Number((e.target as HTMLSelectElement).value)); changed(); }} aria-label={tr('Event reminders')}>{#each LEADS as [v, l] (v)}<option value={v}>{tr(l)}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>{tr('Morning digest')}</b><span>{tr('Today across every space, as one notification.')}</span></div><div class="ctl"><select class="ssel" value={digestValue(S)} onchange={(e) => { setDigest(app.settings, (e.target as HTMLSelectElement).value); changed(); }} aria-label={tr('Morning digest')}>{#each DIGESTS as [v, l] (v)}<option value={v}>{tr(l)}</option>{/each}</select></div></div>
    </div>
    <div class="sgroup"><h3>{tr('Email')}</h3>
      <div class="srow"><div class="tx"><b>{tr('New email')}</b><span>{tr('Emails that arrive close together become one notification, such as “5 new emails”. A longer time means fewer interruptions.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.mailEvery} onchange={changed} aria-label={tr('New email')}>{#each MAIL_EVERY as [v, l] (v)}<option value={v}>{tr(l)}</option>{/each}</select></div></div>
      {@render more('notice-mail', tr('Get notifications for all email, only people, or none.'))}
    </div>
    <div class="sgroup"><h3>{tr('Do not disturb')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Do not disturb hours')}</b><span>{S.quiet ? tr('No notifications from {from} to {to}.', { from: t(S.quietFrom * 60), to: t(S.quietTo * 60) }) : tr('Turn on to pick the hours.')}</span></div><div class="ctl">
        {#if S.quiet}<select class="ssel" bind:value={app.settings.quietFrom} onchange={changed} aria-label={tr('Do not disturb from')}>{#each Array.from({ length: 24 }, (_, i) => i) as h (h)}<option value={h}>{t(h * 60)}</option>{/each}</select><span style="color:var(--muted);font-size:13px">{tr('to')}</span><select class="ssel" bind:value={app.settings.quietTo} onchange={changed} aria-label={tr('Do not disturb until')}>{#each Array.from({ length: 24 }, (_, i) => i) as h (h)}<option value={h}>{t(h * 60)}</option>{/each}</select>{/if}
        <input type="checkbox" class="switch" role="switch" bind:checked={app.settings.quiet} onchange={changed} aria-label={tr('Do not disturb hours')} /></div></div>
    </div>
    <div class="sgroup"><h3>{tr('Sound')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Notification sounds')}</b><span>{tr('When off, notifications show without a sound.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.sound} onchange={changed} aria-label={tr('Notification sounds')} /></div></div>
      {@render more('notice-sounds', tr('Give reminders, email and other notifications a sound from Windows or your own.'))}
      <div class="srow"><div class="tx"><b>{tr('Try it')}</b><span>{tr('Shows a sample reminder the way Windows will.')}</span></div><div class="ctl"><button type="button" class="btn" onclick={() => backend.testReminder().then(() => toast(tr('Sent a test reminder.'))).catch(fail)}>{tr('Send a test reminder')}</button></div></div>
    </div>
  {:else if app.section === 'spaces'}
    <h2>{tr('Spaces')}</h2>
    <SpaceEditor text={tr('Spaces split your calendars, mail and reminders into parts of your life. A space’s color is used for its events, dots and icons. Switch space at the top of the window, or with the keys 1 to 9 (0 shows all).')} />
  {:else if app.section === 'accounts'}
    <h2>{tr('Accounts')}</h2>
    <PageBar text={tr('Connect your calendars and mail. Calendars sync every 2 minutes, and calendar links every hour.')} add="Add account" onadd={() => { app.dialog = { kind: 'account' }; }} />
    {#if app.accounts.length}<div class="sgroup"><h3>{tr('Sync')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Status')}</b><span>{acctSummary}</span></div><div class="ctl"><Status tone={acctTone[0]} label={acctTone[1]} busy={syncing || busyNames.length > 0} live /><button type="button" class="btn" disabled={syncing} onclick={syncAll}>{tr('Sync now')}</button></div></div>
    </div>{/if}
    {#if leftOver.length}<div class="sgroup"><div class="provnote"><Icon name="info" size={14} /><span>{tr('Email of accounts you removed earlier is still on this PC.')} <button type="button" class="linkbtn" onclick={() => go('storage')}>{tr('Review it in Storage')}</button></span></div></div>{/if}
    <div class="sgroup"><h3 id="acct-list-h">{tr('Connected accounts')}</h3>
      {#if app.accounts.length}<div class="glist" role="list" aria-labelledby="acct-list-h">
      {#each app.accounts as a (a.id)}
        {@const [tone, word] = accountTone(a, syncing || syncingOne.includes(a.id))}
        <div class="srow acct-row" role="listitem" class:bad={tone === 'bad'}>
          <span class="acct-ic {a.space ? 'sp-' + a.space : ''}" title={a.space ? spaceName(a.space) : tr('Every space')}><Icon name={a.mail ? 'mail' : a.kind === 'ics' ? 'globe' : 'cal'} size={16} /></span>
          <div class="tx"><b>{a.name}</b><span>{a.kind === 'imap' ? tr('Mailbox (IMAP)') : a.kind === 'ics' ? tr('Calendar link') : a.kind === 'caldav' ? 'CalDAV' : a.kind === 'google' ? 'Google Calendar' : a.kind === 'microsoft' ? tr('Outlook calendar') : a.kind}{a.user ? ' · ' + a.user : ''}{a.login ? ' ' + tr('(signs in as {login})', { login: a.login }) : ''}{a.aliases?.length ? ' · ' + trn(a.aliases.length, '{n} other address', '{n} other addresses') : ''}</span><span>{a.space ? tr('{space} space', { space: spaceName(a.space) }) : tr('Every space')}{a.synced ? ' · ' + (a.error ? tr('Last synced {when}', { when: ago(a.synced) }) : tr('Synced {when}', { when: ago(a.synced) })) : ''}{a.manual ? ' · ' + tr('Automatic sync is off') : ''}{a.contacts ? ' · ' + tr('Contacts synced') : ''}</span>{#if a.error}<span class="err-text">{a.error}</span>{/if}{#if a.renew}<span class="renew-text">{a.renew === 'tasks' ? tr('Sign in again to keep tasks in step with {service}. Changes you make here wait on this PC until then.', { service: tasksOf(a) }) : tr('Sign in again to sync contacts with {service}. Changes you make here wait on this PC until then.', { service: contactsOf(a) })} <button type="button" class="linkbtn" disabled={renewing.includes(a.id)} onclick={() => renew(a)}>{renewing.includes(a.id) ? tr('Signing in…') : tr('Sign in again')}</button></span>{/if}</div>
          <div class="ctl"><Status {tone} label={word} busy={syncing || !!a.syncing || syncingOne.includes(a.id)} /><RowMenu about={a.name} actions={[...(a.kind === 'google' || a.kind === 'microsoft' ? [{ text: tr('Sign in again'), run: () => { void renew(a); }, off: renewing.includes(a.id) }] : []), { text: tr('Sync now'), run: () => { void syncOne(a); }, off: syncing || !!a.syncing || syncingOne.includes(a.id) }, a.manual ? { text: tr('Turn on automatic sync'), run: () => { void setManual(a, false); } } : { text: tr('Turn off automatic sync'), run: () => { void setManual(a, true); } }, ...(a.kind === 'imap' ? [{ text: tr('Edit addresses'), run: () => { app.dialog = { kind: 'addresses', account: a }; } }] : []), ...(taskSync.includes(a.id) ? [{ text: tr('Stop syncing tasks'), run: () => stopTaskSync(a.id, a.name) }] : []), ...(a.contacts ? [{ text: tr('Stop syncing contacts'), run: () => { void stopContactSync(a); } }] : hasContacts(a) ? [{ text: tr('Sync contacts'), run: () => { app.dialog = { kind: 'contacts', account: a }; } }] : []), { text: tr('Remove'), danger: true, run: () => removeAccount(a.id, a.name) }]} /></div></div>
      {/each}
      </div>{:else}<EmptyList icon="person" title={tr('No accounts yet')} text={tr('Add Google, Microsoft 365 or Outlook.com, iCloud, Fastmail, any mailbox or CalDAV server, a calendar link, or a calendar file.')} />{/if}
    </div>
    <div class="sgroup"><h3>{tr('Tasks')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Import tasks')}</b><span>{tr('Copy open tasks from Google Tasks, Microsoft To Do or Todoist. The originals stay unchanged.')}</span></div><div class="ctl"><button type="button" class="btn" onclick={() => { app.dialog = { kind: 'tasks' }; }}>{tr('Import tasks')}</button></div></div>
    </div>
    <div class="sgroup"><h3>{tr('Calendars')}</h3>
      {@render more('acct-calendars', tr('Choose where each calendar’s events appear') + tail(app.calendars.length, trn(app.calendars.length, '{n} calendar', '{n} calendars')))}
      {@render more('acct-copies', tr('See a space’s events on your phone, or block the time in another calendar') + tail(S.mirrors.length, trn(S.mirrors.length, '{n} copy', '{n} copies')))}
    </div>
  {:else if app.section === 'calset'}
    <h2>{tr('Calendar')}</h2><p class="sintro">{tr('Set defaults for new events, time zones and scheduling.')}</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>{tr('Week starts on')}</b></div><div class="ctl"><div class="seg" role="group" aria-label={tr('Week starts on')}>{#each [[1, tr('Monday')], [0, tr('Sunday')], [6, tr('Saturday')]] as [v, l] (v)}<button type="button" aria-pressed={S.weekStart === v} onclick={() => { app.settings.weekStart = v as number; changed(); }}>{l}</button>{/each}</div></div></div>
      <div class="srow"><div class="tx"><b>{tr('Open the calendar in')}</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.calView} onchange={changed} aria-label={tr('Calendar view')}><option value="last">{tr('The view you used last')}</option><option value="day">{tr('Day')}</option><option value="week">{tr('Week')}</option><option value="month">{tr('Month')}</option><option value="agenda">{tr('Agenda')}</option></select></div></div>
      <div class="srow"><div class="tx"><b>{tr('Default event length')}</b><span>{tr('For new events, and for quick add when no length is given.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.evLen} onchange={changed} aria-label={tr('Default event length')}>{#each [[15, tr('15 minutes')], [30, tr('30 minutes')], [45, tr('45 minutes')], [60, tr('1 hour')], [90, tr('1 hour 30 minutes')]] as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>{tr('Second time zone')}</b><span>{tr('A second clock beside the hours of the day and week views.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.tz2} onchange={changed} aria-label={tr('Second time zone')}><option value="">{tr('Off')}</option>{#if !zones().includes('UTC')}<option value="UTC">UTC</option>{/if}{#each zones() as z (z)}<option value={z}>{zoneName(z)}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>{tr('Travel time')}</b><span>{tr('Kept free before a new event that has a place. Each event can change it.')}</span></div><div class="ctl"><select class="ssel" aria-label={tr('Travel time')} value={S.travelDefault ?? 0} onchange={(e) => { app.settings.travelDefault = Number(e.currentTarget.value); changed(); }}>{#each [0, 10, 15, 20, 30, 45, 60] as m (m)}<option value={m}>{m ? `${m} minutes` : tr('None')}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>{tr('Time between events')}</b><span>{tr('Kept free after each event when TimeStack looks for free time, such as for habits, Plan my day and free times in replies.')}</span></div><div class="ctl"><select class="ssel" aria-label={tr('Time between events')} value={S.bufferMin ?? 0} onchange={(e) => { app.settings.bufferMin = Number(e.currentTarget.value); changed(); }}>{#each [0, 5, 10, 15, 30] as m (m)}<option value={m}>{m ? `${m} minutes` : tr('None')}</option>{/each}</select></div></div>
    </div>
    <div class="sgroup">
      {@render more('cal-clocks', tr('Compare local times at a glance on Today') + tail((S.clocks ?? []).length, trn((S.clocks ?? []).length, '{n} clock', '{n} clocks')))}
    </div>
  {:else if app.section === 'mailset'}
    <h2>{tr('Mail')}</h2><p class="sintro">{tr('Choose how mail is displayed, sent and organized.')}</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>{tr('Folder counts')}</b><span>{S.folderCounts === 'unread' ? tr('Unread emails only.') : tr('Unread and total emails, as in 14 / 41.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.folderCounts} onchange={changed} aria-label={tr('Folder counts')}><option value="both">{tr('Unread and total')}</option><option value="unread">{tr('Unread')}</option></select></div></div>
      {@render more('mail-searches', (S.savedSearches ?? []).length ? tr('Shown in the folder pane') + tail((S.savedSearches ?? []).length, trn((S.savedSearches ?? []).length, '{n} search', '{n} searches')) : tr('Searches kept under a name, shown in the folder pane.'))}
      <div class="srow"><div class="tx"><b>{tr('Reading view')}</b><span>{VIEW_SAID[S.mailView ?? 'stacked']}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.mailView} onchange={changed} aria-label={tr('Reading view')}><option value="stacked">{tr('Stacked')}</option><option value="cards">{tr('Cards')}</option><option value="chat">{tr('Chat')}</option></select></div></div>
      <div class="srow"><div class="tx"><b>{tr('Block remote images')}</b><span>{tr('Helps prevent senders from tracking when you open their mail. You can load images for one message or a trusted sender.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.blockImages} onchange={changed} aria-label={tr('Block remote images')} /></div></div>
      {#if S.blockImages}{@render more('mail-images', tr('Remote images load automatically') + tail((S.imagesFrom ?? []).length, trn((S.imagesFrom ?? []).length, '{n} sender', '{n} senders')))}{/if}
      <div class="srow"><div class="tx"><b>{tr('Undo send')}</b><span>{tr('Delays delivery so you can cancel after choosing Send.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.undoSecs} onchange={changed} aria-label={tr('Undo send')}>{#each [0, 5, 10, 20, 30] as v (v)}<option value={v}>{v ? `${v} seconds` : tr('Off (sends at once)')}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>{tr('Mark as read')}</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.markRead} onchange={changed} aria-label={tr('Mark as read')}>{#each [msg('When opened'), msg('After 3 seconds'), msg('Never')] as v (v)}<option value={v}>{tr(v)}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>{tr('Remind me if no reply')}</b><span>{tr('Default for new messages. Track them in Waiting for reply and get a notification if no one responds in time.')}</span></div><div class="ctl"><select class="ssel" aria-label={tr('Remind me if no reply')} value={S.followUpDays ?? 0} onchange={(e) => { app.settings.followUpDays = Number(e.currentTarget.value); changed(); }}>{#each [[0, tr('Off')], [1, tr('After 1 day')], [2, tr('After 2 days')], [3, tr('After 3 days')], [7, tr('After 1 week')], [14, tr('After 2 weeks')]] as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
    </div>
    <div class="sgroup"><h3>{tr('Automatic replies')}</h3>
      {#if trip && !S.ooo.on}<div class="provnote"><Icon name="travel" size={14} /><span>{tr('Away for {trip} ({from} to {to})?', { trip: trip.title, from: trip.date, to: trip.endDate ?? trip.date })}</span><span class="grow"></span><button class="btn sm" onclick={() => { app.settings.ooo = { ...S.ooo, from: trip.date, to: trip.endDate ?? trip.date }; changed(); }}>{tr('Use those dates')}</button></div>{/if}
      <div class="srow"><div class="tx"><b>{tr('Automatic replies')}</b><span>{S.ooo.on ? `${S.ooo.from ? (S.ooo.to ? tr('From {from} to {to}.', { from: S.ooo.from, to: S.ooo.to }) : tr('From {from} until you turn it off.', { from: S.ooo.from })) : S.ooo.to ? tr('On now, to {to}.', { to: S.ooo.to }) : tr('On now, until you turn it off.')} ${tr('Gmail and Outlook reply from their servers. For IMAP, TimeStack must be running and replies once to each sender.')}` : tr('Let people know when you are away and when to expect a reply.')}</span></div><div class="ctl"><button type="button" class="btn" aria-label={tr('Edit automatic replies')} onclick={() => { app.dialog = { kind: 'replies' }; }}>{tr('Edit')}</button><input type="checkbox" class="switch" role="switch" checked={S.ooo.on} onchange={(e) => setReplies({ on: (e.target as HTMLInputElement).checked })} aria-label={tr('Automatic replies')} /></div></div>
    </div>
    <div class="sgroup"><h3>{tr('More')}</h3>
      {@render more('mail-rules', tr('Sort, archive and prioritize new mail automatically') + tail(S.mailRules.length, trn(S.mailRules.length, '{n} rule', '{n} rules')))}
      {@render more('mail-names', tr('Personalize how recipients see your messages') + tail((S.sigProfiles ?? []).length, trn((S.sigProfiles ?? []).length, '{n} signature', '{n} signatures')))}
      {@render more('mail-templates', tr('Reuse messages you send often') + tail((S.templates ?? []).length, trn((S.templates ?? []).length, '{n} template', '{n} templates')))}
      {@render more('mail-encryption', tr('Protect messages and verify their sender with OpenPGP.'))}
    </div>
  {:else if app.section === 'ai'}
    <h2>{tr('AI')}</h2><p class="sintro">{tr('Optional AI features: thread summaries, reply drafts, help writing email, a daily brief, dates found in email, and questions about your plans. Use any provider with your own key, or a model running on this PC. Nothing is sent, accepted or moved without your click.')}</p>
    <div class="sgroup"><div class="srow"><div class="tx"><b>{tr('AI features')}</b><span>{tr('Off by default. Every other part of TimeStack works without it.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.aiOn} onchange={changed} aria-label={tr('AI features')} /></div></div></div>
    <div class="sgroup"><h3>{tr('Provider')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Provider')}<Help about={tr('Provider')} text={HELP.aiProvider} /></b><span>{tr('Handles your AI requests. Ollama and LM Studio run on this PC.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.aiProvider} onchange={changed} aria-label={tr('AI provider')}>{#each PROVIDERS as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select></div></div>
      {#if prov.key}<div class="srow"><div class="tx"><b>{prov.id === 'custom' ? tr('API key') : tr('{provider} API key', { provider: prov.short })}</b><span>{hasKey ? tr('Set, and kept safe on this PC.') : tr('Not set. It is kept safe on this PC.')}</span></div><div class="ctl"><button type="button" class="btn" onclick={() => { app.dialog = { kind: 'aikey', provider: prov.id, name: prov.name, hint: prov.key, again: hasKey }; }}>{hasKey ? tr('Change key') : tr('Add key')}</button>{#if hasKey}<RowMenu about={tr('the API key')} actions={[{ text: tr('Remove'), danger: true, run: removeKey }]} />{/if}</div></div>{/if}
      <div class="srow aiconn" class:bad={aiTone[0] === 'bad'}><div class="tx"><b>{tr('Check connection')}</b><span role="status" class:err-text={aiTone[0] === 'bad'}><span class="sr">{aiTone[1]}. </span>{aiDetail}</span></div><div class="ctl"><Status tone={aiTone[0]} label={aiTone[1]} busy={aiChecking} /><button class="btn" disabled={aiChecking} onclick={aiCheckNow}>{conn ? tr('Check again') : tr('Check connection')}</button></div></div>
      {#if prov.url}<div class="srow"><div class="tx"><b>{tr('Server address')}<Help about={tr('Server address')} text={prov.local ? HELP.aiUrlLocal : HELP.aiUrlCustom} /></b><span>{prov.local ? tr('Where the model server on this PC listens.') : tr('The base address of the OpenAI-compatible API.')}</span></div><div class="ctl"><input class="sinput wide" aria-label={tr('Server address')} value={S.aiUrl[prov.id] ?? prov.url} onchange={(e) => { app.settings.aiUrl = { ...S.aiUrl, [prov.id]: (e.target as HTMLInputElement).value }; changed(); }} /></div></div>{/if}
      <div class="srow"><div class="tx"><b>{tr('Model')}<Help about={tr('Model')} text={prov.id === 'ollama' ? HELP.aiModelOllama : prov.id === 'lmstudio' ? HELP.aiModelLmStudio : HELP.aiModelOnline} /></b><span>{prov.id === 'anthropic' ? tr('Claude Opus 5.5 is the default.') : prov.id === 'ollama' ? tr('As ollama list shows it, such as qwen3:4b.') : tr('Enter a model name from your provider.')}</span></div><div class="ctl"><input class="sinput" aria-label={tr('Model')} value={S.aiModel[prov.id] ?? ''} placeholder={tr('Model name')} onchange={(e) => { app.settings.aiModel = { ...S.aiModel, [prov.id]: (e.target as HTMLInputElement).value }; changed(); }} /></div></div>
      <div class="provnote"><Icon name={prov.local ? 'lock' : 'shield'} size={14} /><span>{prov.local ? tr('Runs on this PC through {provider}. Nothing leaves your computer.', { provider: prov.short }) : tr('Requests go to {provider} under your own account and its data terms. Only the item you point at is sent.', { provider: prov.short })}</span>{#if prov.local}<span class="grow"></span><button class="btn sm" onclick={() => open(REPO + '/blob/main/docs/LOCAL-AI.md')}><Icon name="ext" size={14} />{tr('How to set it up')}</button>{/if}</div>
    </div>
    <div class="sgroup"><h3>{tr('Where it can help')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Spaces')}</b><span>{tr('AI only sees mail and events from the spaces ticked here.')}</span></div><div class="ctl"><div class="aispaces">{#each app.spaces as sp (sp.id)}<label><input type="checkbox" checked={S.aiSpaces[sp.id] !== false} onchange={(e) => { app.settings.aiSpaces = { ...S.aiSpaces, [sp.id]: (e.target as HTMLInputElement).checked }; changed(); }} /><span class="dot sp-{sp.id}"></span>{sp.name}</label>{/each}</div></div></div>
      <div class="srow"><div class="tx"><b>{tr('Suggest as I write')}<Help about={tr('Suggest as I write')} text={HELP.aiSuggest} /></b><span>{tr('Without a click: the next few words in gray while you write an email (Tab takes them), reply ideas under an email you open, and what needs you in the inbox. Each kind shows what it sends once first when Show what will be sent is on.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.aiSuggest} onchange={changed} aria-label={tr('Suggest as I write')} /></div></div>
      <div class="srow"><div class="tx"><b>{tr('Suggest how to begin')}</b><span>{tr('In an empty email, a first line in gray from the subject and the email you answer, and the first reply idea in an empty quick reply. Tab takes it. When Show what will be sent is on, the first one waits for Tab.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.aiOpening} onchange={changed} aria-label={tr('Suggest how to begin')} /></div></div>
      <div class="srow"><div class="tx"><b>{tr('Show what will be sent')}</b><span>{tr('The first time each kind of request runs, see exactly what leaves your PC. Off sends every AI request directly.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.aiPreview} onchange={changed} aria-label={tr('Show what will be sent')} /></div></div>
    </div>
    <div class="sgroup"><h3>{tr('Local MCP server')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Local MCP server')}<Help about={tr('Local MCP server')} text={HELP.mcp} /></b><span>{mcpText[0]}<code>timestack mcp</code>{mcpText[1]}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.mcpOn} onchange={changed} aria-label={tr('Local MCP server')} /></div></div>
      {#if app.settings.mcpOn}<div class="srow"><div class="tx"><b>{tr('Add it to your AI app')}</b><span>{tr('In Claude Desktop: Settings › Developer › Edit config, then add:')}</span><pre class="mcpcfg">{mcpConfig}</pre></div><div class="ctl"><button class="btn" onclick={() => navigator.clipboard.writeText(mcpConfig).then(() => toast(tr('Copied.')))}>{tr('Copy')}</button></div></div>{/if}
    </div>
  {:else if app.section === 'storage'}
    <h2>{tr('Storage')}</h2><p class="sintro">{tr('Manage local data and the mail available offline.')}</p>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>{tr('Database')}</b><span>{tr('{size} of mail, events, tasks, habits, spaces and settings.', { size: mb(app.dbBytes) })}</span></div><div class="ctl"><button class="btn" onclick={() => backend.openDataFolder().catch(fail)}>{tr('Open folder')}</button></div></div>
      <div class="srow"><div class="tx"><b>{tr('Offline mail')}</b><span>{tr('Sets how far back message text is kept on this PC. Before you choose a longer period, TimeStack estimates the space and data needed to download older mail.')}</span></div><div class="ctl"><select class="ssel" value={app.settings.offlineMail} onchange={pickOffline} aria-label={tr('Offline mail')}>{#each OFFLINE as [v, l] (v)}<option value={v}>{tr(l)}</option>{/each}</select></div></div>
      <div class="srow"><div class="tx"><b>{tr('Older email')}</b><span>{tr('IMAP and Gmail sync up to 90 days automatically. Download older mail from your Offline mail period only for the mailboxes you choose.')}</span></div><div class="ctl"><button class="btn" disabled={!mailAccounts().length} onclick={() => (app.dialog = { kind: 'older', period: app.settings.offlineMail })}>{tr('Download older email')}</button></div></div>
      {#each app.older as o (o.account)}
        <div class="srow" role="group" aria-label={tr('Older email of {account}', { account: o.name })}><div class="tx"><b>{o.name}</b><span>{olderText(o)}</span>{#if o.state === 'downloading' && o.total}<div class="prep-bar" role="progressbar" aria-label={tr('Download of the older email of {account}', { account: o.name })} aria-valuemin="0" aria-valuemax={o.total} aria-valuenow={o.done}><i style="width:{Math.min(100, (o.done / o.total) * 100)}%"></i></div>{/if}</div><div class="ctl">{#if o.state !== 'done'}<button class="btn" aria-label={tr('Stop downloading the older email of {account}', { account: o.name })} onclick={() => stopOlder(o)}>{tr('Stop')}</button>{/if}</div></div>
      {/each}
      <div class="srow"><div class="tx"><b>{tr('Mail on this PC')}</b><span>{mailStore ? tr('{emails}, {size}. Mail older than the offline period keeps its line in the list; its body is removed and read again from the server when opened.', { emails: emails(mailStore[0]), size: mb(mailStore[1]) }) : tr('Counting…')}</span></div><div class="ctl"><button class="btn" onclick={freeSpace}>{tr('Free up space')}</button></div></div>
      {#each app.removed.filter((r) => r.deleting) as r (r.account)}
        <div class="srow" role="group" aria-label={tr('Email of {account}', { account: removedName(r) })}><div class="tx"><b>{removedName(r)}</b><span>{tr('This account was removed. {emails} left to delete. You can keep using TimeStack.', { emails: emails(r.emails) })}</span></div><div class="ctl"><Status tone="wait" label={tr('Deleting…')} busy /></div></div>
      {/each}
      {#if leftOver.length}
        <div class="srow"><div class="tx"><b>{tr('Email of removed accounts')}</b><span>{trn(leftCount, '{emails} of {names} is still on this PC. Earlier versions kept email when an account was removed.', '{emails} of {names} are still on this PC. Earlier versions kept email when an account was removed.', { emails: emails(leftCount), names: leftNames })}</span></div><div class="ctl"><button type="button" class="btn" onclick={deleteLeftOver}>{tr('Delete email')}</button></div></div>
      {/if}
      <div class="srow"><div class="tx"><b>{tr('Download attachments')}</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.attDl} onchange={changed} aria-label={tr('Download attachments')}><option value="opened">{tr('When I open them')}</option><option value="all">{tr('All, for offline use')}</option></select></div></div>
    </div>
  {:else if app.section === 'backup'}
    <h2>{tr('Backup and restore')}</h2><p class="sintro">{tr('Protect your settings, spaces, habits and the events kept on this PC. Calendars and mail come back from their accounts.')}</p>
    <div class="sgroup"><h3>{tr('Settings file')}</h3>
      <p class="sintro" style="margin:0 0 8px">{tr('Use the same settings and spaces on another PC. The file does not include passwords or accounts, so sign in again there.')}</p>
      <div class="srow"><div class="tx"><b>{tr('Export settings')}</b><span>{tr('Saves “TimeStack settings” with today’s date in Downloads.')}</span></div><div class="ctl"><button class="btn" onclick={exportSettings}><Icon name="export" size={14} />{tr('Export settings')}</button></div></div>
      <div class="srow"><div class="tx"><b>{tr('Import settings')}</b><span>{tr('Keeps this PC’s own choices, such as start with Windows, the backup folder and the app lock.')}</span></div><div class="ctl"><label class="btn"><Icon name="import" size={14} />{tr('Import settings')}<input type="file" accept=".json,application/json" aria-label={tr('Settings file')} hidden onchange={importSettings} /></label></div></div>
    </div>
    <div class="sgroup"><h3>{tr('Password')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Backup password')}</b><span>{bk?.hasPassword ? tr('Set. A backup cannot be opened without its password, so keep it somewhere safe.') : tr('Required before your first backup. It encrypts your backups.')}</span></div><div class="ctl"><button type="button" class="btn" disabled={!bk} onclick={() => { app.dialog = { kind: 'backuppass', again: !!bk?.hasPassword }; }}>{bk?.hasPassword ? tr('Change password') : tr('Set password')}</button></div></div>
    </div>
    <div class="sgroup"><h3>{tr('Where')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Backup folder')}</b><span class="path">{S.backupDir || bk?.dir || ''}</span></div><div class="ctl"><button type="button" class="btn" aria-label={tr('Change the backup folder')} disabled={!bk} onclick={() => { app.dialog = { kind: 'backupdir', dir: S.backupDir || bk?.dir || '' }; }}>{tr('Change')}</button></div></div>
      <div class="srow" class:bad={bkTone?.[0] === 'bad'}><div class="tx"><b>{tr('Back up now')}</b><span>{bk?.last ? tr('Last backup {when}.', { when: new Date(bk.last).toLocaleString(langNow(), { dateStyle: 'medium', timeStyle: 'short', hour12: S.h12 }) }) : tr('No backup yet.')}</span>{#if backupFailed && !backingUp}<span class="err-text">{backupFailed}</span>{/if}</div><div class="ctl">{#if bkTone}<Status tone={bkTone[0]} label={bkTone[1]} busy={backingUp} live />{/if}<button class="btn primary" disabled={!bk?.hasPassword || backingUp} onclick={backupNow}>{backingUp ? tr('Backing up…') : tr('Back up now')}</button></div></div>
    </div>
    <div class="sgroup">
      <div class="srow"><div class="tx"><b>{tr('Back up automatically')}</b></div><div class="ctl"><select class="ssel" bind:value={app.settings.backupEvery} onchange={changed} aria-label={tr('How often')}><option value="daily">{tr('Every day')}</option><option value="weekly">{tr('Every week')}</option></select><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.backupAuto} onchange={changed} aria-label={tr('Back up automatically')} /></div></div>
      <div class="srow"><div class="tx"><b>{tr('Keep')}</b><span>{tr('Older backups are deleted automatically.')}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.backupKeep} onchange={changed} aria-label={tr('Keep backups')}>{#each [['7', tr('The last 7')], ['30', tr('The last 30')], ['all', tr('All of them')]] as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></div></div>
    </div>
    <div class="sgroup">
      {@render more('backup-restore', tr('Recover settings, spaces, habits and events saved on this PC') + (bk ? tail(bk.files.length, trn(bk.files.length, '{n} backup', '{n} backups')) : ''), tr('View backups'))}
    </div>
  {:else if app.section === 'import'}
    <h2>{tr('Import')}</h2><p class="sintro">{tr('Bring in calendars and mail from other apps. Imported email goes to the Archive of the mailbox you choose and stays on this PC.')}</p>
    <div class="sgroup"><h3>{tr('Files')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Calendar (.ics)')}</b><span>{tr('Events from a calendar file, such as one saved from Outlook (File › Save Calendar) or Thunderbird (Events and Tasks › Export).')}</span></div><div class="ctl"><button class="btn" onclick={() => (app.dialog = { kind: 'account', pick: 'file' })}><Icon name="import" size={14} />{tr('Import .ics')}</button></div></div>
      {#if mailboxes.length}<div class="srow"><div class="tx"><b>{tr('Mailbox for imported email')}</b><span>{tr('Also used for Local Folders from Thunderbird.')}</span></div><div class="ctl"><select class="ssel" aria-label={tr('Import email into')} bind:value={importBox}>{#each mailboxes as a (a.id)}<option value={a.id}>{a.name} ({a.user})</option>{/each}</select></div></div>{/if}
      <div class="srow"><div class="tx"><b>{tr('Email (.eml, .mbox)')}</b><span>{tr('Single emails (.eml, as Outlook and most apps save them) or whole mailboxes (.mbox).')}</span></div><div class="ctl">
        {#if mailboxes.length}<label class="btn"><Icon name="import" size={14} />{tr('Choose files')}<input type="file" multiple accept=".eml,.mbox,message/rfc822,application/mbox" aria-label={tr('Email files')} hidden onchange={pickMail} /></label>
        {:else}<span class="muted">{tr('Add a mailbox under Accounts first.')}</span>{/if}</div></div>
    </div>
    <div class="sgroup"><h3>Thunderbird</h3>
      {#if tb === null}<p class="sintro">{tr('Looking for Thunderbird…')}</p>
      {:else if !tb.length}<p class="sintro">{tr('Thunderbird is not set up on this PC.')}</p>
      {:else}{#each tb as p (p.name)}
        {#each p.accounts as a (a.address + a.imap)}<div class="srow"><div class="tx"><b>{a.name}</b><span>{a.address} · {a.imap.replace(/^imaps?:\/\//, '')}</span></div><div class="ctl">{#if app.accounts.some((x) => x.user === a.address)}<span class="muted">{tr('Added')}</span>{:else}<button class="btn" onclick={() => (app.dialog = { kind: 'account', pick: 'imap', mailbox: { name: a.name, address: a.address, imap: a.imap, smtp: a.smtp } })}>{tr('Add mailbox')}</button>{/if}</div></div>{/each}
        {#each p.folders as [name, path, bytes] (path)}<div class="srow"><div class="tx"><b>{tr('Local Folders')} › {name}</b><span>{mb(bytes)}</span></div><div class="ctl"><button class="btn" disabled={!mailboxes.length} onclick={() => importTb(path)}>{tr('Import')}</button></div></div>{/each}
      {/each}
      <div class="provnote"><Icon name="info" size={14} /><span>{tr('Mail on IMAP servers comes in by adding the mailbox; its password is not read from Thunderbird. Local Folders are copied into the Archive of {mailbox}.', { mailbox: mailboxes.find((a) => a.id === importBox)?.name ?? tr('the mailbox chosen above') })}</span></div>{/if}
    </div>
    <div class="sgroup"><h3>Outlook</h3>
      <div class="srow"><div class="tx"><b>{tr('Outlook.com and Microsoft 365')}</b><span>{tr('Mail and calendars come in when you add the account. Nothing needs importing.')}</span></div><div class="ctl"><button class="btn" onclick={() => go('accounts')}>{tr('Accounts')}</button></div></div>
      <div class="provnote"><Icon name="info" size={14} /><span>{tr('Outlook data files (.pst) cannot be read. From classic Outlook, save a calendar as .ics and emails as .eml, then import them above.')}</span></div>
    </div>
  {:else if app.section === 'about'}
    <h2>{tr('About')}</h2>
    <div class="sgroup"><div class="abouthd"><span class="logo"><Icon name="cal" size={26} /></span><div class="tx"><b>TimeStack</b><span>{tr('Version {version}', { version: app.version })} · {app.store ? 'Microsoft Store' : app.version.includes('-') ? tr('Preview build') : tr('Release')} · {tr('Windows 10 and 11, 64-bit')}</span><span>{tr('All your calendars and mail, sorted into spaces.')}</span></div><button class="btn" onclick={() => { app.dialog = { kind: 'whatsnew' }; }}>{tr('What’s new')}</button></div></div>
    <div class="sgroup"><h3>{tr('Translations')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Report a translation problem')}</b><span>{tr('Opens a form on GitHub with the language filled in. Nothing is sent from TimeStack.')}</span></div><div class="ctl"><button class="btn" onclick={() => reportProblem('Settings › About')}>{tr('Report')}</button></div></div>
    </div>
    {#if !app.store}<div class="sgroup"><h3>{'Microsoft Store'}</h3>
      <div class="banner assist" role="group" aria-label={tr('TimeStack in the Microsoft Store')}><span class="ic"><Icon name="download" size={18} /></span><div class="tx"><b>{tr('Get TimeStack from the Microsoft Store')}</b><span>{tr('New releases are available there first, and the Store keeps TimeStack up to date. Your purchase supports its development.')}</span></div><button type="button" class="btn primary" onclick={() => open(STORE)}><Icon name="ext" size={14} />{tr('View in Microsoft Store')}</button></div>
      <div class="srow"><div class="tx"><b>{tr('Switch to the Microsoft Store version')}</b><span>{tr('It keeps its own data on this PC. The guide shows what you can bring with you and what to check before you uninstall this version. The GitHub version remains free, and preview builds are available only there.')}</span></div><div class="ctl"><button type="button" class="btn" onclick={() => open(REPO + '/blob/main/docs/SETUP.md#switch-to-the-microsoft-store-version')}><Icon name="ext" size={14} />{tr('View guide')}</button></div></div>
    </div>{/if}
    {#if app.store}<div class="sgroup"><h3>{tr('Updates')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Updates')}</b><span>{tr('The Microsoft Store keeps TimeStack up to date. Updates never touch your settings, mail or calendars.')}</span></div><div class="ctl"><button class="btn" onclick={() => open('ms-windows-store://downloadsandupdates')}><Icon name="ext" size={14} />{tr('Open the Store')}</button></div></div>
    </div>{:else}
    <div class="sgroup"><h3>{tr('Updates')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Check for updates')}</b><span role="status" class:err-text={check === 'done' && updateTone[0] === 'bad'}>{check === 'checking' ? tr('Checking for updates…') : check === 'done' ? updateSaid : tr('Not checked yet.')}</span></div><div class="ctl"><Status tone={check === 'checking' ? 'wait' : updateTone[0]} label={check === 'checking' ? tr('Checking…') : updateTone[1]} busy={check === 'checking'} /><button type="button" class="btn" disabled={check === 'checking'} onclick={checkUpdates}>{check === 'checking' ? tr('Checking…') : tr('Check for updates')}</button></div></div>
      <div class="srow"><div class="tx"><b>{tr('Automatic updates')}</b><span>{{ ask: tr('TimeStack checks once a day and asks before installing.'), install: tr('TimeStack checks once a day and installs when you are not busy.'), off: tr('No automatic checks. Use Check for updates.') }[S.updates]}</span></div><div class="ctl"><select class="ssel" bind:value={app.settings.updates} onchange={changed} aria-label={tr('Automatic updates')}><option value="ask">{tr('Ask before installing')}</option><option value="install">{tr('Install automatically')}</option><option value="off">{tr('Off')}</option></select></div></div>
      <div class="srow"><div class="tx"><b>{tr('Get preview builds')}</b><span>{tr('Also offer pre-releases, such as 0.2.0-beta.1, before the release. They can have rough edges. A pre-release works on its own copy of your data, so the release you had is not changed; the next release continues from the pre-release’s data.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.beta} onchange={changed} aria-label={tr('Get preview builds')} /></div></div>
      <div class="provnote"><Icon name="shield" size={14} /><span>{tr('Every update is signed. TimeStack checks the signature and the file before installing, and an update never touches your settings, mail or calendars.')}</span></div>
    </div>{/if}
    <div class="sgroup"><h3>{tr('Support TimeStack')}</h3>
      <div class="srow"><div class="tx"><b>{tr('Star on GitHub')}</b><span>{tr('Stars help other people find TimeStack.')}</span></div><div class="ctl"><button class="btn" onclick={() => open(REPO)}><Icon name="starO" size={14} />{tr('Star on GitHub')}</button></div></div>
      {#if !app.store}<div class="srow"><div class="tx"><b>{tr('Buy me a coffee')}</b><span>{tr('This version is free, with every feature.')}</span></div><div class="ctl"><button class="btn" onclick={() => open(SUPPORT)}><Icon name="heart" size={14} />{tr('Support')}</button></div></div>{/if}
      <div class="srow"><div class="tx"><b>{tr('Report a problem or suggest a feature')}</b><span>{tr('Opens a new issue on GitHub. Nothing is sent by itself.')}</span></div><div class="ctl"><button class="btn" onclick={() => open(REPO + '/issues/new/choose')}><Icon name="ext" size={14} />{tr('Open an issue')}</button></div></div>
    </div>
    <div class="sgroup"><h3>{tr('Details')}</h3>
      <div class="srow"><div class="tx"><b>{tr('License')}</b><span>{tr('Free and open source under the Apache License 2.0.')}</span></div><div class="ctl"><button class="btn" onclick={() => open(REPO + '/blob/main/LICENSE')}>{tr('License')}</button></div></div>
      <div class="srow"><div class="tx"><b>{tr('Privacy policy')}</b><span>{tr('What TimeStack reads, keeps and sends, and how to delete it.')}</span></div><div class="ctl"><button class="btn" onclick={() => open(PRIVACY)}><Icon name="ext" size={14} />{tr('Privacy policy')}</button></div></div>
      <div class="srow"><div class="tx"><b>{tr('Your data')}</b><span>{tr('Kept on this PC. No telemetry.')}</span></div><div class="ctl"><button class="btn" onclick={() => backend.openDataFolder().catch(fail)}>{tr('Open folder')}</button></div></div>
      <div class="srow"><div class="tx"><b>{tr('Built with')}</b><span>{tr('Rust, Tauri 2, WebView2 and Svelte.')}</span></div><div class="ctl"></div></div>
      <div class="srow"><div class="tx"><b>{tr('Reset settings')}</b><span>{tr('Put every setting back the way it started. Spaces and events stay.')}</span></div><div class="ctl"><button type="button" class="btn" onclick={resetAll}>{tr('Reset')}</button></div></div>
    </div>
  {/if}
</div>
