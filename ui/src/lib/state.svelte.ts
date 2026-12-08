// The window's state and the actions that change it. Data lives in Rust;
// this keeps what is on screen and asks the backend for the rest.
// Feature doc: docs/features/03-window-shell.md
import { tick as settled } from 'svelte';
import { backend } from './backend';
import { defaultSettings, type Account, type AiDraft, type AiSource, type Calendar, type Countdown, type DoneTask, type DraftIn, type FocusSession, type Habit, type Item, type MailBody, type MailFilter, type MailQuery, type FolderCount, type OwnFolder, type Marked, type Message, type OutboxItem, type RemovedMail, type Nav, type Scope, type Settings, type Space } from './types';
import { addKey, daysBetween, fmtDayKey, fmtDur, keyOf, nowMinutes, parseKey, startOfWeek, todayKey, useDayOrder } from './time';
import { freeGaps } from './day';
import { applyLook } from './look';
import { langNow, msg, setLanguage, tr, trn, useWindowsLanguages } from './i18n.svelte';
import { dailyStreak, focusByDay, habitStreak as habitRun, milestones, records, type ProgressIn, type Unit } from './progress';
import { sproutStage, type Pose } from './companion';
import { blocks } from './mailtools';
import { SECTION_NAME } from './settings-index';
import { parseSearch } from './searchwords';
import type { HabitIn, Slot } from './habits';
import type { NoticeKind, OwnKey, FollowUp, OlderStatus, Person, SigProfile } from './types';

export type CalView = 'day' | 'week' | 'month' | 'agenda';
export interface Toast { msg: string; action?: string; fn?: () => void; n: number }
export type Dialog = { kind: 'habit'; habit: Habit } | { kind: 'countdown'; countdown: Countdown } | { kind: 'account'; pick?: 'google' | 'microsoft' | 'caldav' | 'ics' | 'file' | 'imap'; mailbox?: { name: string; address: string; imap: string; smtp: string } } | { kind: 'delete'; item: Item } | { kind: 'addresses'; account: Account } | { kind: 'older'; period: string } | { kind: 'plan'; habit: Habit } | { kind: 'rule' | 'clock'; at: number | null } | { kind: 'copy' | 'tasks' | 'keyimport' | 'replies' | 'shortcuts' | 'whatsnew' | 'langnotice' } | { kind: 'template'; id: string | null } | { kind: 'keynew'; addresses: string[] } | { kind: 'keycopy'; key: OwnKey } | { kind: 'confirm'; title: string; about: string; text: string; button: string; working: string; run: () => Promise<void> } | { kind: 'restore'; path: string; name: string } | { kind: 'space'; id: string | null } | { kind: 'aikey'; provider: string; name: string; hint: string; again: boolean } | { kind: 'plainsig'; account: string } | { kind: 'backuppass'; again: boolean } | { kind: 'backupdir'; dir: string } | { kind: 'sound'; notice: NoticeKind; name: string; can: boolean; kept: boolean } | { kind: 'folder'; account: string; id: string | null; parent: string | null; name: string } | { kind: 'moveto'; ids: string[]; account: string; folder: string } | { kind: 'search'; id: string | null; name?: string; query?: string } | null;

const UI_KEY = 'timestack-ui';

class AppState {
  loaded = $state(false);
  /** The app lock is locked: only the lock screen shows. */
  locked = $state(false);
  /** The database file is encrypted on disk. */
  encrypted = $state(false);
  /** A portable copy, whose database is left unencrypted. */
  portable = $state(false);
  /** The Microsoft Store copy, which the Store updates. */
  store = $state(false);
  error = $state('');
  version = $state('0.1.0');
  dataDir = $state('');
  dbBytes = $state(0);
  readonly sample = backend.kind === 'sample';
  today = $state(todayKey());
  now = $state(nowMinutes());
  nav = $state<Nav>('today');
  space = $state('all');
  spaces = $state<Space[]>([]);
  calendars = $state<Calendar[]>([]);
  habits = $state<Habit[]>([]);
  countdowns = $state<Countdown[]>([]);
  accounts = $state<Account[]>([]);
  providers = $state({ google: false, microsoft: false });
  settings = $state<Settings>(defaultSettings());
  items = $state<Item[]>([]);
  cal = $state({
    view: 'week' as CalView,
    cursor: todayKey(),
    sel: null as string | null,
    types: ['event', 'task', 'focus', 'email'],
    lens: null as string | null,
    q: '',
    expanded: [] as string[],
    side: false,
  });
  section = $state('general');
  setq = $state('');
  /** The signature being edited, or edited last. */
  sigId = $state('');
  palette = $state<null | 'cmd' | 'quick'>(null);
  quickPrefill = $state('');
  editor = $state<Item | null>(null);
  dialog = $state<Dialog>(null);
  toast = $state<Toast | null>(null);
  update = $state<import('./types').UpdateOffer | null>(null);
  /** The last AI Check connection: for which provider, address and model, and what it said (docs/features/31-ai.md). */
  aiConn = $state<{ sig: string; ok: boolean; said: string; at: number } | null>(null);
  aiPreview = $state<{ kind: string; text: string; resolve: (ok: boolean, always?: boolean) => void } | null>(null);
  focus = $state({ on: false, paused: false, total: 1500, left: 1500, label: '' });
  /** Every focus session; minutes per day are worked out from them (docs/features/37-progress.md). */
  focusSessions = $state<FocusSession[]>([]);
  focusLog = $derived(focusByDay(this.focusSessions));
  /** Every checked-off task; read after the first paint, for records, milestones and the mosaic. */
  doneTasks = $state<DoneTask[]>([]);
  /** Done tasks are read and the milestones seen so far are known. */
  progressReady = $state(false);
  /** The day Today's day close was put away. */
  dayClosed = $state('');
  /** Days of habits not to ask about on Today ("habit id@date"). */
  habitSkips = $state<string[]>([]);
  /** The companion is celebrating something that just happened. */
  cheering = $state(false);
  /** The downloads of older email (docs/features/29-storage-backup-and-import.md). */
  older = $state<OlderStatus[]>([]);
  /** Removed accounts with email on this PC (docs/features/14-mail-accounts-and-reading.md). */
  removed = $state<RemovedMail[]>([]);
  mail = $state({ folder: 'inbox', acct: null as string | null, tallies: [] as FolderCount[], own: [] as OwnFolder[], drag: null as { ids: string[]; accounts: string[] } | null, chips: [] as string[], q: '', sel: null as string | null, open: null as Message | null, list: [] as Message[], counts: {} as Record<string, number>, body: null as MailBody | null, images: [] as string[], needs: [] as Message[], outbox: [] as OutboxItem[], more: false,
    /** The list on screen, and how far Mark all as read is while it runs. */
    key: '', marking: null as { done: number; total: number } | null });
  /** The email being written; `draftId` once it is kept in Drafts (docs/features/15-mail-writing.md). */
  compose = $state<(DraftIn & { title: string; reply?: boolean; draftId?: string }) | null>(null);
  /** Contacts, read when first needed (docs/features/38-contacts.md). */
  people = $state<Person[]>([]);
  peopleRead = $state(false);
  /** A person to open in Contacts. */
  personOpen = $state<string | null>(null);
  /** Emails waiting for a reply (docs/features/39-follow-ups.md). */
  followUps = $state<FollowUp[]>([]);
}

export const app = new AppState();
useDayOrder(() => app.settings.dateFmt ?? 'us');

let askedWindows = false;
/** Shows the window in a language and tells the app, whose tray menu, notifications and sign-in page follow it.
 * "Windows language" (the default) reads the languages chosen in Windows, the same list the app uses. */
export async function showLanguage(setting: string) {
  if (!askedWindows) {
    askedWindows = true;
    useWindowsLanguages(await backend.windowsLanguages().catch(() => []));
  }
  await setLanguage(setting);
  await backend.languageShown(langNow()).catch(() => {});
}
// The browser sample exposes the state so e2e tests can check numbers against the items.
if (app.sample) Object.assign(globalThis, { __timestack: app, __timestackRun: (cmd: string) => runCommand(cmd) });
let range = { from: '', to: '' };

// ------------------------------------------------------------ lookups
export const spaceById = (id: string | null | undefined) => app.spaces.find((s) => s.id === id);
export const spaceName = (id: string | null | undefined) => spaceById(id)?.name ?? tr('Every space');
export const calById = (id: string) => app.calendars.find((c) => c.id === id);
export function spaceOf(it: Item): string { return it.space ?? calById(it.calendar)?.space ?? ''; }
export const inSpace = (sp: string) => app.space === 'all' || !sp || sp === app.space;
export const weekStartKey = (k: string) => keyOf(startOfWeek(parseKey(k), app.settings.weekStart));

export const LENSES: { id: string; name: string; test: (it: Item) => boolean }[] = [
  { id: 'email', name: msg('From email'), test: (it) => it.fromEmail },
  { id: 'deep', name: msg('Deep work'), test: (it) => it.kind === 'focus' },
  { id: 'travel', name: msg('Travel'), test: (it) => it.icon === 'travel' || it.tags.includes('travel') },
  { id: 'evenings', name: msg('Evenings'), test: (it) => it.start !== null && it.start >= 18 * 60 },
];

/** How an item shows: in full, as gray busy time, or not at all. */
export function visibility(it: Item): 'full' | 'busy' | null {
  if (it.notes === 'Held by TimeStack') return null;
  const c = calById(it.calendar);
  if (c && !c.visible) return null;
  const type = it.fromEmail ? 'email' : it.kind;
  if (!app.cal.types.includes(type)) return null;
  if (app.cal.lens) { const l = LENSES.find((x) => x.id === app.cal.lens); if (l && !l.test(it)) return null; }
  if (app.cal.q) { const q = app.cal.q.toLowerCase(); if (!`${it.title} ${it.location}`.toLowerCase().includes(q)) return null; }
  const sp = spaceOf(it);
  if (inSpace(sp)) return 'full';
  if (app.settings.busyOthers && it.start !== null && it.kind !== 'task' && !app.cal.lens && !app.cal.q) return 'busy';
  return null;
}
export const itemsOn = (k: string) => app.items.filter((it) => k >= it.date && k <= (it.endDate ?? it.date));
export const isPast = (it: Item) => (it.endDate ?? it.date) < app.today || (it.date === app.today && it.end !== null && it.end <= app.now);

// ------------------------------------------------------------ toast
let toastTimer: ReturnType<typeof setTimeout> | undefined;
export function toast(msg: string, opt: { action?: string; fn?: () => void } = {}, ms = 4500) {
  clearTimeout(toastTimer);
  app.toast = { msg, ...opt, n: Date.now() };
  toastTimer = setTimeout(() => { app.toast = null; }, ms);
}
/** A progress message: joins the one just shown (such as the day being done and a record) instead of replacing it. */
export function toastMore(msg: string) {
  const t = app.toast;
  if (t && !t.action && Date.now() - t.n < 1500 && !t.msg.includes(msg)) toast(`${t.msg} ${msg}`);
  else toast(msg);
}
export function fail(e: unknown) { toast(typeof e === 'string' ? e : e instanceof Error ? e.message : tr('Something went wrong.')); }

// ------------------------------------------------------------ loading
export async function load() {
  try {
    const b = await backend.bootstrap();
    app.version = b.version;
    app.dataDir = b.dataDir;
    app.dbBytes = b.dbBytes;
    app.encrypted = b.encrypted;
    app.portable = b.portable;
    app.store = b.store;
    app.today = b.today;
    app.settings = { ...defaultSettings(), ...b.settings, keys: { ...defaultSettings().keys, ...(b.settings.keys ?? {}) } };
    app.spaces = b.spaces;
    app.calendars = b.calendars;
    app.habits = b.habits;
    app.countdowns = b.countdowns;
    app.focusSessions = b.focus ?? [];
    app.accounts = b.accounts;
    app.providers = b.providers;
    restoreUi();
    await carryFocusLog();
    app.nav = app.settings.startView;
    if (app.settings.calView !== 'last') app.cal.view = app.settings.calView;
    applyLook();
    // The language's catalog loads with the first data, so the window opens in it.
    await Promise.all([refresh(), showLanguage(app.settings.lang)]);
    app.loaded = true;
    const cmd = backend.startCommand();
    if (cmd) runCommand(cmd);
    backend.onCommand(runCommand);
    backend.onDataChanged(() => { void reloadData(); void loadMail(); });
    // A sync that found nothing new: only the accounts' "Synced" times moved.
    backend.onAccountsChanged(() => { backend.accounts().then((a) => { app.accounts = a; }).catch(() => { /* the next sync tries again */ }); });
  backend.onUpdate((offer) => { app.update = offer; });
    // An email opened meanwhile is marked too, on its own: only the larger work shows its progress.
    backend.onMarking((done, total) => { const now = app.mail.marking; if (now && total >= now.total) app.mail.marking = { done, total }; });
    backend.onOlder(() => void loadOlder());
    void loadOlder();
    backend.onRemoved(() => void loadRemoved());
    void loadRemoved();
    backend.onMail((ev, detail) => {
      void loadMail();
      if (ev === 'sent') toast(tr('Sent.'));
      else toast(tr('Not sent yet: {reason} It tries again in a minute.', { reason: detail }), { action: msg('Show'), fn: showOutbox });
    });
    void loadMail();
    void loadProgress();
    setInterval(tick, 20_000);
  } catch (e) {
    app.error = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('TimeStack could not read its data.');
  }
}

function restoreUi() {
  try {
    const s = JSON.parse(localStorage.getItem(UI_KEY) ?? '{}');
    if (typeof s.space === 'string' && (s.space === 'all' || spaceById(s.space))) app.space = s.space;
    if (['day', 'week', 'month', 'agenda'].includes(s.view)) app.cal.view = s.view;
    // Not one that only another version has, which would show an empty page.
    if (typeof s.section === 'string' && SECTION_NAME[s.section]) app.section = s.section;
    if (s.focusLog && typeof s.focusLog === 'object') oldFocusLog = s.focusLog;
    if (typeof s.dayClosed === 'string') app.dayClosed = s.dayClosed;
    if (Array.isArray(s.habitSkips)) app.habitSkips = s.habitSkips.filter((k: unknown) => typeof k === 'string').slice(-50);
  } catch { /* first start */ }
}
export function saveUi() {
  try { localStorage.setItem(UI_KEY, JSON.stringify({ space: app.space, view: app.cal.view, section: app.section, dayClosed: app.dayClosed, habitSkips: app.habitSkips })); } catch { /* ignore */ }
}

/** Focus minutes per day that earlier versions kept in the window's storage. */
let oldFocusLog: Record<string, number> | null = null;
/** Moves the window's old focus day totals into the database, once. */
async function carryFocusLog() {
  const old = oldFocusLog;
  oldFocusLog = null;
  if (!old) return;
  if (!app.focusSessions.length) {
    // Never in the way of starting: on a failure the old minutes stay in the
    // window's storage, and a day's total is at most the day.
    try {
      for (const [date, minutes] of Object.entries(old).sort()) {
        if (!/^\d{4}-\d{2}-\d{2}$/.test(date) || typeof minutes !== 'number' || !(minutes > 0)) continue;
        const f: FocusSession = { id: await backend.newId(), date, start: null, minutes: Math.min(1440, Math.round(minutes)), label: '', space: null, finished: false };
        await backend.saveFocus(f);
        app.focusSessions.push(f);
      }
    } catch { return; }
  }
  saveUi();
}

function tick() {
  const t = todayKey();
  app.now = nowMinutes();
  if (t !== app.today) { app.today = t; void refresh(); }
}

export function runCommand(cmd: string) {
  if (cmd === 'quick') openQuick('');
  else if (cmd === 'today') app.nav = 'today';
  else if (cmd === 'new-event') {
    app.nav = 'calendar';
    const start = Math.min(Math.max(480, Math.ceil(app.now / 30) * 30), 1410);
    void newItem({ date: app.today, start, end: Math.min(start + app.settings.evLen, 1440) }).then((it) => { app.editor = it; });
  } else if (cmd === 'new-mail') { app.nav = 'mail'; newMail(); }
  else if (cmd === 'update') { void backend.updateStatus().then((s) => { if (s.offer) app.update = s.offer; else { app.nav = 'settings'; app.section = 'about'; } }); }
  else if (cmd === 'focus') { app.nav = 'today'; if (!app.focus.on) startFocus(app.settings.focusMin, ''); }
  else if (cmd === 'followups') { app.nav = 'mail'; mailGo('followups'); }
  else if (cmd === 'contacts') app.nav = 'contacts';
  else if (cmd === 'inbox') showInbox();
  else if (cmd.startsWith('mail:')) { showInbox(); void openMail(cmd.slice(5)).catch(fail); }
  else if (cmd.startsWith('open:')) {
    const id = cmd.slice(5);
    const it = app.items.find((i) => i.id === id || i.series === id);
    if (it) openItem(it.id); else app.nav = 'calendar';
  }
}

/** Shows the whole inbox: what a notification is about can be in any space, and outside the filters. */
export function showInbox() {
  app.nav = 'mail';
  app.space = 'all';
  Object.assign(app.mail, { folder: 'inbox', chips: [], q: '', sel: null, open: null, body: null });
  saveUi();
  void loadMail();
}

/** The provider an account's tasks are kept in step with, by name. */
export function tasksOf(a: Account) { return a.kind === 'microsoft' ? 'Microsoft To Do' : 'Google Tasks'; }

/**
 * Signs an account in again in the browser, keeping it, its calendars and its email; task changes that
 * waited are sent with the sync that follows (docs/features/21-tasks.md).
 */
export async function signInAgain(a: Account) {
  try {
    const still = await backend.signInAgain(a.id);
    await reloadData();
    toast(still ?? (a.user ? tr('Signed in again as {user}. Changes made here are sent to {name} now.', { user: a.user, name: a.name }) : tr('Signed in again. Changes made here are sent to {name} now.', { name: a.name })));
  } catch (e) { fail(e); }
}

/** Reads accounts, calendars and items again, after a sync. */
export async function reloadData() {
  await lastSave;
  const b = await backend.bootstrap();
  app.accounts = b.accounts;
  app.calendars = b.calendars;
  app.dbBytes = b.dbBytes;
  // Spaces, habits, countdowns and settings change too after a restore or a sync from another PC.
  app.spaces = b.spaces;
  app.habits = b.habits;
  app.countdowns = b.countdowns;
  app.focusSessions = b.focus ?? [];
  if (!savePending) app.settings = { ...defaultSettings(), ...b.settings, keys: { ...defaultSettings().keys, ...(b.settings.keys ?? {}) } };
  if (app.space !== 'all' && !app.spaces.some((s) => s.id === app.space)) { app.space = 'all'; saveUi(); }
  applyLook();
  await refresh();
}

/** Loads the items around the calendar's cursor and today. */
/** The first day the month grid shows for the month of `cursor`. */
function monthGridStart(cursor: string): string {
  const c = parseKey(cursor);
  return keyOf(startOfWeek(new Date(c.getFullYear(), c.getMonth(), 1), app.settings.weekStart));
}

export async function refresh() {
  const monthStart = monthGridStart(app.cal.cursor);
  const from = [monthStart, weekStartKey(app.today), addKey(app.today, -1), addKey(app.cal.cursor, -1)].sort()[0];
  const to = [addKey(monthStart, 42), addKey(app.today, 21), addKey(app.cal.cursor, 15)].sort().reverse()[0];
  range = { from, to };
  app.items = await backend.itemsBetween(from, to);
}
/** Reads items again only when the view moves outside the days already read. */
export async function ensureRange() {
  const c = app.cal.cursor;
  const month = app.cal.view === 'month';
  const from = month ? monthGridStart(c) : c;
  const to = month ? addKey(from, 42) : addKey(c, 14);
  if (from < range.from || to > range.to) await refresh();
}

// ------------------------------------------------------------ settings and spaces
let saveTimer: ReturnType<typeof setTimeout> | undefined;
let savePending = false;
let lastSave: Promise<void> = Promise.resolve();
function writeSettings() {
  savePending = false;
  lastSave = backend.saveSettings($state.snapshot(app.settings) as Settings).catch(fail);
}
export function settingsChanged() {
  applyLook();
  clearTimeout(saveTimer);
  savePending = true;
  saveTimer = setTimeout(writeSettings, 250);
}
/** Saves a change still waiting for its debounce, as the window closes. */
export function flushSettings() {
  if (savePending) { clearTimeout(saveTimer); writeSettings(); }
}
if (typeof window !== 'undefined') window.addEventListener('pagehide', flushSettings);
/** Saves any waiting change and waits until it is written. */
export async function settingsSaved() { flushSettings(); await lastSave; }


export async function saveSpace(s: Space) {
  await backend.saveSpace($state.snapshot(s) as Space);
  const i = app.spaces.findIndex((x) => x.id === s.id);
  if (i >= 0) app.spaces[i] = s; else app.spaces.push(s);
  applyLook();
}

// ------------------------------------------------------------ items
export async function newItem(x: Partial<Item>): Promise<Item> {
  const id = await backend.newId();
  const space = x.space !== undefined ? x.space : app.space !== 'all' ? app.space : null;
  return { id, kind: 'event', title: '', calendar: 'local', space, date: app.today, endDate: null, start: null, end: null, icon: 'meet', location: '', notes: '',
    tags: [], done: false, estimate: null, fromEmail: false, updated: 0, repeat: null, skip: [], series: null, remote: null, ...x };
}
export async function saveItem(it: Item, message?: string, scope?: Scope) {
  try {
    const saved = await backend.saveItem($state.snapshot(it) as Item, scope);
    await refresh();
    if (message) toast(message, { action: msg('Show'), fn: () => openItem(saved.id) });
    return saved;
  } catch (e) { fail(e); return null; }
}
export async function deleteItem(it: Item, all = false) {
  // One time of an event that repeats at Google or Microsoft, or every time.
  const remote = !!it.remote?.recurring;
  try {
    await backend.deleteItem(all && it.series ? it.series : it.id, remote ? (all ? 'all' : 'one') : undefined);
    if (app.cal.sel === it.id) app.cal.sel = null;
    await refresh();
    if (it.series || remote) toast(all ? tr('Deleted every “{title}”.', { title: it.title }) : tr('Removed “{title}” on {date}.', { title: it.title, date: fmtDayKey(it.date) }));
    else toast(tr('Deleted “{title}”.', { title: it.title }), { action: msg('Undo'), fn: () => { void saveItem(it); } });
  } catch (e) { fail(e); }
}
export async function toggleDone(it: Item) {
  const before = progressNow();
  const saved = await saveItem({ ...it, done: !it.done });
  // Ticking a habit's session logs the habit for its day, and unticking it takes that back.
  const h = saved && it.habit ? app.habits.find((x) => x.id === it.habit) : undefined;
  if (h && h.done.includes(it.date) === it.done) {
    const done = it.done ? h.done.filter((d) => d !== it.date) : [...h.done, it.date];
    try { await saveHabit({ ...h, done }); } catch (e) { fail(e); }
  }
  if (!saved || it.kind !== 'task' || !app.progressReady) return;
  try { app.doneTasks = await backend.doneTasks(); } catch { return; }
  if (!it.done) { const news = progressNews(before); if (news) toastMore(news); }
}

// ------------------------------------------------------------ progress (docs/features/37-progress.md)
export const celebrating = () => app.settings.progress && app.settings.celebrate;

let cheerTimer: ReturnType<typeof setTimeout> | undefined;
/** The companion jumps for a few seconds: a focus session ran to the end, the day is done, a milestone, a record. */
export function cheer() {
  app.cheering = true;
  clearTimeout(cheerTimer);
  cheerTimer = setTimeout(() => { app.cheering = false; }, 4000);
}
/** The companion that shows, if any: progress features on and one picked. */
export const companionKind = () => (app.settings.progress && app.settings.companion !== 'off' ? app.settings.companion : null);
/** What the companion does now: celebrates, focuses with the timer, naps when the day is closed or nothing is done yet, or idles. */
export function companionPose(): Pose {
  if (app.cheering) return 'celebrate';
  if (app.focus.on) return 'focus';
  if (app.dayClosed === app.today) return 'rest';
  const did = (app.focusLog[app.today] ?? 0) > 0
    || app.habits.some((h) => h.done.includes(app.today))
    || app.items.some((it) => it.kind === 'task' && it.done && it.date === app.today);
  return did ? 'idle' : 'rest';
}
/** Sprout's stage, from all focus time. */
export const companionStage = () => sproutStage(app.focusSessions.reduce((a, s) => a + s.minutes, 0) / 60);
/** Bit's color: the space that is showing, or the accent in All. */
export const companionColor = () => (app.space === 'all' ? 'var(--accent)' : `var(--sp-${app.space})`);
const showRecords = () => app.settings.progress && app.settings.records;
export function progressIn(): ProgressIn {
  return {
    sessions: app.focusSessions, tasks: app.doneTasks, habits: app.habits, today: app.today, weekStart: app.settings.weekStart, rest: restDays(),
    taskSpace: (t) => t.space ?? calById(t.calendar)?.space ?? '',
  };
}
/** Reads the done tasks after the first paint; the first time ever, the milestones already earned count as seen. */
export async function loadProgress() {
  try { app.doneTasks = await backend.doneTasks(); } catch { return; }
  if (app.settings.milestonesSeen === null) {
    app.settings.milestonesSeen = milestones(progressIn()).filter((m) => m.earned).map((m) => m.id);
    settingsChanged();
  }
  app.progressReady = true;
}
type Snap = { records: Map<string, number>; earned: Set<string> };
function progressNow(): Snap | null {
  if (!app.progressReady || !showRecords()) return null;
  const x = progressIn();
  return { records: new Map(records(x).map((r) => [r.id, r.value])), earned: new Set(milestones(x).filter((m) => m.earned).map((m) => m.id)) };
}
export function fmtUnit(v: number, unit: Unit): string {
  const n = Math.round(v * 10) / 10;
  switch (unit) {
    case 'min': return fmtDur(Math.round(v));
    case 'hours': return trn(n, '{n} hour', '{n} hours');
    case 'days': return trn(n, '{n} day', '{n} days');
    case 'weeks': return trn(n, '{n} week', '{n} weeks');
    case 'tasks': return trn(n, '{n} task', '{n} tasks');
    case 'sessions': return trn(n, '{n} session', '{n} sessions');
  }
}
/** What a change brought: a milestone first, else a record beaten (never a first one). Marks the milestone seen. */
function progressNews(before: Snap | null): string | null {
  if (!before || !showRecords()) return null;
  const x = progressIn();
  const seen = app.settings.milestonesSeen ?? [];
  const fresh = milestones(x).filter((m) => m.earned && !before.earned.has(m.id) && !seen.includes(m.id));
  if (fresh.length) {
    app.settings.milestonesSeen = [...seen, ...fresh.map((m) => m.id)];
    settingsChanged();
    cheer();
    return tr('Milestone: {name}.', { name: fresh[fresh.length - 1].name });
  }
  const beat = records(x).find((r) => (before.records.get(r.id) ?? 0) > 0 && r.value > (before.records.get(r.id) ?? 0));
  if (beat) cheer();
  return beat ? tr('New record: {name}, {value}.', { name: langNow().startsWith('en') ? beat.name.charAt(0).toLowerCase() + beat.name.slice(1) : beat.name, value: fmtUnit(beat.value, beat.unit) }) : null;
}
export function openItem(id: string) {
  // A repeating event is shown by its times, which carry the series' ID: open the first.
  const it = app.items.find((i) => i.id === id) ?? app.items.filter((i) => i.series === id).sort((a, b) => a.date.localeCompare(b.date))[0];
  app.nav = 'calendar';
  app.cal.sel = it?.id ?? id;
  if (it) {
    app.cal.cursor = it.date;
    if (app.cal.view === 'month' || app.cal.view === 'agenda') app.cal.view = 'week';
    if (!inSpace(spaceOf(it))) app.space = 'all';
  }
  void ensureRange();
}

export function openQuick(prefill: string) { app.quickPrefill = prefill; app.palette = 'quick'; }
export async function quickAdd(text: string) {
  try {
    const space = app.settings.qaSpace === 'active' ? (app.space === 'all' ? null : app.space) : app.settings.qaSpace;
    const it = await backend.quickAdd(text, space);
    await refresh();
    toast(tr('Added “{title}” on {date}.', { title: it.title, date: fmtDayKey(it.date) }), { action: msg('Show'), fn: () => openItem(it.id) });
  } catch (e) { fail(e); }
}

/** Free time today from now (or 8:00) until 22:00, at least 45 minutes. */
export function freeToday(timed: Item[]) {
  const from = Math.max(8 * 60, Math.ceil(app.now / 15) * 15);
  return freeGaps(busySpans(timed), from, 22 * 60, 45);
}
/** The time items take: travel before them, and the buffer kept after them (docs/features/41-meeting-links-and-travel.md). */
export function busySpans(items: Item[]): { from: number; to: number }[] {
  // Numbers from a settings file or a synced event are clamped, so a bad value cannot hide all free time.
  const clamp = (v: unknown, max: number) => Math.min(max, Math.max(0, Number(v) || 0));
  const buffer = clamp(app.settings.bufferMin, 120);
  return items.filter((t) => t.start !== null).map((t) => ({ from: Math.max(0, (t.start ?? 0) - clamp(t.travel, 600)), to: Math.min(1440, (t.end ?? t.start ?? 0) + (t.kind === 'task' ? 0 : buffer)) }));
}

/** Plans a task without a time into a free gap. */
export async function planTask(task: Item, from: number) {
  const len = task.estimate ?? app.settings.evLen;
  await saveItem({ ...task, date: app.today, start: from, end: Math.min(from + len, 1440) }, tr('Planned “{title}”.', { title: task.title }));
}

// ------------------------------------------------------------ focus timer (docs/features/22-focus-timer.md)
let focusTimer: ReturnType<typeof setInterval> | undefined;
let focusStart = 0;
export function startFocus(min: number, label: string) {
  focusStart = app.now;
  Object.assign(app.focus, { on: true, paused: false, total: min * 60, left: min * 60, label });
  clearInterval(focusTimer);
  focusTimer = setInterval(() => {
    if (app.focus.paused) return;
    app.focus.left -= 1;
    if (app.focus.left <= 0) endFocus(true);
  }, 1000);
  toast(label ? trn(min, 'Focus for {n} minute: {label}.', 'Focus for {n} minutes: {label}.', { label }) : trn(min, 'Focus for {n} minute.', 'Focus for {n} minutes.'));
}
export async function endFocus(finished: boolean) {
  clearInterval(focusTimer);
  const mins = Math.round((app.focus.total - Math.max(app.focus.left, 0)) / 60);
  app.focus.on = false;
  const msg = finished ? trn(Math.round(app.focus.total / 60), 'Focus done: {n} minute. Take a short break.', 'Focus done: {n} minutes. Take a short break.') : trn(mins, 'Focus stopped after {n} minute. It counts toward today.', 'Focus stopped after {n} minutes. It counts toward today.');
  if (mins <= 0) { toast(msg); return; }
  // The space: the task's, when the timer was for one, or the space that is showing.
  const task = app.focus.label ? app.items.find((it) => it.kind === 'task' && it.title === app.focus.label && it.date === app.today) : undefined;
  const space = (task ? spaceOf(task) : '') || (app.space !== 'all' ? app.space : '') || null;
  const before = progressNow();
  try {
    const f: FocusSession = { id: await backend.newId(), date: app.today, start: focusStart, minutes: mins, label: app.focus.label, space, finished };
    await backend.saveFocus(f);
    app.focusSessions.push(f);
  } catch (e) { fail(e); return; }
  if (finished) cheer();
  const news = progressNews(before);
  toast(news ? `${msg} ${news}` : msg);
}
export function focusMinutesThisWeek() {
  const ws = weekStartKey(app.today);
  return Object.entries(app.focusLog).filter(([k]) => k >= ws && k <= app.today).reduce((a, [, v]) => a + v, 0) + (app.focus.on ? Math.round((app.focus.total - app.focus.left) / 60) : 0);
}
/** Rest days a month that keep streaks going; none when progress features are off. */
export const restDays = () => (app.settings.progress ? app.settings.restDays : 0);
export function focusStreak() {
  return dailyStreak(Object.keys(app.focusLog).filter((k) => app.focusLog[k] > 0), app.today, restDays()).current;
}

// ------------------------------------------------------------ habits and countdowns (docs/features/23-habits.md)
export async function saveHabit(h: Habit) {
  await backend.saveHabit($state.snapshot(h) as Habit);
  const i = app.habits.findIndex((x) => x.id === h.id);
  if (i >= 0) app.habits[i] = h; else app.habits.push(h);
}
/**
 * Logs a habit as done on a day (today by default), or takes that back, and ticks or unticks the day's
 * sessions of it on the calendar to match.
 */
export async function logHabit(h: Habit, date = app.today) {
  const adding = !h.done.includes(date);
  const done = adding ? [...h.done, date] : h.done.filter((d) => d !== date);
  const before = progressNow();
  try { await saveHabit({ ...h, done }); } catch (e) { fail(e); return; }
  await tickSessions(h, date, adding);
  if (!adding) return;
  if (date !== app.today) {
    toast(date === addKey(app.today, -1) ? tr('“{title}” is logged for yesterday.', { title: h.title }) : tr('“{title}” is logged for {date}.', { title: h.title, date: fmtDayKey(date) }), { action: msg('Undo'), fn: () => { void logHabit({ ...h, done }, date); } });
    return;
  }
  const news = progressNews(before);
  const met = h.perWeek < 7 && habitWeek({ ...h, done }) === h.perWeek && celebrating();
  if (met) cheer();
  if (news || met) toast([met ? tr('{title}: done for this week.', { title: h.title }) : '', news ?? ''].filter(Boolean).join(' '));
}
/** Ticks (or unticks) the sessions of a habit on a day, so the calendar shows what was logged. */
async function tickSessions(h: Habit, date: string, done: boolean) {
  const mine = app.items.filter((it) => it.habit === h.id && it.kind === 'event' && it.date === date && !it.series && it.done !== done);
  if (!mine.length) return;
  try { for (const it of mine) await backend.saveItem({ ...it, done }); await refresh(); } catch (e) { fail(e); }
}
/** Days of habits not to ask about again on Today ("habit id@date"), the last 50. */
export function skipAsk(key: string) {
  app.habitSkips = [...app.habitSkips.filter((k) => k !== key), key].slice(-50);
  saveUi();
}
export const habitWeek = (h: Habit) => { const ws = weekStartKey(app.today); return h.done.filter((d) => d >= ws && d < addKey(ws, 7)).length; };
/** A habit's streak now and its best, in days for an every-day habit and in weeks otherwise. */
export const habitStreaks = (h: Habit) => habitRun(h, app.today, app.settings.weekStart, restDays());
export const habitStreak = (h: Habit): number => habitStreaks(h).current;
/** What planning a habit goes by: eight weeks back, for when it was done, to the end of next week. */
export const habitItems = () => backend.itemsBetween(addKey(app.today, -56), addKey(weekStartKey(app.today), 13));
export function habitIn(habit: Habit, items: Item[]): HabitIn {
  return { habit, today: app.today, now: app.now, week: weekStartKey(app.today), items, busy: busySpans, spaceOf, hours: app.spaces.find((s) => s.id === habit.space)?.schedule ?? null };
}
/** Adds sessions of a habit, with one Undo for all. Returns how many could not be added. */
export async function addSessions(h: Habit, slots: Slot[]): Promise<number> {
  const added: string[] = [];
  for (const slot of slots) {
    try {
      const it = await newItem({ title: h.title, space: h.space, date: slot.date, start: slot.start, end: slot.start + h.minutes, icon: 'star', habit: h.id });
      added.push((await backend.saveItem(it)).id);
    } catch { /* counted below */ }
  }
  if (added.length) {
    await refresh().catch(fail);
    toast(trn(added.length, 'Planned {n} session of “{title}”.', 'Planned {n} sessions of “{title}”.', { title: h.title }), {
      action: msg('Undo'),
      fn: () => { void Promise.all(added.map((id) => backend.deleteItem(id))).catch(fail).then(refresh).catch(fail); },
    });
  }
  return slots.length - added.length;
}
export async function saveCountdown(c: Countdown) {
  await backend.saveCountdown($state.snapshot(c) as Countdown);
  const i = app.countdowns.findIndex((x) => x.id === c.id);
  if (i >= 0) app.countdowns[i] = c; else app.countdowns.push(c);
  app.countdowns.sort((a, b) => a.date.localeCompare(b.date));
}
export const daysTo = (k: string) => daysBetween(app.today, k);

// ------------------------------------------------------------ mail (docs/features/14-19)
export const mailAccounts = () => app.accounts.filter((a) => a.mail);
/** Mail accounts in the space that is showing. */
export const spaceMailIds = () => mailAccounts().filter((a) => app.space === 'all' || !a.space || a.space === app.space).map((a) => a.id);
/** The accounts of the list showing: one account's folder (from its section of the folder pane), or the space's. */
export const listMailIds = () => { const ids = spaceMailIds(); return app.mail.acct && ids.includes(app.mail.acct) ? [app.mail.acct] : ids; };
/** Opens a list of the folder pane: the space's (`acct` null) or one account's. */
export function mailGo(folder: string, acct: string | null = null) {
  app.mail.folder = folder; app.mail.acct = acct; app.mail.sel = null; app.mail.body = null;
  void loadMail();
}

/** Emails a list shows at first, and adds each time it is scrolled to its end. */
export const MAIL_PAGE = 50;
/** The most emails the backend sends in one page. */
const MAIL_PAGE_MAX = 200;
/** Which list is showing; another one (space, folder, chips, search) starts again from one page. */
const mailKey = () => `${app.space}|${app.mail.acct ?? ''}|${app.mail.folder}|${app.mail.chips.join()}|${app.mail.q}`;
let shownKey = '';
/** Emails asked for in the list showing: a reload (a sync, a star) keeps the pages scrolled to. */
let wanted = MAIL_PAGE;
/** Counts list loads, so a page asked for before a reload is not added to the reloaded list. */
let mailGen = 0;
/** What the list holds. The list and Mark all as read both use this, so they always mean the same emails. */
/** The mailboxes of the space a `space:` search word names, or null without one (docs/features/10-filters-and-lenses.md). */
export function spaceWordAccounts(q: string): string[] | null {
  const w = parseSearch(q).find((p) => p.word.kind === 'space')?.word;
  if (!w) return null;
  const space = app.spaces.find((s) => s.name.toLowerCase() === w.value.toLowerCase());
  return space ? mailAccounts().filter((a) => !a.space || a.space === space.id).map((a) => a.id) : [];
}
/** What a search asks for, with the accounts of a `space:` word in place of the list's: none when it names no space. */
export function searchScope(q: string, accounts: string[]): Pick<MailFilter, 'accounts' | 'spaceAccounts'> {
  const named = spaceWordAccounts(q);
  return named === null ? { accounts, spaceAccounts: null } : named.length ? { accounts: named, spaceAccounts: null } : { accounts, spaceAccounts: [] };
}
/** The saved search a list is, from the folder pane (`search:<id>`). */
export const savedSearchOf = (folder: string) => (folder.startsWith('search:') ? app.settings.savedSearches.find((s) => `search:${s.id}` === folder) ?? null : null);
function listFilter(accounts: string[]): MailFilter {
  const saved = savedSearchOf(app.mail.folder);
  // A saved search looks in every folder but Spam and Trash, with what is typed in the box as well.
  const query = saved ? `${saved.query} ${app.mail.q}`.trim() : app.mail.q;
  const folder = saved ? 'all' : app.mail.folder === 'followups' ? 'sent' : app.mail.folder;
  return { folder, ...searchScope(query, accounts), starred: app.mail.chips.includes('starred'), files: app.mail.chips.includes('att'), plan: app.mail.chips.includes('plan'), query };
}
const listQuery = (accounts: string[]): Omit<MailQuery, 'offset' | 'limit'> => ({ ...listFilter(accounts), unread: app.mail.chips.includes('unread') });
/** The list on screen is the one asked for, not one still to be replaced (a search just typed, another folder). */
export const mailListed = () => app.mail.key === mailKey();

/** Reads `count` emails of a list from `offset`, in pages the backend allows. */
async function mailRows(q: Omit<MailQuery, 'offset' | 'limit'>, offset: number, count: number) {
  const out: Message[] = [];
  while (out.length < count) {
    const limit = Math.min(MAIL_PAGE_MAX, count - out.length);
    const page = await backend.mailList({ ...q, offset: offset + out.length, limit });
    out.push(...page);
    if (page.length < limit) break;
  }
  return out;
}

let mailRunning: Promise<void> | null = null;
let mailQueued: Promise<void> | null = null;
/**
 * Loads the mail list, the counts and the outbox. One load runs at a time: calls made
 * while one runs (a sync, a star, spaces switched quickly) share a single load after it,
 * which reads what the window shows by then, so loads never pile up behind each other.
 */
export function loadMail(): Promise<void> {
  if (!mailRunning) {
    mailRunning = loadMailNow().finally(() => { mailRunning = null; });
    return mailRunning;
  }
  mailQueued ??= mailRunning.catch(() => {}).then(() => { mailQueued = null; return loadMail(); });
  return mailQueued;
}

async function loadMailNow() {
  void loadFollowUps();
  const gen = ++mailGen;
  const key = mailKey();
  if (key !== shownKey) { shownKey = key; wanted = MAIL_PAGE; }
  const accounts = spaceMailIds(), listed = listMailIds();
  // An empty account list means every account to the backend, so a space with no mailbox of its own shows no mail here.
  if (!accounts.length) { app.mail.list = []; app.mail.counts = {}; app.mail.tallies = []; app.mail.own = []; app.mail.needs = []; app.mail.outbox = []; app.mail.more = false; app.mail.key = key; return; }
  const count = wanted;
  // Scheduled is the outbox's emails sent later: no stored email is in it.
  const [list, tallies, own, needs, outbox] = await Promise.all([
    app.mail.folder === 'scheduled' ? Promise.resolve([] as Message[]) : mailRows(listQuery(listed), 0, count),
    backend.mailFolderCounts(accounts),
    backend.mailFolders(accounts).catch(() => [] as OwnFolder[]),
    backend.mailNeeds(accounts),
    backend.mailOutbox().catch(() => [] as OutboxItem[]),
  ]);
  // The window moved to another list meanwhile: the load queued behind this one reads it.
  if (gen !== mailGen || key !== mailKey()) return;
  app.mail.outbox = outbox.filter((o) => accounts.includes(o.account));
  app.mail.list = list;
  app.mail.key = key;
  app.mail.more = list.length >= count;
  app.mail.tallies = tallies;
  app.mail.own = own;
  app.mail.counts = unreadByList(tallies);
  app.mail.needs = needs;
  // The folder showing was deleted or renamed: back to the inbox.
  if (app.mail.folder.startsWith('f:') && !own.some((f) => f.id === app.mail.folder && f.account === app.mail.acct)) mailGo('inbox');
  // A saved search deleted while it shows.
  if (app.mail.folder.startsWith('search:') && !savedSearchOf(app.mail.folder)) mailGo('inbox');
}

/** Unread emails by list over every account counted: the rail's count and the space's lists. */
function unreadByList(tallies: FolderCount[]) {
  const out: Record<string, number> = {};
  for (const c of tallies) if (c.unread) out[c.folder] = (out[c.folder] ?? 0) + c.unread;
  return out;
}

let loadingMore = false;
/** Adds the next page to the list showing, as it is scrolled to its end. */
export async function loadMoreMail() {
  if (!app.mail.more || loadingMore || mailRunning) return;
  loadingMore = true;
  const gen = mailGen, key = mailKey(), offset = wanted;
  try {
    const rows = await mailRows(listQuery(listMailIds()), offset, MAIL_PAGE);
    if (gen !== mailGen || key !== mailKey()) return;
    wanted = offset + MAIL_PAGE;
    // Mail that came in meanwhile moves the rest down a row or more: those already listed stay once.
    const have = new Set(app.mail.list.map((m) => m.id));
    app.mail.list = [...app.mail.list, ...rows.filter((m) => !have.has(m.id))];
    app.mail.more = rows.length >= MAIL_PAGE;
  } catch (e) { fail(e); } finally { loadingMore = false; }
}

/** "1 email", "2 emails". */
export const emails = (n: number) => trn(n, '{n} email', '{n} emails');
/** The offline periods, shortest first. */
export const OFFLINE: [string, string][] = [['30', msg('Last 30 days')], ['90', msg('Last 90 days')], ['365', msg('Last year')], ['all', msg('All mail')]];
/** A size such as "411.4 MB" or "2.1 GB". */
export const fileSize = (n: number) => (n < 1048576 ? `${Math.max(1, Math.round(n / 1024))} KB` : n < 1073741824 ? `${(n / 1048576).toFixed(1)} MB` : `${(n / 1073741824).toFixed(1)} GB`);
/** Reads which removed accounts have email on this PC. */
export async function loadRemoved() {
  try { app.removed = await backend.mailRemoved(); } catch { /* the next change reads it again */ }
}
/** Removes an account. Its email shows nowhere after this, and is deleted from this PC in the background. */
export async function removeAccount(id: string) {
  await backend.removeAccount(id);
  const shown = app.mail.list.find((m) => m.id === app.mail.sel) ?? app.mail.open;
  if (shown?.account === id) { app.mail.sel = null; app.mail.open = null; app.mail.body = null; }
  await reloadData();
  await Promise.all([loadMail(), loadRemoved()]);
}
/** Opens Settings › Storage, with the downloads of older email. */
export function showOlder() { app.nav = 'settings'; app.section = 'storage'; app.setq = ''; saveUi(); }
/** What the title bar says of the downloads of older email that have not ended; nothing when there are none. */
export function olderNow(): string {
  const on = app.older.filter((o) => o.state !== 'done');
  if (!on.length) return '';
  const going = on.filter((o) => o.state === 'downloading');
  const total = going.reduce((n, o) => n + o.total, 0);
  if (going.length) return total ? tr('Downloading email {percent}%', { percent: Math.floor((going.reduce((n, o) => n + o.done, 0) / total) * 100) }) : tr('Downloading email…');
  if (on.some((o) => o.state === 'counting')) return tr('Counting older email…');
  if (on.some((o) => o.error)) return tr('Email download is waiting');
  return on.some((o) => o.state === 'waiting') ? tr('Email download is starting…') : tr('Email download goes on tomorrow');
}
let olderRunning = false, olderAgain = false;
/** Reads how far the downloads of older email are. Calls made meanwhile become one more read. */
export async function loadOlder() {
  if (olderRunning) { olderAgain = true; return; }
  olderRunning = true;
  try {
    do {
      olderAgain = false;
      const before = app.older;
      app.older = await backend.mailOlderStatus();
      for (const o of app.older) {
        if (o.state !== 'done' || !before.some((b) => b.account === o.account && b.state !== 'done')) continue;
        toast(o.failed ? tr('The older email of {name} is here, but the server did not send {emails}.', { name: o.name, emails: emails(o.failed) }) : tr('The older email of {name} is here.', { name: o.name }), { action: msg('Show'), fn: showOlder });
      }
    } while (olderAgain);
  } catch { /* the next change reads it again */ } finally { olderRunning = false; }
}
/** An exact count for a list, such as "17,595"; nothing for none. */
export const tally = (n: number | undefined) => (n ? n.toLocaleString(langNow()) : '');

/** Runs a marking of many emails, with its progress, then reads the lists again whatever came of it. */
async function marking(work: () => Promise<Marked>): Promise<Marked | null> {
  if (app.mail.marking) return null;
  app.mail.marking = { done: 0, total: 0 };
  try { return await work(); } catch (e) { fail(e); return null; } finally {
    app.mail.marking = null;
    await loadMail().catch(fail);
  }
}
/**
 * Mark all as read (docs/features/16-mail-organizing.md): every unread email the list holds, also beyond
 * the pages shown, or only `ids` when the window narrows the list further. It runs in the background;
 * Undo marks unread again exactly what it changed, and shows longer than for one email, as nothing
 * else keeps which emails were unread. With `ask`, it asks first, as it takes in more than is
 * seen: `name` is the list, and `count` its unread emails, when known.
 */
export async function markAllRead(ids: string[] | null, ask: { name: string; count: number | null } | null = null) {
  const accounts = listMailIds();
  if (!accounts.length || !mailListed()) return;
  // The list as it is now, also when the answer comes later.
  const filter = listFilter(accounts);
  if (!ask) return markListRead(ids, filter);
  app.dialog = {
    kind: 'confirm', title: ask.count === null ? tr('Mark every email in this list as read?') : tr('Mark {emails} as read?', { emails: emails(ask.count) }), about: ask.name,
    button: tr('Mark as read'), working: tr('Marking…'),
    text: tr('This takes in every unread email in this list, also those not showing yet. It changes them on your mail server too. Undo shows for up to 20 seconds after it ends. After that, TimeStack no longer knows which emails were unread.'),
    run: async () => { void markListRead(ids, filter); },
  };
}
async function markListRead(ids: string[] | null, filter: MailFilter) {
  const r = await marking(() => (ids ? backend.mailMark(ids, true, true) : backend.mailReadAll(filter)));
  if (!r) return;
  const undo = r.changed.length ? { action: msg('Undo'), fn: () => { void undoRead(r.changed); } } : {};
  const done = r.emails ? tr('Marked {emails} as read.', { emails: emails(r.emails) }) : '';
  if (r.failed) toast(`${done} ${tr('{emails} could not be marked.', { emails: emails(r.failed) })} ${r.error ?? ''}`.trim(), undo, 20_000);
  else toast(done || tr('Nothing here is unread.'), undo, r.changed.length ? 20_000 : undefined);
}
async function undoRead(ids: string[]) {
  const r = await marking(() => backend.mailMark(ids, false, false));
  if (!r) return;
  if (r.failed) toast(`${tr('{emails} could not be marked unread again.', { emails: emails(r.failed) })} ${r.error ?? ''}`.trim());
  else toast(tr('{emails} marked unread again.', { emails: emails(r.changed.length) }));
}

/** Opens Sent, where emails still waiting to send are listed first. */
export function showOutbox() {
  app.nav = 'mail';
  mailGo('sent');
}
/** Takes an email out of the outbox and opens it again to change it. */
export async function editOutbox(id: string) {
  const draft = await backend.mailUnsend(id).catch(fail);
  if (draft) app.compose = { ...JSON.parse(draft), files: [], title: msg('New mail') };
  else if (draft === null) toast(tr('It was already sent.'));
  void loadMail();
}
/** Sends a waiting email now instead of at its time. */
export async function sendOutboxNow(id: string) {
  const ok = await backend.mailSendNow(id).catch(fail);
  toast(ok ? tr('Sending…') : tr('It was already sent.'));
  void loadMail();
}

/**
 * Opens a draft kept on this PC in Compose; false for any other email. An email being written
 * closes first (it is kept in Drafts as it closes).
 */
export async function openDraft(id: string): Promise<boolean> {
  const d = await backend.mailDraftOpen(id).catch(() => null);
  if (!d) return false;
  if (app.compose?.draftId === id) return true;
  if (app.compose) { app.compose = null; await settled(); }
  const draft = JSON.parse(d) as DraftIn;
  app.compose = { ...draft, files: [], sendAt: null, title: msg('Draft'), reply: !!draft.inReplyTo, draftId: id };
  return true;
}

export async function openMail(id: string) {
  // An email of the thread that is not in this list (one in Sent, say) is kept here to show it.
  let m = app.mail.list.find((x) => x.id === id) ?? app.mail.body?.thread.find((x) => x.id === id) ?? app.mail.needs.find((x) => x.id === id) ?? null;
  app.mail.sel = id;
  app.mail.open = m;
  app.mail.body = null;
  const body = await backend.mailBody(id);
  // Another email was opened meanwhile.
  if (app.mail.sel !== id) return;
  app.mail.body = body;
  // From a notification: before the list is read, or beyond its first page.
  m ??= body.thread.find((x) => x.id === id) ?? null;
  app.mail.open ??= m;
  if (m?.unread && app.settings.markRead !== 'Never') {
    const read = async () => { if (app.mail.sel === id) { m.unread = false; await backend.mailAction([id], 'read').catch(fail); void loadMail(); } };
    // In the background: what comes after opening an email, such as a reply, does not wait for its server.
    if (app.settings.markRead === 'After 3 seconds') setTimeout(read, 3000); else void read();
  }
}

/** The emails the list shows, set while Mail is open: "need you" shows fewer than are loaded. */
export const mailShown = { ids: null as (() => string[]) | null };

export async function mailDo(ids: string[], action: string, message?: string) {
  if (!ids.length) return;
  const moving = ['archive', 'trash', 'spam', 'inbox'].includes(action) || action.startsWith('snooze:') || action.startsWith('move:');
  if (moving && ids.includes(app.mail.sel ?? '')) {
    // The next email comes from those that show: the keys then act on it.
    const rows = mailShown.ids?.() ?? app.mail.list.map((m) => m.id);
    const next = rows.filter((id) => !ids.includes(id))[Math.max(0, rows.indexOf(app.mail.sel ?? ''))] ?? null;
    app.mail.sel = next;
    app.mail.body = next ? await backend.mailBody(next) : null;
  }
  const plainInbox = moving && app.mail.folder === 'inbox' && !app.mail.chips.length && !app.mail.q && app.mail.list.length > 0;
  try {
    const moved = await backend.mailAction(ids, action);
    await loadMail();
    const opposite = { star: 'unstar', pin: 'unpin', mute: 'unmute' }[action];
    // Emails go back to the folders they were in, under the IDs they have now. A removed draft does not.
    const undo = moved.length ? () => backend.mailMoveBack(moved) : opposite ? () => backend.mailAction(ids, opposite) : null;
    const cleared = plainInbox && app.mail.list.length === 0 && celebrating();
    if (plainInbox && app.mail.list.length === 0) cheer();
    if (message) toast(cleared ? `${message} ${tr('Inbox empty.')}` : message, undo ? { action: msg('Undo'), fn: () => { void undo().catch(fail).then(loadMail).catch(fail); } } : {});
  } catch (e) { fail(e); await loadMail(); }
}

/** The signature profile an address uses for new email or for replies; null for none. */
export function profileFor(account: string, from: string, reply: boolean): SigProfile | null {
  const acc = app.accounts.find((a) => a.id === account);
  const address = (from || acc?.user || '').toLowerCase();
  const use = app.settings.sigUse?.[address];
  const pid = use ? (reply ? use.reply : use.fresh) : '';
  return (app.settings.sigProfiles ?? []).find((p) => p.id === pid) ?? null;
}
/** The header, signature and footer of a new email or reply: a profile's, else the plain signature of Settings › Mail. */
export function edgesFor(account: string, from: string, reply: boolean): { header: string; sig: string; footer: string } {
  const p = profileFor(account, from, reply);
  if (p) return blocks(p, reply);
  const sig = app.settings.sigs?.[account];
  return { header: '', sig: sig && !reply ? `<div data-ts="sig"><p>--<br>${escHtml(sig).replace(/\n/g, '<br>')}</p></div>` : '', footer: '' };
}

export function newMail(init: Partial<DraftIn & { title: string; reply?: boolean }> = {}) {
  const accounts = mailAccounts();
  const inSpace = accounts.find((a) => app.space !== 'all' && a.space === app.space) ?? accounts[0];
  if (!inSpace) { toast(tr('Add a mailbox under Settings › Accounts first.')); return; }
  const account = init.account ?? inSpace.id;
  const reply = init.reply ?? false;
  const e = edgesFor(account, init.from ?? '', reply);
  const quote = init.html ?? '';
  const html = `${e.header}<p><br></p>${e.sig}${e.footer}${quote}`;
  const sender = (init.from || app.accounts.find((a) => a.id === account)?.user || '').toLowerCase();
  const signable = (app.settings.pgpSign ?? false) && sender !== '';
  app.compose = { account, from: '', to: '', cc: '', subject: '', inReplyTo: '', sendAt: null, files: [], calendar: null, title: msg('New mail'), followUp: app.settings.followUpDays || null, sign: signable, encrypt: false, ...init, html, reply };
}

/** Whether an email's remote images show: images are not blocked, were shown for it, or its sender is trusted. */
export const imagesShown = (m: Message) =>
  !app.settings.blockImages || app.mail.images.includes(m.id) || (app.settings.imagesFrom ?? []).includes(m.from.address.toLowerCase());
/** Whether HTML loads anything from the internet: an image, a background or a style's `url(…)`. */
export const hasRemote = (html: string) => /\b(src|background)\s*=\s*["']?\s*https?:|url\(\s*["']?\s*https?:/i.test(html);

const escHtml = (t: string) => t.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
/**
 * The email a reply quotes, for the composer in the window itself (not a sandboxed frame): its HTML, cleaned when
 * it arrived, without remote images and backgrounds unless they were shown for it; or its text, escaped.
 */
function quotedBody(m: Message, body: MailBody | null): string {
  if (body?.html) {
    const doc = new DOMParser().parseFromString(body.html, 'text/html');
    if (!imagesShown(m)) {
      doc.querySelectorAll('img').forEach((i) => { if (!/^(data|cid):/i.test(i.getAttribute('src') ?? '')) i.remove(); });
      doc.querySelectorAll('[style]').forEach((e) => e.setAttribute('style', (e.getAttribute('style') ?? '').replace(/url\([^)]*\)/gi, 'none')));
    }
    return doc.body.innerHTML;
  }
  return `<div style="white-space:pre-wrap">${escHtml(body?.text || m.snippet)}</div>`;
}
const quote = (m: Message, body: MailBody | null) =>
  `<div data-ts="quote"><p><br></p><p>On ${new Date(m.date).toLocaleString('en-US', { dateStyle: 'medium', timeStyle: 'short' })}, ${escHtml(m.from.name || m.from.address)} wrote:</p><blockquote style="margin:0 0 0 8px;padding-left:8px;border-left:2px solid #ccc">${quotedBody(m, body)}</blockquote></div>`;

/** Every address an account sends from: its own, then the others. */
export const addressesOf = (a: Account) => [a.user, ...(a.aliases ?? [])];

/** `body` is the email's own, for the quote: by default the open email's. */
export function replyTo(m: Message, mode: 'reply' | 'replyall' | 'forward', body: MailBody | null = app.mail.body) {
  const acc = app.accounts.find((a) => a.id === m.account);
  const mine = (acc ? addressesOf(acc) : []).map((a) => a.toLowerCase());
  const isMine = (a: string) => mine.includes(a.toLowerCase());
  // Answer from the address the mail was sent to (an address on your own domain, say).
  const from = (isMine(m.from.address) ? m.from.address : [...m.to, ...m.cc].map((c) => c.address).find(isMine))?.toLowerCase() ?? '';
  const subject = mode === 'forward' ? (m.subject.startsWith('Fwd:') ? m.subject : `Fwd: ${m.subject}`) : (m.subject.startsWith('Re:') ? m.subject : `Re: ${m.subject}`);
  const others = [...m.to, ...m.cc].map((c) => c.address).filter((a) => !isMine(a) && a !== m.from.address);
  newMail({
    account: m.account,
    from,
    to: mode === 'forward' ? '' : m.folder === 'sent' ? m.to.map((c) => c.address).join(', ') : m.from.address,
    cc: mode === 'replyall' ? others.join(', ') : '',
    subject,
    inReplyTo: mode === 'forward' ? '' : m.messageId,
    title: mode === 'forward' ? 'Forward' : 'Reply',
    html: quote(m, body),
    reply: true,
  });
}

// ------------------------------------------------------------ contacts and follow-ups (docs/features/38-contacts.md, 39-follow-ups.md)
export async function loadPeople() {
  try { app.people = await backend.peopleList(); app.peopleRead = true; } catch (e) { fail(e); }
}
export async function loadFollowUps() {
  try { app.followUps = await backend.followUps(); } catch { /* shown again at the next load */ }
}
/** The person in Contacts with this address. */
export const personOf = (address: string) => app.people.find((p) => p.emails.includes(address.trim().toLowerCase()));
/** Opens Contacts at a person, or a new one with the name and address filled in. */
export async function openPerson(name: string, address: string) {
  if (!app.peopleRead) await loadPeople();
  const p = personOf(address);
  app.nav = 'contacts';
  app.personOpen = p ? p.id : `new:${name.replace(/[\r\n]+/g, ' ')}\n${address.replace(/[\r\n]+/g, '')}`;
}
/** Mail with a person, from their card (docs/features/38-contacts.md): every folder, searched by their addresses, `id` opened. */
export async function showPersonMail(addresses: string[], id: string | null) {
  app.nav = 'mail';
  Object.assign(app.mail, { folder: '', acct: null, chips: [], q: `with:${addresses.join(',')}`, sel: null, open: null, body: null });
  await loadMail();
  if (id) await openMail(id);
}
/** Writes a follow-up email: a reply to the one sent. */
export function writeFollowUp(f: FollowUp) {
  newMail({ account: f.account, to: f.to.join(', '), subject: f.subject.startsWith('Re:') ? f.subject : `Re: ${f.subject}`, inReplyTo: f.messageId, title: 'Follow up', reply: true });
}

/** Sends after the Undo time; the toast offers Undo while it waits. */
export async function sendMail(d: DraftIn & { draftId?: string }) {
  try {
    const { draftId, ...draft } = $state.snapshot(d) as DraftIn & { draftId?: string; title?: string; reply?: boolean };
    const id = await backend.mailSend({ ...draft, fromName: app.settings.senderNames?.[d.account] ?? '' });
    app.compose = null;
    // Sent (or waiting in the outbox, where Undo opens it again): no longer a draft.
    if (draftId) await backend.mailDraftDelete(draftId).catch(() => {});
    // The outbox, Drafts and the counts of Sent and Scheduled in the folder pane.
    void loadMail();
    const later = d.sendAt && d.sendAt > Date.now() + 60_000;
    toast(later ? tr('Scheduled for {time}.', { time: new Date(d.sendAt ?? 0).toLocaleString(langNow(), { weekday: 'short', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit', hour12: app.settings.h12 }) }) : tr('Sending…'), {
      action: msg('Undo'),
      fn: () => { void backend.mailUnsend(id).then((draft) => { if (draft) { app.compose = { ...JSON.parse(draft), files: [], title: msg('New mail') }; toast(tr('Not sent. The email is open again.')); } else toast(tr('It was already sent.')); }); },
    });
  } catch (e) { fail(e); }
}

/** Free times in the next three working days, for a reply. */
export function freeTimesText(): string {
  const out: string[] = [];
  for (let d = 0; out.length < 3 && d < 10; d++) {
    const k = addKey(app.today, d), wd = parseKey(k).getDay();
    if (wd === 0 || wd === 6) continue;
    const busy = busySpans(app.items.filter((i) => i.date === k && i.start !== null));
    const from = d === 0 ? Math.max(9 * 60, Math.ceil(app.now / 30) * 30) : 9 * 60;
    const gap = freeGaps(busy, from, 17 * 60, 60)[0];
    if (gap) {
      const f = (m: number) => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;
      out.push(`${parseKey(k).toLocaleDateString('en-US', { weekday: 'short', month: 'short', day: 'numeric' })}, ${f(gap.from)}–${f(gap.to)}`);
    }
  }
  return out.length ? `I'm free: ${out.join('; ')}.` : 'My week is full; could we look at next week?';
}

// ------------------------------------------------------------ AI (docs/features/31-ai.md)
const AI_KIND: Record<string, string> = {
  summary: 'Summarize', reply: 'Draft reply', dates: 'Find dates', ask: 'Ask', brief: 'Brief', write: 'Write with AI', rewrite: 'Rewrite', opening: 'Suggest how to begin',
  quick: 'Reply ideas', slots: 'Offer my free times', quickadd: 'Quick add with AI', triage: 'What needs me', askmail: 'Ask your mail', plan: 'Plan my day', habit: 'Plan a habit', prep: 'Prepare', review: 'Weekly review',
};
/** Runs an AI request; the first time of each kind (with Show what will be sent on), shows what leaves the PC and asks. */
export async function aiRun<T>(kind: string, id: string | null, run: () => Promise<T>, draft?: AiDraft, note?: string): Promise<T | null> {
  if (app.settings.aiPreview && !(app.settings.aiSeen ?? []).includes(kind)) {
    const text = await backend.aiPreview(kind, id, draft, note);
    const [ok, always] = await new Promise<[boolean, boolean]>((resolve) => {
      app.aiPreview = { kind: AI_KIND[kind] ?? kind, text, resolve: (o, a = false) => resolve([o, a]) };
    });
    app.aiPreview = null;
    if (!ok) return null;
    app.settings.aiSeen = [...(app.settings.aiSeen ?? []), kind];
    if (always) {
      app.settings.aiPreview = false;
      toast('AI requests now send directly. Settings › AI › Show what will be sent turns this back on.', {
        action: 'Settings', fn: () => { app.nav = 'settings'; app.section = 'ai'; saveUi(); },
      });
    }
    settingsChanged();
  }
  return run();
}
/**
 * Whether a suggestion may run without a click: Suggest as I write is on, and what this kind
 * sends was already shown once (or Show what will be sent is off).
 */
export function aiAuto(kind: string): boolean {
  return app.settings.aiOn && app.settings.aiSuggest && (!app.settings.aiPreview || (app.settings.aiSeen ?? []).includes(kind));
}
/** Opens an email an AI answer names: Mail, all folders, searched by its subject. */
export async function openSource(s: AiSource) {
  app.nav = 'mail';
  app.mail.folder = '';
  app.mail.acct = null;
  app.mail.chips = [];
  app.mail.q = s.subject;
  await loadMail();
  await openMail(s.id);
}
