// The window's state and the actions that change it. Data lives in Rust;
// this keeps what is on screen and asks the backend for the rest.
// Feature doc: docs/features/03-window-shell.md
import { backend } from './backend';
import { defaultSettings, type Account, type Calendar, type Countdown, type Habit, type Item, type Nav, type Settings, type Space } from './types';
import { addKey, daysBetween, keyOf, nowMinutes, parseKey, startOfWeek, todayKey } from './time';
import { freeGaps } from './day';
import { applyLook } from './look';

export type CalView = 'day' | 'week' | 'month' | 'agenda';
export interface Toast { msg: string; action?: string; fn?: () => void; n: number }
export type Dialog = { kind: 'habit'; habit: Habit } | { kind: 'countdown'; countdown: Countdown } | { kind: 'account' } | { kind: 'delete'; item: Item } | null;

const UI_KEY = 'timestack-ui';

class AppState {
  loaded = $state(false);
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
  focus = $state({ on: false, paused: false, total: 1500, left: 1500, label: '' });
  focusLog = $state<Record<string, number>>({});
}

export const app = new AppState();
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
    autoSwitch();
    applyLook();
    await refresh();
    app.loaded = true;
    const cmd = backend.startCommand();
    if (cmd) runCommand(cmd);
    backend.onCommand(runCommand);
    backend.onDataChanged(() => { void reloadData(); });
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
  autoSwitch();
}

export function runCommand(cmd: string) {
  if (cmd === 'quick') openQuick('');
  else if (cmd === 'today') app.nav = 'today';
  else if (cmd.startsWith('open:')) {
    const id = cmd.slice(5);
    const it = app.items.find((i) => i.id === id || i.series === id);
    if (it) openItem(it.id); else app.nav = 'calendar';
  }
}

/** Reads accounts, calendars and items again, after a sync. */
export async function reloadData() {
  const b = await backend.bootstrap();
  app.accounts = b.accounts;
  app.calendars = b.calendars;
  app.dbBytes = b.dbBytes;
  await refresh();
}

/** Loads the items around the calendar's cursor and today. */
export async function refresh() {
  const c = parseKey(app.cal.cursor);
  const monthStart = keyOf(startOfWeek(new Date(c.getFullYear(), c.getMonth(), 1), app.settings.weekStart));
  const from = [monthStart, weekStartKey(app.today), addKey(app.cal.cursor, -1)].sort()[0];
  const to = [addKey(monthStart, 42), addKey(app.today, 21), addKey(app.cal.cursor, 15)].sort().reverse()[0];
  range = { from, to };
  app.items = await backend.itemsBetween(from, to);
}
export async function ensureRange() {
  const c = app.cal.cursor;
  if (c < range.from || addKey(c, 14) > range.to || app.cal.view === 'month') await refresh();
}

// ------------------------------------------------------------ settings and spaces
let saveTimer: ReturnType<typeof setTimeout> | undefined;
let savePending = false;
function writeSettings() {
  savePending = false;
  backend.saveSettings($state.snapshot(app.settings) as Settings).catch(fail);
}
export function settingsChanged() {
  applyLook();
  autoSwitch();
  clearTimeout(saveTimer);
  savePending = true;
  saveTimer = setTimeout(writeSettings, 250);
}
/** Saves a change still waiting for its debounce, as the window closes. */
export function flushSettings() {
  if (savePending) { clearTimeout(saveTimer); writeSettings(); }
}
if (typeof window !== 'undefined') window.addEventListener('pagehide', flushSettings);

/** The first space whose active hours contain now. */
export function activeSpaceNow(): Space | undefined {
  const d = new Date(), wd = d.getDay(), m = d.getHours() * 60 + d.getMinutes();
  return app.spaces.find((s) => { const r = s.schedule[wd]; return !!r && m >= r.from && m < r.to; });
}
let lastAuto = '';
function autoSwitch() {
  if (!app.settings.autoSwitch) return;
  const a = activeSpaceNow()?.id ?? 'all';
  if (a !== lastAuto) { lastAuto = a; app.space = a; saveUi(); }
}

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
