// The window's state and the actions that change it. Data lives in Rust;
// this keeps what is on screen and asks the backend for the rest.
// Feature doc: docs/features/03-window-shell.md
import { backend } from './backend';
import { defaultSettings, type Account, type Calendar, type Countdown, type DraftIn, type Habit, type Item, type MailBody, type Message, type Nav, type Settings, type Space } from './types';
import { addKey, daysBetween, keyOf, nowMinutes, parseKey, startOfWeek, todayKey } from './time';
import { freeGaps } from './day';
import { applyLook } from './look';

export type CalView = 'day' | 'week' | 'month' | 'agenda';
export interface Toast { msg: string; action?: string; fn?: () => void; n: number }
export type Dialog = { kind: 'habit'; habit: Habit } | { kind: 'countdown'; countdown: Countdown } | { kind: 'account'; pick?: 'google' | 'microsoft' | 'caldav' | 'ics' | 'file' | 'imap'; mailbox?: { name: string; address: string; imap: string; smtp: string } } | { kind: 'delete'; item: Item } | { kind: 'addresses'; account: Account } | null;

const UI_KEY = 'timestack-ui';

class AppState {
  loaded = $state(false);
  /** The app lock is locked: only the lock screen shows. */
  locked = $state(false);
  /** The database file is encrypted on disk. */
  encrypted = $state(false);
  /** A portable copy, whose database is left unencrypted. */
  portable = $state(false);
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
  palette = $state<null | 'cmd' | 'quick'>(null);
  quickPrefill = $state('');
  editor = $state<Item | null>(null);
  dialog = $state<Dialog>(null);
  toast = $state<Toast | null>(null);
  update = $state<import('./types').UpdateOffer | null>(null);
  aiPreview = $state<{ kind: string; text: string; resolve: (ok: boolean) => void } | null>(null);
  focus = $state({ on: false, paused: false, total: 1500, left: 1500, label: '' });
  focusLog = $state<Record<string, number>>({});
  mail = $state({ folder: 'inbox', chips: [] as string[], q: '', sel: null as string | null, list: [] as Message[], counts: {} as Record<string, number>, body: null as MailBody | null, images: [] as string[], needs: [] as Message[] });
  compose = $state<(DraftIn & { title: string }) | null>(null);
}

export const app = new AppState();
// The browser sample exposes the state so e2e tests can check numbers against the items.
if (app.sample) Object.assign(globalThis, { __timestack: app, __timestackRun: (cmd: string) => runCommand(cmd) });
let range = { from: '', to: '' };

// ------------------------------------------------------------ lookups
export const spaceById = (id: string | null | undefined) => app.spaces.find((s) => s.id === id);
export const spaceName = (id: string | null | undefined) => spaceById(id)?.name ?? 'Every space';
export const calById = (id: string) => app.calendars.find((c) => c.id === id);
export function spaceOf(it: Item): string { return it.space ?? calById(it.calendar)?.space ?? ''; }
export const inSpace = (sp: string) => app.space === 'all' || !sp || sp === app.space;
export const weekStartKey = (k: string) => keyOf(startOfWeek(parseKey(k), app.settings.weekStart));

export const LENSES: { id: string; name: string; test: (it: Item) => boolean }[] = [
  { id: 'email', name: 'From email', test: (it) => it.fromEmail },
  { id: 'deep', name: 'Deep work', test: (it) => it.kind === 'focus' },
  { id: 'travel', name: 'Travel', test: (it) => it.icon === 'travel' || it.tags.includes('travel') },
  { id: 'evenings', name: 'Evenings', test: (it) => it.start !== null && it.start >= 18 * 60 },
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
export function toast(msg: string, opt: { action?: string; fn?: () => void } = {}) {
  clearTimeout(toastTimer);
  app.toast = { msg, ...opt, n: Date.now() };
  toastTimer = setTimeout(() => { app.toast = null; }, 4500);
}
export function fail(e: unknown) { toast(typeof e === 'string' ? e : e instanceof Error ? e.message : 'Something went wrong.'); }

// ------------------------------------------------------------ loading
export async function load() {
  try {
    const b = await backend.bootstrap();
    app.version = b.version;
    app.dataDir = b.dataDir;
    app.dbBytes = b.dbBytes;
    app.encrypted = b.encrypted;
    app.portable = b.portable;
    app.today = b.today;
    app.settings = { ...defaultSettings(), ...b.settings, keys: { ...defaultSettings().keys, ...(b.settings.keys ?? {}) } };
    app.spaces = b.spaces;
    app.calendars = b.calendars;
    app.habits = b.habits;
    app.countdowns = b.countdowns;
    app.accounts = b.accounts;
    app.providers = b.providers;
    restoreUi();
    app.nav = app.settings.startView;
    if (app.settings.calView !== 'last') app.cal.view = app.settings.calView;
    applyLook();
    await refresh();
    app.loaded = true;
    const cmd = backend.startCommand();
    if (cmd) runCommand(cmd);
    backend.onCommand(runCommand);
    backend.onDataChanged(() => { void reloadData(); void loadMail(); });
    // A sync that found nothing new: only the accounts' "Synced" times moved.
    backend.onAccountsChanged(() => { backend.accounts().then((a) => { app.accounts = a; }).catch(() => { /* the next sync tries again */ }); });
  backend.onUpdate((offer) => { app.update = offer; });
    backend.onMail((ev, detail) => { if (ev === 'sent') { toast('Sent.'); void loadMail(); } else toast(`Not sent yet: ${detail} It tries again in a minute.`); });
    void loadMail();
    setInterval(tick, 20_000);
  } catch (e) {
    app.error = typeof e === 'string' ? e : e instanceof Error ? e.message : 'TimeStack could not read its data.';
  }
}

function restoreUi() {
  try {
    const s = JSON.parse(localStorage.getItem(UI_KEY) ?? '{}');
    if (typeof s.space === 'string' && (s.space === 'all' || spaceById(s.space))) app.space = s.space;
    if (['day', 'week', 'month', 'agenda'].includes(s.view)) app.cal.view = s.view;
    if (typeof s.section === 'string') app.section = s.section;
    if (s.focusLog && typeof s.focusLog === 'object') app.focusLog = s.focusLog;
  } catch { /* first start */ }
}
export function saveUi() {
  try { localStorage.setItem(UI_KEY, JSON.stringify({ space: app.space, view: app.cal.view, section: app.section, focusLog: app.focusLog })); } catch { /* ignore */ }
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
  else if (cmd.startsWith('open:')) {
    const id = cmd.slice(5);
    const it = app.items.find((i) => i.id === id || i.series === id);
    if (it) openItem(it.id); else app.nav = 'calendar';
  }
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
  const from = [monthStart, weekStartKey(app.today), addKey(app.cal.cursor, -1)].sort()[0];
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
export async function saveItem(it: Item, message?: string) {
  try {
    const saved = await backend.saveItem($state.snapshot(it) as Item);
    await refresh();
    if (message) toast(message, { action: 'Show', fn: () => openItem(saved.id) });
    return saved;
  } catch (e) { fail(e); return null; }
}
export async function deleteItem(it: Item, all = false) {
  try {
    await backend.deleteItem(all && it.series ? it.series : it.id);
    if (app.cal.sel === it.id) app.cal.sel = null;
    await refresh();
    if (it.series) toast(all ? `Deleted every “${it.title}”.` : `Removed “${it.title}” on ${parseKey(it.date).toLocaleDateString('en-US', { weekday: 'short', month: 'short', day: 'numeric' })}.`);
    else toast(`Deleted “${it.title}”.`, { action: 'Undo', fn: () => { void saveItem(it); } });
  } catch (e) { fail(e); }
}
export async function toggleDone(it: Item) { await saveItem({ ...it, done: !it.done }); }
export function openItem(id: string) {
  const it = app.items.find((i) => i.id === id);
  app.nav = 'calendar';
  app.cal.sel = id;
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
    toast(`Added “${it.title}” on ${parseKey(it.date).toLocaleDateString('en-US', { weekday: 'short', month: 'short', day: 'numeric' })}.`, { action: 'Show', fn: () => openItem(it.id) });
  } catch (e) { fail(e); }
}

/** Free time today from now (or 8:00) until 22:00, at least 45 minutes. */
export function freeToday(timed: Item[]) {
  const from = Math.max(8 * 60, Math.ceil(app.now / 15) * 15);
  return freeGaps(timed.map((t) => ({ from: t.start ?? 0, to: t.end ?? 0 })), from, 22 * 60, 45);
}

/** Plans a task without a time into a free gap. */
export async function planTask(task: Item, from: number) {
  const len = task.estimate ?? app.settings.evLen;
  await saveItem({ ...task, date: app.today, start: from, end: Math.min(from + len, 1440) }, `Planned “${task.title}”.`);
}

// ------------------------------------------------------------ focus timer (docs/features/22-focus-timer.md)
let focusTimer: ReturnType<typeof setInterval> | undefined;
export function startFocus(min: number, label: string) {
  Object.assign(app.focus, { on: true, paused: false, total: min * 60, left: min * 60, label });
  clearInterval(focusTimer);
  focusTimer = setInterval(() => {
    if (app.focus.paused) return;
    app.focus.left -= 1;
    if (app.focus.left <= 0) endFocus(true);
  }, 1000);
  toast(`Focus for ${min} minutes${label ? `: ${label}` : ''}.`);
}
export function endFocus(finished: boolean) {
  clearInterval(focusTimer);
  const mins = Math.round((app.focus.total - Math.max(app.focus.left, 0)) / 60);
  app.focus.on = false;
  app.focusLog[app.today] = (app.focusLog[app.today] ?? 0) + mins;
  saveUi();
  toast(finished ? `Focus done: ${Math.round(app.focus.total / 60)} minutes. Take a short break.` : `Focus stopped after ${mins} ${mins === 1 ? 'minute' : 'minutes'}. It counts toward today.`);
}
export function focusMinutesThisWeek() {
  const ws = weekStartKey(app.today);
  return Object.entries(app.focusLog).filter(([k]) => k >= ws && k <= app.today).reduce((a, [, v]) => a + v, 0) + (app.focus.on ? Math.round((app.focus.total - app.focus.left) / 60) : 0);
}
export function focusStreak() {
  let n = 0, k = app.today;
  if (!(app.focusLog[k] > 0)) k = addKey(k, -1);
  while (app.focusLog[k] > 0) { n++; k = addKey(k, -1); }
  return n;
}

// ------------------------------------------------------------ habits and countdowns (docs/features/23-habits.md)
export async function saveHabit(h: Habit) {
  await backend.saveHabit($state.snapshot(h) as Habit);
  const i = app.habits.findIndex((x) => x.id === h.id);
  if (i >= 0) app.habits[i] = h; else app.habits.push(h);
}
export async function logHabit(h: Habit) {
  const done = h.done.includes(app.today) ? h.done.filter((d) => d !== app.today) : [...h.done, app.today];
  await saveHabit({ ...h, done }).catch(fail);
}
export const habitWeek = (h: Habit) => { const ws = weekStartKey(app.today); return h.done.filter((d) => d >= ws && d < addKey(ws, 7)).length; };
export function habitStreak(h: Habit): number {
  if (h.perWeek >= 7) { let n = 0, k = h.done.includes(app.today) ? app.today : addKey(app.today, -1); while (h.done.includes(k)) { n++; k = addKey(k, -1); } return n; }
  let n = 0, ws = addKey(weekStartKey(app.today), -7);
  const count = (s: string) => h.done.filter((d) => d >= s && d < addKey(s, 7)).length;
  if (count(weekStartKey(app.today)) >= h.perWeek) n++;
  while (count(ws) >= h.perWeek && n < 520) { n++; ws = addKey(ws, -7); }
  return n;
}
/** The next free slot for a habit: today after now, then the coming days, 8:00 to 21:00. */
export async function nextSlot(minutes: number): Promise<{ date: string; start: number } | null> {
  const items = await backend.itemsBetween(app.today, addKey(app.today, 6));
  for (let d = 0; d < 7; d++) {
    const k = addKey(app.today, d);
    const busy = items.filter((i) => i.date === k && i.start !== null).map((i) => ({ from: i.start ?? 0, to: i.end ?? 0 }));
    const from = d === 0 ? Math.max(8 * 60, Math.ceil(app.now / 30) * 30) : 8 * 60;
    const g = freeGaps(busy, from, 21 * 60, minutes)[0];
    if (g) return { date: k, start: g.from };
  }
  return null;
}
export async function planHabit(h: Habit) {
  const slot = await nextSlot(h.minutes);
  if (!slot) { toast(`No free ${h.minutes} minutes in the next week.`); return; }
  const it = await newItem({ title: h.title, space: h.space, date: slot.date, start: slot.start, end: slot.start + h.minutes, icon: 'star' });
  await saveItem(it, `Planned “${h.title}”.`);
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

export async function loadMail() {
  const accounts = spaceMailIds();
  if (!mailAccounts().length) { app.mail.list = []; app.mail.counts = {}; app.mail.needs = []; return; }
  const [list, counts, inbox] = await Promise.all([
    backend.mailList({ folder: app.mail.folder, accounts, unread: app.mail.chips.includes('unread'), starred: app.mail.chips.includes('starred'), files: app.mail.chips.includes('att'), query: app.mail.q, offset: 0 }),
    backend.mailCounts(accounts),
    backend.mailList({ folder: 'inbox', accounts, unread: false, starred: false, files: false, query: '', offset: 0 }),
  ]);
  app.mail.list = app.mail.chips.includes('plan') ? list.filter((m) => m.suggestion) : list;
  app.mail.counts = counts;
  app.mail.needs = inbox.filter((m) => !m.muted && (m.needsReply || (m.suggestion && !m.tasked))).slice(0, 3);
}

export async function openMail(id: string) {
  app.mail.sel = id;
  app.mail.body = null;
  const m = app.mail.list.find((x) => x.id === id);
  app.mail.body = await backend.mailBody(id);
  if (m?.unread && app.settings.markRead !== 'Never') {
    const read = async () => { if (app.mail.sel === id) { m.unread = false; await backend.mailAction([id], 'read').catch(fail); void loadMail(); } };
    if (app.settings.markRead === 'After 3 seconds') setTimeout(read, 3000); else await read();
  }
}

export async function mailDo(ids: string[], action: string, message?: string) {
  if (!ids.length) return;
  const moving = ['archive', 'trash', 'spam', 'inbox'].includes(action) || action.startsWith('snooze:');
  if (moving && ids.includes(app.mail.sel ?? '')) {
    const i = app.mail.list.findIndex((m) => m.id === app.mail.sel);
    const next = app.mail.list.filter((m) => !ids.includes(m.id))[Math.max(0, i)] ?? null;
    app.mail.sel = next?.id ?? null;
    app.mail.body = next ? await backend.mailBody(next.id) : null;
  }
  try {
    await backend.mailAction(ids, action);
    await loadMail();
    const undo = { archive: 'inbox', trash: 'inbox', spam: 'inbox', star: 'unstar', pin: 'unpin', mute: 'unmute' }[action];
    if (message) toast(message, undo ? { action: 'Undo', fn: () => { void backend.mailAction(ids, undo).then(loadMail); } } : {});
  } catch (e) { fail(e); await loadMail(); }
}

export function newMail(init: Partial<DraftIn & { title: string }> = {}) {
  const accounts = mailAccounts();
  const inSpace = accounts.find((a) => app.space !== 'all' && a.space === app.space) ?? accounts[0];
  if (!inSpace) { toast('Add a mailbox under Settings › Accounts first.'); return; }
  const account = init.account ?? inSpace.id;
  const sig = (app.settings as unknown as { sigs?: Record<string, string> }).sigs?.[account];
  app.compose = { account, from: '', to: '', cc: '', subject: '', html: sig ? `<p><br></p><p>--<br>${sig.replace(/\n/g, '<br>')}</p>` : '', inReplyTo: '', sendAt: null, files: [], calendar: null, title: 'New mail', ...init };
}

const quote = (m: Message, body: MailBody | null) =>
  `<p><br></p><p>On ${new Date(m.date).toLocaleString('en-US', { dateStyle: 'medium', timeStyle: 'short' })}, ${m.from.name || m.from.address} wrote:</p><blockquote style="margin:0 0 0 8px;padding-left:8px;border-left:2px solid #ccc">${body?.html || body?.text || m.snippet}</blockquote>`;

/** Every address an account sends from: its own, then the others. */
export const addressesOf = (a: Account) => [a.user, ...(a.aliases ?? [])];

export function replyTo(m: Message, mode: 'reply' | 'replyall' | 'forward') {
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
    html: quote(m, app.mail.body),
  });
}

/** Sends after the Undo time; the toast offers Undo while it waits. */
export async function sendMail(d: DraftIn) {
  try {
    const id = await backend.mailSend($state.snapshot(d) as DraftIn);
    app.compose = null;
    const later = d.sendAt && d.sendAt > Date.now() + 60_000;
    toast(later ? `Scheduled for ${new Date(d.sendAt ?? 0).toLocaleString('en-US', { weekday: 'short', hour: 'numeric', minute: '2-digit' })}.` : 'Sending…', {
      action: 'Undo',
      fn: () => { void backend.mailUnsend(id).then((draft) => { if (draft) { app.compose = { ...JSON.parse(draft), files: [], title: 'New mail' }; toast('Not sent. The email is open again.'); } else toast('It was already sent.'); }); },
    });
  } catch (e) { fail(e); }
}

/** Free times in the next three working days, for a reply. */
export function freeTimesText(): string {
  const out: string[] = [];
  for (let d = 0; out.length < 3 && d < 10; d++) {
    const k = addKey(app.today, d), wd = parseKey(k).getDay();
    if (wd === 0 || wd === 6) continue;
    const busy = app.items.filter((i) => i.date === k && i.start !== null).map((i) => ({ from: i.start ?? 0, to: i.end ?? 0 }));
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
const AI_KIND: Record<string, string> = { summary: 'Summarize', reply: 'Draft reply', dates: 'Find dates', ask: 'Ask', brief: 'Brief' };
/** Runs an AI request; the first time of each kind (with Show what will be sent on), shows what leaves the PC and asks. */
export async function aiRun<T>(kind: string, id: string | null, run: () => Promise<T>): Promise<T | null> {
  if (app.settings.aiPreview && !(app.settings.aiSeen ?? []).includes(kind)) {
    const text = await backend.aiPreview(kind, id);
    const ok = await new Promise<boolean>((resolve) => { app.aiPreview = { kind: AI_KIND[kind] ?? kind, text, resolve }; });
    app.aiPreview = null;
    if (!ok) return null;
    app.settings.aiSeen = [...(app.settings.aiSeen ?? []), kind];
    settingsChanged();
  }
  return run();
}
