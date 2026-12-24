// The window's state and the actions that change it. Data lives in Rust;
// this keeps what is on screen and asks the backend for the rest.
// Feature doc: docs/features/03-window-shell.md
import { backend } from './backend';
import { defaultSettings, type Account, type Attachment, type AiDraft, type AiSource, type Calendar, type Countdown, type DoneTask, type DraftIn, type FocusSession, type Habit, type Item, type MailBody, type FolderCount, type OwnFolder, type Message, type OutboxItem, type RemovedMail, type Nav, type Scope, type Settings, type Space, type NoticeKind, type OwnKey, type FollowUp, type OlderStatus, type Person } from './types';
import { addKey, fmtDayKey, keyOf, nowMinutes, parseKey, startOfWeek, todayKey, useDayOrder } from './time';
import { freeGaps } from './day';
import { applyLook } from './look';
import { langNow, msg, setLanguage, tr, trn, useWindowsLanguages } from './i18n.svelte';
import { focusByDay } from './progress';
import { TREND_WEEKS } from './insights';
import { SECTION_NAME } from './settings-index';
import { breakDone, focusDone, loadProgress, progressNow, progressNews, showFocus, startFocus, saveHabit } from './progress-state.svelte';
import { mailGo, loadMail, loadRemoved, loadOlder, showOutbox, openMail, newMail, loadPeople } from './mail-state.svelte';
export * from './progress-state.svelte';
export * from './mail-state.svelte';

export type CalView = 'day' | 'week' | 'month' | 'agenda';
export interface Toast { msg: string; action?: string; fn?: () => void; n: number; ms: number; held?: boolean }
/** One line of a right-click menu; `line` draws a rule above it. */
export interface MenuAction { text: string; run: () => void; icon?: string; key?: string; danger?: boolean; off?: boolean; line?: boolean }
export type Dialog = { kind: 'habit'; habit: Habit } | { kind: 'countdown'; countdown: Countdown } | { kind: 'account'; pick?: 'google' | 'microsoft' | 'caldav' | 'ics' | 'file' | 'imap'; mailbox?: { name: string; address: string; imap: string; smtp: string } } | { kind: 'delete'; item: Item } | { kind: 'addresses' | 'contacts'; account: Account } | { kind: 'older'; period: string } | { kind: 'plan'; habit: Habit } | { kind: 'rule' | 'clock'; at: number | null } | { kind: 'copy' | 'tasks' | 'keyimport' | 'replies' | 'shortcuts' | 'whatsnew' | 'langnotice' } | { kind: 'template'; id: string | null } | { kind: 'keynew'; addresses: string[] } | { kind: 'keycopy'; key: OwnKey } | { kind: 'confirm'; title: string; about: string; text: string; button: string; working: string; run: () => Promise<void> } | { kind: 'restore'; path: string; name: string } | { kind: 'space'; id: string | null } | { kind: 'aikey'; provider: string; name: string; hint: string; again: boolean } | { kind: 'plainsig'; account: string } | { kind: 'backuppass'; again: boolean } | { kind: 'backupdir'; dir: string } | { kind: 'sound'; notice: NoticeKind; name: string; can: boolean; kept: boolean } | { kind: 'folder'; account: string; id: string | null; parent: string | null; name: string } | { kind: 'moveto'; ids: string[]; account: string; folder: string } | { kind: 'preview'; id: string; list: Attachment[]; index: number } | { kind: 'search'; id: string | null; name?: string; query?: string } | null;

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
  /** The Store copy on Windows 11, whose Widgets board can show its card. */
  widgets = $state(false);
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
  /** The accent color of Windows, read when Accent color is Match Windows. */
  windowsAccent = $state<{ light: string; dark: string } | null>(null);
  items = $state<Item[]>([]);
  /** Every task not done, of any day; read after the items, for what is overdue (docs/features/21-tasks.md). */
  openTasks = $state<Item[]>([]);
  /** The open tasks were read once: until then, none is not "nothing to do". */
  openRead = $state(false);
  cal = $state({
    view: 'week' as CalView,
    cursor: todayKey(),
    sel: null as string | null,
    types: ['event', 'task', 'focus', 'email'],
    lens: null as string | null,
    q: '',
    expanded: [] as string[],
    side: false,
    /** Asks the calendar to print what it shows, from the command palette. */
    print: false,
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
  /** The right-click menu that is open: where, what it is about, and what had the focus. */
  menu = $state.raw<{ x: number; y: number; about: string; actions: MenuAction[]; from: HTMLElement | null } | null>(null);
  update = $state<import('./types').UpdateOffer | null>(null);
  /** The last AI Check connection: for which provider, address and model, and what it said (docs/features/31-ai.md). */
  aiConn = $state<{ sig: string; ok: boolean; said: string; at: number } | null>(null);
  aiPreview = $state<{ kind: string; text: string; resolve: (ok: boolean, always?: boolean) => void } | null>(null);
  /** The timer. `rest`: it is a break. `offer`: the minutes of break to offer, after a focus that just ended. */
  focus = $state({ on: false, paused: false, total: 1500, left: 1500, label: '', rest: false, offer: 0 });
  /** Every focus session; minutes per day are worked out from them (docs/features/37-progress.md). */
  focusSessions = $state<FocusSession[]>([]);
  focusLog = $derived(focusByDay(this.focusSessions));
  /** Every checked-off task; read after the first paint, for records, milestones and the mosaic. */
  doneTasks = $state<DoneTask[]>([]);
  /** Done tasks are read and the milestones seen so far are known. */
  progressReady = $state(false);
  /** How many weeks Trends shows in Insights. */
  trendWeeks = $state<(typeof TREND_WEEKS)[number]>(8);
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

/** Reads the accent color of Windows again, when Accent color is Match Windows. */
export async function matchWindows() {
  if (app.settings.accent !== 'windows') return;
  const found = await backend.windowsAccent().catch(() => null);
  if (found?.light === app.windowsAccent?.light && found?.dark === app.windowsAccent?.dark) return;
  app.windowsAccent = found;
  applyLook();
}
// It can be changed in Windows while the window is open.
if (typeof window !== 'undefined') window.addEventListener('focus', () => { if (app.loaded) void matchWindows(); });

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
/** Tasks of earlier days that are not done, the latest first; a repeating task has its own later times. */
export const overdueTasks = () => app.openTasks.filter((it) => (it.endDate ?? it.date) < app.today && !it.repeat && it.notes !== 'Held by TimeStack')
  .sort((a, b) => b.date.localeCompare(a.date) || a.title.localeCompare(b.title));
export const isPast = (it: Item) => (it.endDate ?? it.date) < app.today || (it.date === app.today && it.end !== null && it.end <= app.now);

// ------------------------------------------------------------ toast
let toastTimer: ReturnType<typeof setTimeout> | undefined;
/**
 * A short message at the bottom. One with a button shows longer, and waits while the pointer or the focus is on it.
 * `stays`: Ctrl+Z still takes the change back after the message has gone; without it, only while it shows.
 */
export function toast(msg: string, opt: { action?: string; fn?: () => void; stays?: boolean } = {}, ms = opt.fn ? 7000 : 4500) {
  if (lastUndo && !lastUndo.stays) lastUndo = null;
  if (opt.fn && (opt.action === 'Undo' || opt.action === tr('Undo'))) lastUndo = { fn: opt.fn, stays: !!opt.stays };
  app.toast = { msg, action: opt.action, fn: opt.fn, n: Date.now(), ms };
  runToast(ms);
}
let toastEnds = 0, lastUndo: { fn: () => void; stays: boolean } | null = null;
function runToast(ms: number) {
  clearTimeout(toastTimer);
  toastEnds = Date.now() + ms;
  toastTimer = setTimeout(() => { app.toast = null; if (lastUndo && !lastUndo.stays) lastUndo = null; }, ms);
}
/** Stops the time of the message while someone is at it, and lets it run on afterwards. */
export function holdToast(on: boolean) {
  const t = app.toast;
  if (!t?.fn || !!t.held === on) return;
  t.held = on;
  if (on) { clearTimeout(toastTimer); toastEnds -= Date.now(); } else runToast(Math.max(toastEnds, 1000));
}
/** The button of the message. */
export function answerToast() {
  const f = app.toast?.fn;
  clearTimeout(toastTimer);
  app.toast = null;
  if (f && lastUndo?.fn === f) lastUndo = null;
  f?.();
}
/** Ctrl+Z: takes back the last change that can be (docs/features/20-event-editing-and-quick-add.md). */
export function undoLast() {
  const u = lastUndo;
  lastUndo = null;
  toast(u ? tr('Undone.') : tr('Nothing to undo.'));
  u?.fn();
}
/** Opens the right-click menu at the pointer, or at the item for the Menu key and Shift+F10. */
export function openMenu(e: MouseEvent, about: string, actions: MenuAction[]) {
  e.preventDefault();
  e.stopPropagation();
  const from = (e.target as HTMLElement).closest<HTMLElement>('button,[tabindex]');
  app.menu = { x: e.clientX, y: e.clientY, about, actions, from };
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
  // A focus timer that ends while the data loads is shown once it has.
  const ended: FocusSession[] = [];
  backend.onFocusRun({ started: showFocus, breakDone: () => { if (app.loaded) breakDone(); } });
  backend.onFocusDone((f) => { if (app.loaded) focusDone(f); else ended.push(f); });
  try {
    const b = await backend.bootstrap();
    app.version = b.version;
    app.dataDir = b.dataDir;
    app.dbBytes = b.dbBytes;
    app.encrypted = b.encrypted;
    app.portable = b.portable;
    app.store = b.store;
    app.widgets = b.widgets;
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
    await Promise.all([refresh(), showLanguage(app.settings.lang), matchWindows()]);
    app.loaded = true;
    showFocus(b.focusRun);
    ended.forEach(focusDone);
    void loadOpenTasks();
    const cmd = backend.startCommand();
    if (cmd) runCommand(cmd);
    backend.onCommand(runCommand);
    backend.onDataChanged(() => { void reloadData(); void loadMail(); if (app.peopleRead) void loadPeople(); });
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
    if ((TREND_WEEKS as readonly unknown[]).includes(s.trendWeeks)) app.trendWeeks = s.trendWeeks;
    if (typeof s.dayClosed === 'string') app.dayClosed = s.dayClosed;
    if (Array.isArray(s.habitSkips)) app.habitSkips = s.habitSkips.filter((k: unknown) => typeof k === 'string').slice(-50);
  } catch { /* first start */ }
}
export function saveUi() {
  try { localStorage.setItem(UI_KEY, JSON.stringify({ space: app.space, view: app.cal.view, section: app.section, trendWeeks: app.trendWeeks, dayClosed: app.dayClosed, habitSkips: app.habitSkips })); } catch { /* ignore */ }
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
  else if (cmd === 'focus') { app.nav = 'today'; if (!app.focus.on || app.focus.rest) startFocus(app.settings.focusMin, ''); }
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

/** The address book of an account, by name. */
export function contactsOf(a: Account) { return a.kind === 'google' ? 'Google Contacts' : a.kind === 'microsoft' ? 'Outlook' : a.name; }
/** Whether an account has contacts that can be synced. */
export const hasContacts = (a: Account) => a.kind === 'google' || a.kind === 'microsoft' || a.kind === 'caldav';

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
  // Not in the way of what is on screen.
  if (app.loaded) void loadOpenTasks();
}
let openSeq = 0;
/** Reads the tasks not done; the last answer counts. */
async function loadOpenTasks() {
  const mine = ++openSeq;
  try { const list = await backend.openTasks(); if (mine === openSeq) { app.openTasks = list; app.openRead = true; } } catch { /* the next read tries again */ }
}
/** Whether the items of these days are already read. */
export const inRange = (from: string, to: string) => from >= range.from && to <= range.to;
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
/** One time of an event that repeats at Google or Microsoft: it can be changed alone or with every time. */
export const timeOfSeries = (it: Item) => !!it.remote?.recurring && ['google', 'microsoft'].includes(calById(it.calendar)?.source ?? '');
/** One time of an item that repeats in TimeStack: it can be changed alone, with the later ones, or with every time. */
export const repeatsHere = (it: Item) => !!it.series && !it.remote;
/** For a change that is about one time only, such as moving it. */
export const onlyThis = (it: Item): Scope | undefined => (repeatsHere(it) ? 'one' : undefined);
/** Whether it can be changed here: not in a subscribed calendar, nor a series only its own calendar can change. */
export const canEdit = (it: Item) => { const c = calById(it.calendar); return !!c && !c.readOnly && (!it.remote?.recurring || timeOfSeries(it)); };
/** Saves items as they were. What their calendar says of them now stays, so it takes the change. */
async function putBack(items: Item[]) {
  try {
    for (const x of items) {
      const now = app.items.find((i) => i.id === x.id) ?? app.openTasks.find((i) => i.id === x.id);
      await backend.saveItem($state.snapshot({ ...x, remote: now ? now.remote : x.remote }) as Item);
    }
  } catch (e) { fail(e); }
  await refresh().catch(fail);
}
/**
 * Saves an item. With a message, also an empty one that is not shown, Ctrl+Z takes it back.
 * `moved`: it as it was, for a change made in place, whose message offers Undo and not Show.
 */
export async function saveItem(it: Item, message?: string, scope?: Scope, moved?: Item) {
  const was = $state.snapshot(moved ?? app.items.find((x) => x.id === it.id)) as Item | undefined;
  if (moved) scope ??= onlyThis(it);
  const alone = scope === 'one' && repeatsHere(it);
  try {
    const saved = await backend.saveItem($state.snapshot(it) as Item, scope);
    await refresh();
    // One time that is changed alone becomes an item of its own.
    if (alone && app.cal.sel === it.id) app.cal.sel = saved.id;
    lastUndo = null;
    if (message !== undefined) {
      // Times of a series are not put back one by one, but for one changed alone.
      const undo = alone && was ? () => { void backend.deleteItem(saved.id).then(() => backend.saveItem(was)).then(refresh).catch(fail); }
        : scope || it.series || it.repeat || was?.repeat || it.remote?.recurring ? null
        : () => { void (was ? putBack([was]) : backend.deleteItem(saved.id).then(refresh).catch(fail)); };
      if (moved && undo) toast(message, { action: msg('Undo'), fn: undo, stays: true });
      else { if (message) toast(message, { action: msg('Show'), fn: () => openItem(saved.id) }); lastUndo = undo && { fn: undo, stays: true }; }
    }
    return saved;
  } catch (e) { fail(e); return null; }
}
/** Deletes an item; one of a series asks for this time or every time first. */
export function askDelete(it: Item) {
  if (it.series || it.remote?.recurring) app.dialog = { kind: 'delete', item: it };
  else void deleteItem(it);
}
export async function deleteItem(it: Item, scope: Scope = 'one') {
  // One time of an event that repeats at Google or Microsoft, or every time; here also the later ones.
  const remote = !!it.remote?.recurring, here = repeatsHere(it), all = scope === 'all', was = $state.snapshot(it) as Item;
  try {
    await backend.deleteItem(all && it.series && !here ? it.series : it.id, remote || here ? scope : undefined);
    if (app.cal.sel === it.id) app.cal.sel = null;
    await refresh();
    const day = { title: it.title, date: fmtDayKey(it.date) };
    if (here && scope === 'one') toast(tr('Removed “{title}” on {date}.', day), { action: msg('Undo'), fn: () => { void backend.saveItem(was).then(refresh).catch(fail); }, stays: true });
    else if (it.series || remote) { lastUndo = null; toast(all ? tr('Deleted every “{title}”.', { title: it.title }) : scope === 'following' ? tr('Deleted “{title}” from {date} on.', day) : tr('Removed “{title}” on {date}.', day)); }
    else toast(tr('Deleted “{title}”.', { title: it.title }), { action: msg('Undo'), fn: () => { void saveItem(it); }, stays: true });
  } catch (e) { fail(e); }
}
/** Checks an item off, or takes that back. `undo`: says so, with Undo, for a list the task leaves. */
export async function toggleDone(it: Item, undo = false) {
  const before = progressNow();
  const saved = await saveItem({ ...it, done: !it.done });
  // Ticking a habit's session logs the habit for its day, and unticking it takes that back.
  const h = saved && it.habit ? app.habits.find((x) => x.id === it.habit) : undefined;
  if (h && h.done.includes(it.date) === it.done) {
    const done = it.done ? h.done.filter((d) => d !== it.date) : [...h.done, it.date];
    try { await saveHabit({ ...h, done }); } catch (e) { fail(e); }
  }
  if (saved) lastUndo = { fn: () => { void toggleDone({ ...it, done: !it.done }); }, stays: true };
  if (!saved || it.kind !== 'task') return;
  let news: string | null = null;
  if (app.progressReady) {
    try { app.doneTasks = await backend.doneTasks(); if (!it.done) news = progressNews(before); } catch { /* counted at the next read */ }
  }
  if (undo && !it.done) toast([tr('Checked off “{title}”.', { title: it.title }), news].filter(Boolean).join(' '), { action: msg('Undo'), fn: () => { void toggleDone({ ...it, done: !it.done }); }, stays: true });
  else if (news) toastMore(news);
}
/** Moves tasks to today. A time that has passed today is taken off, so the task is free to plan. */
export async function moveToToday(tasks: Item[]) {
  try {
    for (const x of tasks) {
      const gone = x.start !== null && x.start <= app.now;
      await backend.saveItem($state.snapshot({ ...x, date: app.today, endDate: null, start: gone ? null : x.start, end: gone ? null : x.end }), onlyThis(x));
    }
    toast(tasks.length === 1 ? tr('Moved “{title}” to today.', { title: tasks[0].title }) : trn(tasks.length, 'Moved {n} task to today.', 'Moved {n} tasks to today.'),
      { action: msg('Undo'), fn: () => { void putBack(tasks); }, stays: true });
  } catch (e) { fail(e); }
  await refresh().catch(fail);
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
    lastUndo = { fn: () => { void backend.deleteItem(it.id).then(refresh).catch(fail); }, stays: true };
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
  await saveItem({ ...task, date: app.today, start: from, end: Math.min(from + len, 1440) }, tr('Planned “{title}”.', { title: task.title }), onlyThis(task));
}

// ------------------------------------------------------------ AI (docs/features/31-ai.md)
const AI_KIND: Record<string, string> = {
  summary: msg('Summarize'), reply: msg('Draft reply'), dates: msg('Find dates'), ask: msg('Ask'), brief: msg('Brief'), write: msg('Write with AI'), rewrite: msg('Rewrite'), opening: msg('Suggest how to begin'),
  quick: msg('Reply ideas'), slots: msg('Offer my free times'), quickadd: msg('Quick add with AI'), triage: msg('What needs me'), askmail: msg('Ask your mail'), plan: msg('Plan my day'), habit: msg('Plan a habit'), prep: msg('Prepare'), review: msg('Weekly review'),
};
/** Runs an AI request; the first time of each kind (with Show what will be sent on), shows what leaves the PC and asks. */
export async function aiRun<T>(kind: string, id: string | null, run: () => Promise<T>, draft?: AiDraft, note?: string): Promise<T | null> {
  if (app.settings.aiPreview && !(app.settings.aiSeen ?? []).includes(kind)) {
    const text = await backend.aiPreview(kind, id, draft, note);
    const [ok, always] = await new Promise<[boolean, boolean]>((resolve) => {
      app.aiPreview = { kind: AI_KIND[kind] ? tr(AI_KIND[kind]) : kind, text, resolve: (o, a = false) => resolve([o, a]) };
    });
    app.aiPreview = null;
    if (!ok) return null;
    app.settings.aiSeen = [...(app.settings.aiSeen ?? []), kind];
    if (always) {
      app.settings.aiPreview = false;
      toast(tr('AI requests now send directly. Settings › AI › Show what will be sent turns this back on.'), {
        action: msg('Settings'), fn: () => { app.nav = 'settings'; app.section = 'ai'; saveUi(); },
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
