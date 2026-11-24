// Sample data for `npm run dev` and browser tests: made-up spaces, events,
// tasks, habits and countdowns around today, kept in localStorage.
import type { Backend } from './index';
import type { Bootstrap, Calendar, Countdown, Habit, IconName, Item, ItemKind, Settings, Space } from '../types';
import { addKey, keyOf, startOfWeek, todayKey } from '../time';
import { parseQuick } from '../quick';

const KEY = 'timestack-sample-v1';
const H = (h: number, m = 0) => h * 60 + m;
const all = (from: number, to: number) => ({ from, to });
const weekdays = [null, all(540, 1080), all(540, 1080), all(540, 1080), all(540, 1080), all(540, 1080), null];

interface Db { settings: Partial<Settings>; spaces: Space[]; calendars: Calendar[]; items: Item[]; habits: Habit[]; countdowns: Countdown[]; seq: number }

function seed(): Db {
  const today = todayKey();
  const ws = keyOf(startOfWeek(new Date(), 1));
  let n = 0;
  const items: Item[] = [];
  const add = (date: string, start: number | null, end: number | null, title: string, space: string, x: Partial<Item> = {}) => {
    const kind: ItemKind = x.kind ?? 'event';
    items.push({ id: `s${++n}`, kind, title, calendar: 'local', space, date, endDate: null, start, end, icon: (x.icon ?? (kind === 'task' ? 'task' : 'meet')) as IconName,
      location: '', notes: '', tags: [], done: false, estimate: null, fromEmail: false, updated: 0, ...x });
  };
  for (let d = -7; d < 21; d++) {
    const k = addKey(ws, d), wd = new Date(k + 'T00:00').getDay();
    if (wd >= 1 && wd <= 5) {
      add(k, H(9, 30), H(9, 45), 'Standup', 'work', { icon: 'call', notes: 'Daily, 15 minutes.' });
      if (wd === 2 || wd === 4) add(k, H(14), H(15), 'Design review', 'work', { location: 'Room 4' });
      if (wd === 3) add(k, H(10), H(12), 'Focus: write the RFC', 'work', { kind: 'focus', icon: 'focus' });
    }
    if (wd === 1 || wd === 3 || wd === 5) add(k, H(18, 30), H(19, 30), 'Gym', 'life', { icon: 'fit' });
    if (wd === 6) add(k, H(10), H(12), 'Studio: mixing session', 'studio', { icon: 'build' });
  }
  add(today, H(11), H(11, 30), '1:1 with Priya', 'work', { icon: 'call' });
  add(today, H(11, 15), H(12), 'Vendor call', 'work', { icon: 'call' });
  add(today, H(12, 30), H(13, 30), 'Lunch with Sam', 'life', { icon: 'food', location: 'Noodle bar' });
  add(today, H(16), H(17), 'Sprint planning', 'work', { location: 'Room 2' });
  add(today, null, null, 'Pay rent', 'life', { kind: 'task', estimate: 10 });
  add(today, null, null, 'Review pull requests', 'work', { kind: 'task', estimate: 45 });
  add(today, null, null, 'Book flights', 'life', { kind: 'task', estimate: 30, done: true });
  add(today, null, null, 'Export stems', 'studio', { kind: 'task', estimate: 60 });
  add(addKey(today, 1), H(8), H(9), 'Dentist', 'life', { icon: 'health', location: 'Dr. Lee' });
  add(addKey(today, 9), null, null, 'Tokyo', 'life', { icon: 'travel', endDate: addKey(today, 15), tags: ['travel'] });
  return {
    settings: {},
    spaces: [
      { id: 'life', name: 'Life', color: '#C4314B', schedule: [all(0, 1440), all(1080, 1440), all(1080, 1440), all(1080, 1440), all(1080, 1440), all(1080, 1440), all(0, 1440)], hold: false, goalHours: 14 },
      { id: 'work', name: 'Work', color: '#0F6CBD', schedule: weekdays, hold: true, goalHours: 35 },
      { id: 'studio', name: 'Studio', color: '#CA5010', schedule: Array(7).fill(all(0, 1440)), hold: false, goalHours: 8 },
    ],
    calendars: [{ id: 'local', name: 'On this PC', source: 'local', account: '', color: null, space: null, visible: true, readOnly: false }],
    items,
    habits: [
      { id: 'h1', title: 'Gym', space: 'life', perWeek: 3, minutes: 60, done: [ws] },
      { id: 'h2', title: 'Read', space: 'life', perWeek: 7, minutes: 20, done: [addKey(today, -1), addKey(today, -2)] },
      { id: 'h3', title: 'Practice piano', space: 'studio', perWeek: 4, minutes: 30, done: [] },
    ],
    countdowns: [
      { id: 'c1', title: 'Tokyo', date: addKey(today, 9), space: 'life' },
      { id: 'c2', title: 'Product launch', date: addKey(today, 23), space: 'work' },
    ],
    seq: 100,
  };
}

function load(): Db {
  try { const s = localStorage.getItem(KEY); if (s) return JSON.parse(s) as Db; } catch { /* fall back to new sample data */ }
  return seed();
}

export function sampleBackend(): Backend {
  let db = load();
  const save = () => { try { localStorage.setItem(KEY, JSON.stringify(db)); } catch { /* private mode */ } };
  const id = () => `x${Date.now().toString(36)}${(++db.seq).toString(36)}`;
  const ok = async () => { save(); };
  const settingsLen = () => Number(db.settings.evLen ?? 30);
  return {
    kind: 'sample',
    bootstrap: async (): Promise<Bootstrap> => ({ version: '0.1.0', dataDir: '%LOCALAPPDATA%\\TimeStack', device: 'sample', today: todayKey(),
      settings: db.settings, spaces: db.spaces, calendars: db.calendars, habits: db.habits, countdowns: db.countdowns, dbBytes: JSON.stringify(db).length }),
    ready: async () => {},
    itemsBetween: async (from, to) => db.items.filter((i) => i.date <= to && (i.endDate ?? i.date) >= from)
      .sort((a, b) => a.date.localeCompare(b.date) || (a.start ?? -1) - (b.start ?? -1)),
    openTasks: async () => db.items.filter((i) => i.kind === 'task' && !i.done),
    saveItem: async (item) => { const it = { ...item, updated: Date.now() }; const i = db.items.findIndex((x) => x.id === it.id); if (i >= 0) db.items[i] = it; else db.items.push(it); save(); return it; },
    deleteItem: async (iid) => { db.items = db.items.filter((x) => x.id !== iid); save(); },
    searchItems: async (q) => { const t = q.toLowerCase().split(/\s+/).filter(Boolean); return db.items.filter((i) => t.every((w) => `${i.title} ${i.location} ${i.notes}`.toLowerCase().includes(w))).slice(0, 50); },
    parseQuick: async (text) => parseQuick(text, todayKey(), settingsLen()),
    quickAdd: async (text, space) => {
      const q = parseQuick(text, todayKey(), settingsLen());
      const named = q.space ? db.spaces.find((s) => s.id === q.space || s.name.toLowerCase() === q.space) : undefined;
      const it: Item = { id: id(), kind: q.task ? 'task' : 'event', title: q.title || 'New event', calendar: 'local', space: named?.id ?? space, date: q.date, endDate: null,
        start: q.start, end: q.start === null ? null : Math.min(q.start + q.minutes, 1440), icon: q.task ? 'task' : 'meet', location: '', notes: '', tags: [], done: false,
        estimate: q.task && q.minutes ? q.minutes : null, fromEmail: false, updated: Date.now() };
      db.items.push(it); save(); return it;
    },
    newId: async () => id(),
    saveSpace: async (s) => { const i = db.spaces.findIndex((x) => x.id === s.id); if (i >= 0) db.spaces[i] = s; else db.spaces.push(s); await ok(); },
    deleteSpace: async (sid) => { db.spaces = db.spaces.filter((s) => s.id !== sid); await ok(); },
    reorderSpaces: async (ids) => { db.spaces.sort((a, b) => ids.indexOf(a.id) - ids.indexOf(b.id)); await ok(); },
    saveCalendar: async (c) => { const i = db.calendars.findIndex((x) => x.id === c.id); if (i >= 0) db.calendars[i] = c; else db.calendars.push(c); await ok(); },
    saveSettings: async (s) => { db.settings = s; await ok(); },
    resetSettings: async () => { db.settings = {}; await ok(); },
    saveHabit: async (h) => { const i = db.habits.findIndex((x) => x.id === h.id); if (i >= 0) db.habits[i] = h; else db.habits.push(h); await ok(); },
    deleteHabit: async (hid) => { db.habits = db.habits.filter((h) => h.id !== hid); await ok(); },
    saveCountdown: async (c) => { const i = db.countdowns.findIndex((x) => x.id === c.id); if (i >= 0) db.countdowns[i] = c; else db.countdowns.push(c); await ok(); },
    deleteCountdown: async (cid) => { db.countdowns = db.countdowns.filter((c) => c.id !== cid); await ok(); },
    openLink: async (url) => { window.open(url, '_blank', 'noopener'); },
    openDataFolder: async () => {},
    onCommand: () => {},
    startCommand: () => new URLSearchParams(location.search).get('cmd'),
  };
}

/** Starts the sample over (Settings › About › Reset in the browser). */
export function resetSample() { try { localStorage.removeItem(KEY); } catch { /* ignore */ } }
