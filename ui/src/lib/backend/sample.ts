// Sample data for `npm run dev` and browser tests: made-up spaces, events,
// tasks, habits and countdowns around today, kept in localStorage.
import type { Backend } from './index';
import type { OwnFolder, NoticeKind, OlderStatus, RemovedMail, MailFilter, Marked, Moved, FollowUp, OwnKey, Person, Account, DraftIn, AiDoKinds, AiDraft, AiMark, AiPlanned, AiSource, Bootstrap, Calendar, Countdown, DoneTask, FocusRun, FocusSession, Habit, IconName, Item, ItemKind, Settings, Space, StartupStatus } from '../types';
import { sampleMail, type SampleMail } from './sample-mail';
import { ruleDays } from '../recur';
import { changeAll, split, without } from './series';
import { langNow } from '../lang';
import { addKey, keyOf, parseKey, startOfWeek, todayKey } from '../time';
import { dayFirst, parseQuick } from '../quick';
import { parseSearch, standardFolder, type SearchWord } from '../searchwords';
import { checkedLink } from '../mailtools';

/** A folder name as crates/timestack/src/folders.rs checks it. */
function folderName(name: string): string {
  const n = name.trim();
  if (!n) throw new Error('Type a name for the folder.');
  if (n.length > 200) throw new Error('A folder name can have up to 200 characters.');
  if (n.includes('/')) throw new Error('A folder name on this server cannot have “/” in it.');
  return n;
}
/** Folders in the order of a tree, each after the one it is in. */
function nestFolders(all: OwnFolder[]): OwnFolder[] {
  const key = (f: OwnFolder) => [f.account, ...f.id.slice(2).toLowerCase().split('/')];
  const cmp = (a: string[], b: string[]): number => {
    for (let i = 0; i < Math.min(a.length, b.length); i++) if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
    return a.length - b.length;
  };
  return [...all].sort((a, b) => cmp(key(a), key(b)));
}

/** The sample acts as the Microsoft Store copy with ?store in the address. */
const STORE = typeof location !== 'undefined' && new URLSearchParams(location.search).has('store');
/** `?store&win10` is a Store copy on Windows 10, which has no Widgets board. */
const WIN10 = typeof location !== 'undefined' && new URLSearchParams(location.search).has('win10');

// Raised when the sample mail or events change, so a browser that kept older sample data gets the new one.
const KEY = 'timestack-sample-v6';
const H = (h: number, m = 0) => h * 60 + m;
const all = (from: number, to: number) => ({ from, to });
const weekdays = [null, all(540, 1080), all(540, 1080), all(540, 1080), all(540, 1080), all(540, 1080), null];

interface Db { focusRun?: FocusRun | null; removed?: RemovedMail[]; /** Folders of your own; seeded when missing. */ folders?: OwnFolder[]; taskSync?: string[]; /** Accounts signed in before tasks could be changed: only reading them. */ taskRead?: string[]; /** Accounts whose contacts sync, and those whose sign-in does not allow it. */ contactSync?: string[]; contactRefused?: string[]; people: Person[]; followUps: FollowUp[]; keys: (OwnKey & { secret: string })[]; autocrypt: Record<string, string>; settings: Partial<Settings>; spaces: Space[]; calendars: Calendar[]; items: Item[]; habits: Habit[]; countdowns: Countdown[]; focus: FocusSession[]; doneLog: DoneTask[]; accounts: Account[]; mail: SampleMail[]; outbox: { id: string; at: number; draft: string; msg: SampleMail }[]; seq: number }

function seed(): Db {
  const today = todayKey();
  const ws = keyOf(startOfWeek(new Date(), 1));
  let n = 0;
  const items: Item[] = [];
  const add = (date: string, start: number | null, end: number | null, title: string, space: string, x: Partial<Item> = {}) => {
    const kind: ItemKind = x.kind ?? 'event';
    items.push({ id: `s${++n}`, kind, title, calendar: 'local', space, date, endDate: null, start, end, icon: (x.icon ?? (kind === 'task' ? 'task' : 'meet')) as IconName,
      location: '', notes: '', tags: [], done: false, estimate: null, fromEmail: false, updated: 0, repeat: null, skip: [], series: null, remote: null, ...x });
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
  add(addKey(ws, -7), H(19), H(20), 'Piano lesson', 'studio', { icon: 'star', repeat: 'FREQ=WEEKLY;BYDAY=TH' });
  // Ten weeks of made-up history before this week, for records, milestones and the mosaic.
  const focus: FocusSession[] = [], doneLog: DoneTask[] = [], gym: string[] = [];
  for (let d = -70; d < 0; d++) {
    const k = addKey(ws, d), wd = new Date(k + 'T00:00').getDay(), r = (-d * 7919 + 13) % 11;
    if (wd >= 1 && wd <= 5 && r % 4 !== 0) focus.push({ id: `f${-d}`, date: k, start: H(10), minutes: [25, 50, 50, 90, 25][r % 5], label: '', space: 'work', finished: r % 3 !== 0 });
    if (wd === 6 && r % 2 === 0) focus.push({ id: `fs${-d}`, date: k, start: H(10), minutes: 50, label: '', space: 'studio', finished: true });
    for (let t = 0; t < r % 4; t++) doneLog.push({ date: k, space: wd >= 1 && wd <= 5 ? 'work' : 'life', calendar: 'local' });
    if ((wd === 1 || wd === 3 || wd === 5) && d > -50) gym.push(k);
  }
  return {
    // The sample opens on the first-start setup only with ?welcome in the address.
    settings: { welcomed: typeof location === 'undefined' || !new URLSearchParams(location.search).has('welcome') },
    spaces: [
      { id: 'life', name: 'Life', color: '#C4314B', schedule: [all(0, 1440), all(1080, 1440), all(1080, 1440), all(1080, 1440), all(1080, 1440), all(1080, 1440), all(0, 1440)], hold: false, goalHours: 14 },
      { id: 'work', name: 'Work', color: '#0F6CBD', schedule: weekdays, hold: true, goalHours: 35 },
      { id: 'studio', name: 'Studio', color: '#CA5010', schedule: Array(7).fill(all(0, 1440)), hold: false, goalHours: 8 },
    ],
    calendars: [{ id: 'local', name: 'On this PC', source: 'local', account: '', color: null, space: null, visible: true, readOnly: false, remote: '' }, { id: 'birthdays', name: 'Birthdays', source: 'local', account: '', color: null, space: null, visible: true, readOnly: true, remote: '' }],
    accounts: [
      { id: 'mb-life', kind: 'imap', name: 'Personal', url: 'imaps://imap.example.com', user: 'ana@example.com', space: 'life', synced: Date.now(), error: null, mail: true, smtp: 'smtps://smtp.example.com' },
      { id: 'mb-work', kind: 'imap', name: 'Contoso', url: 'imaps://imap.contoso.com', user: 'ana@contoso.com', space: 'work', synced: Date.now(), error: null, mail: true, smtp: 'smtps://smtp.contoso.com' },
    ],
    mail: sampleMail(),
    outbox: [],
    people: [
      { id: 'p-sam', name: 'Sam Lee', emails: ['sam@example.com'], phones: ['+1 555 0100'], company: 'Lee Design', title: 'Designer', birthday: `1990-${today.slice(5, 7)}-${String(Math.min(28, Number(today.slice(8)) + 2)).padStart(2, '0')}`, address: '', links: ['https://sam.example.net'], notes: 'Met at the design meetup.', favorite: true, key: '', updated: 0 },
      { id: 'p-priya', name: 'Priya Shah', emails: ['priya@contoso.com'], phones: [], company: 'Contoso', title: 'Engineering manager', birthday: null, address: '', links: [], notes: '', favorite: false, key: SAMPLE_PRIYA_KEY, updated: 0 },
    ],
    followUps: [],
    keys: [],
    autocrypt: {},
    items,
    focus,
    doneLog,
    habits: [
      { id: 'h1', title: 'Gym', space: 'life', perWeek: 3, minutes: 60, done: [...gym, ws] },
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

const SAMPLE_OFFER = {
  version: '0.2.0',
  notes: [{ kind: 'heading' as const, text: 'Added' }, { kind: 'item' as const, text: 'Insights for each week.' }, { kind: 'item' as const, text: 'A jump list on the taskbar.' }, { kind: 'heading' as const, text: 'Fixed' }, { kind: 'item' as const, text: 'Sync after sleep.' }],
  more: 3,
  changelog: 'https://github.com/apixelsnet/timestack/blob/main/CHANGELOG.md',
};

const sampleKeys: Record<string, string> = {};
const sampleSounds: Partial<Record<NoticeKind, string>> = {};
type AiSet = { aiOn?: boolean; aiProvider?: string; aiModel?: Record<string, string> };
function sampleAiReady(st: AiSet) {
  if (!st.aiOn) throw new Error('Turn on AI features in Settings › AI first.');
  const p = st.aiProvider ?? 'anthropic';
  if (!sampleKeys[p] && p !== 'ollama' && p !== 'lmstudio' && p !== 'custom') throw new Error('Add an API key in Settings › AI first.');
}
/** What a draft request sends, as crates/timestack/src/ai.rs builds it. */
function sampleDraftText(kind: string, d: AiDraft) {
  const head = `To: ${d.to.trim()}\nSubject: ${d.subject.trim()}\n\n`;
  if (kind === 'write') return `${head}Draft:\n${d.before}[write here]${d.after}\n\nInstruction: ${d.instruction.trim()}`;
  if (kind === 'opening') return `${head}The email is empty so far.${d.after.trim() ? `\n\nBelow it (the signature, and the email it answers):\n${d.after.trim()}` : ''}`;
  return `${head}Text so far:\n${d.before}${d.after.trim() ? `\n\nBelow it, for context only:\n${d.after.trim()}` : ''}`;
}
function sampleModel(st: AiSet) { const p = st.aiProvider ?? 'anthropic'; return p === 'anthropic' ? 'Claude Opus 5.5' : st.aiModel?.[p] || 'the default model'; }

/** Backups in the browser sample live only in memory. */
const sampleBackup: { password: string; files: { path: string; name: string; bytes: number; at: number }[]; data: Record<string, string> } = { password: '', files: [], data: {} };

function load(): Db {
  try { const s = localStorage.getItem(KEY); if (s) return { accounts: [], mail: [], outbox: [], focus: [], doneLog: [], people: [], followUps: [], keys: [], autocrypt: {}, ...JSON.parse(s) } as Db; } catch { /* fall back to new sample data */ }
  return seed();
}

/** Times of repeating items between two days, like the Rust store. */
function expand(items: Item[], from: string, to: string): Item[] {
  const out: Item[] = [];
  for (const it of items) {
    if (!it.repeat) { if (it.date <= to && (it.endDate ?? it.date) >= from) out.push(it); continue; }
    for (const day of ruleDays(it.repeat, it.date, from, to, it.skip)) out.push({ ...it, id: `${it.id}@${day}`, series: it.id, date: day, done: it.done || !!it.doneOn?.includes(day), doneOn: [] });
  }
  return out;
}

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** A tiny calendar file reader for the sample backend (the app uses Rust). */
function readIcs(text: string): { uid: string; title: string; date: string; start: number | null; end: number | null }[] {
  const out = [];
  for (const block of text.split('BEGIN:VEVENT').slice(1)) {
    const get = (k: string) => block.match(new RegExp(`^${k}[^:\\n]*:(.*)$`, 'm'))?.[1]?.trim() ?? '';
    const ds = get('DTSTART');
    if (!ds) continue;
    const date = `${ds.slice(0, 4)}-${ds.slice(4, 6)}-${ds.slice(6, 8)}`;
    const t = (v: string) => (v.length >= 13 ? Number(v.slice(9, 11)) * 60 + Number(v.slice(11, 13)) : null);
    out.push({ uid: get('UID') || `${date}-${out.length}`, title: get('SUMMARY').replace(/\\,/g, ',') || '(No title)', date, start: t(ds), end: t(get('DTEND')) });
  }
  return out;
}

const mailHandlers: ((event: 'sent' | 'error', detail: string) => void)[] = [];
const markHandlers: ((done: number, total: number) => void)[] = [];
/** The made-up downloads of older email, which stay where they start. */
let older: OlderStatus[] = [];
let removedChanged = () => {};
const OLDER: Record<string, number> = { 'mb-life': 17595, 'mb-work': 420 };
/** Why a sample email failed its last try: anything to an address at fail.example is refused. */
const sendErrors: Record<string, string> = {};

// `?upgrade` in the address plays the first start after an upgrade (e2e): the
// emails are rearranged over 1.6 s, the indexes built, the file compacted, then it opens.
const upgradeFrom = typeof location !== 'undefined' && new URLSearchParams(location.search).has('upgrade') ? Date.now() : 0;
function startupSim(): StartupStatus {
  if (!upgradeFrom) return { state: 'ready' };
  const t = Date.now() - upgradeFrom;
  const total = 2500;
  if (t < 1600) return { state: 'upgrading', done: Math.round((total * t) / 1600), total };
  if (t < 2000) return { state: 'indexing' };
  if (t < 2800) return { state: 'compacting' };
  return { state: 'ready' };
}

export function sampleBackend(): Backend {
  let db = load();
  /** A later copy of an email delivered more than once (same Message-ID in the mailbox and folder, or anywhere in it with `anyFolder`): hidden, as the store does. */
  /** As the server lists them: each folder after the one it is in. */
  function ownFolders(): OwnFolder[] {
    db.folders ??= nestFolders([
      { account: 'mb-work', id: 'f:Projects', name: 'Projects', parent: null, depth: 0 },
      { account: 'mb-work', id: 'f:Projects/Office', name: 'Office', parent: 'f:Projects', depth: 1 },
      { account: 'mb-work', id: 'f:Receipts', name: 'Receipts', parent: null, depth: 0 },
      { account: 'mb-life', id: 'f:Trips', name: 'Trips', parent: null, depth: 0 },
    ]);
    return db.folders;
  }
  function shadowed(m: SampleMail, anyFolder = false): boolean {
    if (!m.messageId) return false;
    const i = db.mail.indexOf(m);
    return db.mail.some((d, j) => j < i && d.account === m.account && d.messageId === m.messageId && (anyFolder || d.folder === m.folder));
  }
  /** The emails a list holds: one rule for the list and for Mark all as read, as in the store. */
  function listed(q: MailFilter): SampleMail[] {
    const now = Date.now(), parts = parseSearch(q.query).map((p) => p.word);
    const words = parts.flatMap((w) => (w.kind === 'text' ? w.value.toLowerCase().split(/\s+/) : []));
    // `in:` chooses the folder, as in the store.
    const f = parts.some((w) => w.kind === 'in') ? '' : q.folder;
    const inboxVisible = (m: SampleMail) => m.folder === 'inbox' && !(m.snoozed && m.snoozed > now);
    const isIn = (m: SampleMail, f: string) => f === '' ? true : f === 'all' ? m.folder !== 'trash' && m.folder !== 'spam' : f === 'inbox' ? inboxVisible(m) : f.startsWith('stack:') ? inboxVisible(m) && m.stack === f.slice(6)
      : f === 'starred' ? m.starred && m.folder !== 'trash' : f === 'snoozed' ? !!m.snoozed && m.snoozed > now : f === 'files' ? m.attachments.length > 0 && m.folder !== 'trash' : m.folder === f;
    const has = (c: { name: string; address: string }, v: string) => `${c.name} ${c.address}`.toLowerCase().includes(v.toLowerCase());
    const dayStart = (v: string) => new Date(v + 'T00:00').getTime();
    const own = ownFolders();
    const path = (o: OwnFolder): string => { const up = own.find((x) => x.id === o.parent); return (up ? path(up) + '/' : '') + o.name.toLowerCase(); };
    const named = (name: string) => own.filter((o) => o.name.toLowerCase() === name.toLowerCase() || path(o) === name.toLowerCase()).map((o) => o.id);
    const match = (m: SampleMail, w: SearchWord): boolean => {
      switch (w.kind) {
        case 'text': return true;
        case 'from': return has(m.from, w.value);
        case 'to': return [...m.to, ...m.cc].some((c) => has(c, w.value));
        case 'with': return w.value.split(',').filter(Boolean).some((v) => [m.from, ...m.to, ...m.cc].some((c) => has(c, v)));
        case 'subject': return m.subject.toLowerCase().includes(w.value.toLowerCase());
        case 'has': return w.value === 'file' ? m.attachments.length > 0 : /https:\/\/(teams\.microsoft\.com|zoom\.us|meet\.google\.com)/.test(m.text);
        case 'is': return w.value === 'unread' ? m.unread : w.value === 'read' ? !m.unread : m[w.value];
        case 'in': { const s = standardFolder(w.value); return s ? isIn(m, s) : named(w.value).includes(m.folder); }
        case 'after': return m.date >= dayStart(w.value);
        case 'before': return m.date < dayStart(w.value);
        case 'space': return true;
        case 'stack': return m.stack === w.value;
      }
    };
    return db.mail.filter((m) => {
      if (!isIn(m, f) || (q.accounts.length && !q.accounts.includes(m.account))) return false;
      if (q.spaceAccounts && !q.spaceAccounts.includes(m.account)) return false;
      if ((q.starred && !m.starred) || (q.files && !m.attachments.length) || (q.plan && !m.suggestion) || shadowed(m)) return false;
      if (!parts.every((w) => match(m, w))) return false;
      const hay = `${m.subject} ${m.from.name} ${m.from.address} ${m.text}`.toLowerCase();
      return words.every((w) => hay.includes(w));
    });
  }
  /** Marks emails read or unread; only those that are not so yet. */
  function markMail(ids: string[], read: boolean, copies: boolean): Marked {
    const all = new Set(copies ? withCopies(ids) : ids);
    const todo = db.mail.filter((m) => all.has(m.id) && m.unread === read);
    for (const m of todo) m.unread = !read;
    save();
    markHandlers.forEach((h) => h(todo.length, todo.length));
    return { emails: todo.filter((m) => ids.includes(m.id)).length, changed: todo.map((m) => m.id), failed: 0, error: null };
  }
  /** The ids with every copy of their emails. */
  function withCopies(ids: string[]): string[] {
    const out = new Set(ids);
    for (const m of db.mail.filter((x) => ids.includes(x.id))) for (const d of db.mail) if (m.messageId && d.messageId === m.messageId && d.account === m.account) out.add(d.id);
    return [...out];
  }
  /** Sends an outbox email at its time, like the outbox worker: a refused one waits a minute and is tried again. */
  function deliver(oid: string) {
    const o = db.outbox.find((x) => x.id === oid);
    if (!o) return;
    const wait = o.at - Date.now();
    if (wait > 0) { setTimeout(() => deliver(oid), Math.min(wait, 2 ** 31 - 1)); return; }
    if (o.msg.to.some((c) => c.address.endsWith('@fail.example'))) {
      sendErrors[oid] = 'The server refused the message: 550 mailbox unavailable.';
      o.at = Date.now() + 60_000;
      save();
      mailHandlers.forEach((h) => h('error', sendErrors[oid]));
      setTimeout(() => deliver(oid), 60_000);
      return;
    }
    delete sendErrors[oid];
    db.mail.push(o.msg);
    db.outbox.splice(db.outbox.indexOf(o), 1);
    save();
    mailHandlers.forEach((h) => h('sent', oid));
  }
  const save = () => { try { localStorage.setItem(KEY, JSON.stringify(db)); } catch { /* private mode */ } };
  const id = () => `x${Date.now().toString(36)}${(++db.seq).toString(36)}`;
  /** An account as the window sees it: signed in again for tasks when its tasks are kept in step but it only reads them, and for contacts likewise. */
  const view = (a: Account): Account => {
    const contacts = (db.contactSync ?? []).includes(a.id);
    const renew = (db.taskSync ?? []).includes(a.id) && (db.taskRead ?? []).includes(a.id) ? 'tasks' : contacts && (db.contactRefused ?? []).includes(a.id) ? 'contacts' : undefined;
    return { ...a, contacts, ...(renew ? { renew } : {}) };
  };
  const unlinkPeople = (aid: string) => {
    db.contactSync = (db.contactSync ?? []).filter((x) => x !== aid);
    for (const p of db.people) if (p.link?.account === aid) delete p.link;
  };
  const ok = async () => { save(); };
  const readQuick = (text: string) => parseQuick(text, todayKey(), Number(db.settings.evLen ?? 30), dayFirst(db.settings.dateFmt as string | undefined, langNow()));
  function putFocus(f: FocusSession) { const i = db.focus.findIndex((x) => x.id === f.id); if (i >= 0) db.focus[i] = f; else db.focus.push(f); save(); }
  /** Ends the focus timer on time and records it, as the app does (crates/timestack/src/focus.rs). */
  let focusTimer: ReturnType<typeof setTimeout> | undefined, focusEnded: (session: FocusSession) => void = () => {}, breakEnded = () => {};
  function watchFocus() {
    clearTimeout(focusTimer);
    const r = db.focusRun;
    if (!r || r.pausedLeft !== null) return;
    focusTimer = setTimeout(() => {
      const f: FocusSession = { id: r.id, date: r.date, start: r.start, minutes: Math.round(r.total / 60), label: r.label, space: r.space, finished: true };
      db.focusRun = null;
      if (r.rest) { save(); breakEnded(); return; }
      putFocus(f);
      focusEnded(f);
    }, Math.max(0, r.endsAt - Date.now()));
  }
  watchFocus();
  /** Deletes the email of removed accounts that was asked for, in a moment. */
  function eraseRemoved() {
    setTimeout(() => { db.removed = (db.removed ?? []).filter((r) => !r.deleting); save(); removedChanged(); }, 3000);
  }

  return {
    kind: 'sample',
    bootstrap: async (): Promise<Bootstrap> => ({ version: '0.1.0', dataDir: '%LOCALAPPDATA%\\TimeStack', device: 'sample', today: todayKey(),
      settings: db.settings, spaces: db.spaces, calendars: db.calendars, habits: db.habits, countdowns: db.countdowns, focus: db.focus, focusRun: db.focusRun ?? null, accounts: db.accounts.map(view), providers: { google: true, microsoft: true }, dbBytes: JSON.stringify(db).length, encrypted: true, portable: false, store: STORE, widgets: STORE && !WIN10 }),
    ready: async () => {},
    languageShown: async () => {},
    windowsLanguages: async () => [...navigator.languages],
    startupStatus: async () => startupSim(),
    windowsAccent: async () => ({ light: '#5B2A86', dark: '#C9A6E8' }),
    itemsBetween: async (from, to) => [...expand(db.items, from, to), ...birthdays(db.people, from, to)].sort((a, b) => a.date.localeCompare(b.date) || (a.start ?? -1) - (b.start ?? -1)),
    openTasks: async () => db.items.filter((i) => i.kind === 'task' && !i.done),
    saveItem: async (item, scope) => {
      if (item.calendar === 'birthdays') throw new Error("Birthdays come from Contacts; change the person's birthday there.");
      const had = (db.items.find((x) => x.id === item.id)?.guests ?? []).map((g) => g.address).sort().join();
      if ((item.guests ?? []).map((g) => g.address).sort().join() !== had) {
        if (item.organizer) throw new Error(`This event is ${item.organizer}'s; only they can change its guests.`);
        if (!db.calendars.find((c) => c.id === item.calendar)?.invites) throw new Error('This calendar cannot send invitations. Use a Google, Outlook or Fastmail calendar.');
      }
      let it: Item = { ...item, updated: Date.now(), meeting: checkedLink(item.meeting ?? ''), travel: item.travel && item.travel > 0 ? Math.min(item.travel, 600) : null };
      if (it.meetingNew === 'meet' && !it.meeting && db.calendars.find((c) => c.id === it.calendar)?.source === 'google') { it.meeting = 'https://meet.google.com/abc-defg-hij'; it.meetingNew = null; }
      if (it.meetingNew === 'teams' && !it.meeting && db.calendars.find((c) => c.id === it.calendar)?.source === 'microsoft') { it.meeting = 'https://teams.microsoft.com/l/meetup-join/sample'; it.meetingNew = null; }
      const master = it.series ? db.items.find((x) => x.id === it.series) : undefined;
      // Some times of it, or, without a scope, all of it and its own day checked off, as in the Rust store.
      if (master) {
        const day = it.id.split('@')[1];
        if (scope && !it.remote) {
          const { kept, changed } = split(master, day, it, scope, id());
          if (kept) db.items = db.items.map((x) => (x.id === kept.id ? kept : x));
          it = changed;
        } else it = changeAll(master, day, it);
      }
      // Every time of a series at Google or Microsoft: the change goes to each, moved by the same days.
      const series = it.remote?.recurring ? it.remote.series : '';
      if (scope === 'all' && series) {
        const before = db.items.find((x) => x.id === it.id);
        const days = before ? Math.round((parseKey(it.date).getTime() - parseKey(before.date).getTime()) / 86_400_000) : 0;
        db.items = db.items.map((x) => x.calendar === it.calendar && x.remote?.series === series
          ? { ...x, remind: it.remind, title: it.title, location: it.location, notes: it.notes, meeting: it.meeting, start: it.start, end: it.end, date: addKey(x.date, days), updated: Date.now() } : x);
        save(); return it;
      }
      const i = db.items.findIndex((x) => x.id === it.id); if (i >= 0) db.items[i] = it; else db.items.push(it); save(); return it;
    },
    deleteItem: async (iid, scope) => {
      if (iid.startsWith('birthday:')) throw new Error("Birthdays come from Contacts; change the person's birthday there.");
      const one = db.items.find((x) => x.id === iid);
      if (scope === 'all' && one?.remote?.recurring) {
        db.items = db.items.filter((x) => !(x.calendar === one.calendar && x.remote?.series === one.remote?.series)); save(); return;
      }
      if (!db.items.some((x) => x.id === iid) && iid.includes('@')) {
        const [sid, day] = iid.split('@'); const m = db.items.find((x) => x.id === sid);
        if (m) { const kept = without(m, day, scope ?? 'one'); db.items = db.items.flatMap((x) => (x.id !== sid ? [x] : kept ? [kept] : [])); save(); return; }
      }
      db.items = db.items.filter((x) => x.id !== iid); save();
    },
    searchItems: async (q) => { const t = q.toLowerCase().split(/\s+/).filter(Boolean); return db.items.filter((i) => t.every((w) => `${i.title} ${i.location} ${i.notes}`.toLowerCase().includes(w))).slice(0, 50); },
    parseQuick: async (text) => readQuick(text),
    quickAdd: async (text, space) => {
      const q = readQuick(text);
      const named = q.space ? db.spaces.find((s) => s.id === q.space || s.name.toLowerCase() === q.space) : undefined;
      const it: Item = { id: id(), kind: q.task ? 'task' : 'event', title: q.title || 'New event', calendar: 'local', space: named?.id ?? space, date: q.date, endDate: null,
        start: q.start, end: q.start === null ? null : Math.min(q.start + q.minutes, 1440), icon: q.task ? 'task' : 'meet', location: '', notes: '', tags: [], done: false,
        estimate: q.task && q.minutes ? q.minutes : null, fromEmail: false, updated: Date.now(), repeat: q.repeat, skip: [], series: null, remote: null };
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
    saveFocus: async (f) => { putFocus(f); },
    saveFocusRun: async (run) => { db.focusRun = run; await ok(); watchFocus(); },
    onFocusDone: (handler) => { focusEnded = handler; },
    onFocusRun: (on) => { breakEnded = on.breakDone; },
    taskbarBadge: async (badge) => { (globalThis as { __timestackBadge?: number }).__timestackBadge = badge?.count ?? 0; },
    doneTasks: async () => [...db.doneLog, ...db.items.filter((i) => i.kind === 'task').flatMap((i) => [...(i.done ? [i.date] : []), ...(i.doneOn ?? [])].map((date) => ({ date, space: i.space, calendar: i.calendar })))].sort((a, b) => a.date.localeCompare(b.date)),
    openLink: async (url) => { window.open(url, '_blank', 'noopener'); },
    openUrl: async (url) => { window.open(url, '_blank', 'noopener'); },
    openDataFolder: async () => {},
    accounts: async () => db.accounts.map(view),
    addCalDav: async (url, user, password, space) => {
      await wait(300);
      if (!/^https?:\/\//.test(url)) throw new Error('Type the server address, starting with https://.');
      if (password === 'wrong') throw new Error('the server did not accept the user name or password');
      const aid = id(), name = url.includes('icloud') ? 'iCloud' : url.includes('fastmail') ? 'Fastmail' : new URL(url).host;
      const acc: Account = { id: aid, kind: 'caldav', name, url, user, space, synced: Date.now(), error: null, mail: false, smtp: '' };
      db.accounts.push(acc);
      const today = todayKey();
      for (const [key, cname, color] of [['home', 'Home', '#C4314B'], ['family', 'Family', '#498205']]) {
        const cid = `${aid}:${key}`;
        db.calendars.push({ id: cid, name: cname, source: 'caldav', account: user, color, space, visible: true, readOnly: false, remote: `${url}${key}/`, invites: url.includes('fastmail') });
        const title = key === 'home' ? 'Plumber visit' : 'Family dinner';
        const day = addKey(today, key === 'home' ? 1 : 2);
        db.items.push({ id: `${cid}~1`, kind: 'event', title, calendar: cid, space: null, date: day, endDate: null, start: H(key === 'home' ? 15 : 19), end: H(key === 'home' ? 16 : 21),
          icon: key === 'home' ? 'home' : 'food', location: '', notes: '', tags: [], done: false, estimate: null, fromEmail: false, updated: Date.now(), repeat: null, skip: [], series: null,
          remote: { uid: `${key}-1`, href: `${url}${key}/1.ics`, etag: '"1"', recurring: false } });
      }
      save(); return acc;
    },
    addIcs: async (url, name, space) => {
      await wait(200);
      if (!/^(https?|webcal):\/\//.test(url)) throw new Error('calendar links start with https:// or webcal://');
      const aid = id(), acc: Account = { id: aid, kind: 'ics', name: name || 'Holidays', url, user: '', space, synced: Date.now(), error: null, mail: false, smtp: '' };
      db.accounts.push(acc);
      const cid = `${aid}:main`;
      db.calendars.push({ id: cid, name: acc.name, source: 'ics', account: acc.name, color: null, space, visible: true, readOnly: true, remote: '' });
      for (const [n, title] of [[3, 'Thanksgiving'], [31, 'Christmas Day']] as [number, string][]) {
        db.items.push({ id: `${cid}~${n}`, kind: 'event', title, calendar: cid, space: null, date: addKey(todayKey(), n), endDate: null, start: null, end: null, icon: 'star', location: '', notes: '',
          tags: [], done: false, estimate: null, fromEmail: false, updated: Date.now(), repeat: null, skip: [], series: null, remote: { uid: title, href: '', etag: '', recurring: false } });
      }
      save(); return acc;
    },
    importIcs: async (text, space) => {
      const evs = readIcs(text);
      if (!evs.length) throw new Error('No events found in that file.');
      for (const e of evs) {
        const iid = `local~${e.uid}`, it: Item = { id: iid, kind: 'event', title: e.title, calendar: 'local', space, date: e.date, endDate: null, start: e.start, end: e.end ?? (e.start === null ? null : e.start + 60),
          icon: 'meet', location: '', notes: '', tags: [], done: false, estimate: null, fromEmail: false, updated: Date.now(), repeat: null, skip: [], series: null, remote: { uid: e.uid, href: '', etag: '', recurring: false } };
        const i = db.items.findIndex((x) => x.id === iid); if (i >= 0) db.items[i] = it; else db.items.push(it);
      }
      save(); return evs.length;
    },
    removeAccount: async (aid) => {
      const gone = db.accounts.find((a) => a.id === aid), count = db.mail.filter((m) => m.account === aid).length;
      db.mail = db.mail.filter((m) => m.account !== aid);
      db.outbox = db.outbox.filter((o) => o.msg.account !== aid);
      db.followUps = db.followUps.filter((f) => f.account !== aid);
      if (gone && count) { db.removed = [...(db.removed ?? []), { account: aid, name: gone.name, address: gone.user, emails: count, deleting: true }]; eraseRemoved(); }
      unlinkPeople(aid);
      db.accounts = db.accounts.filter((a) => a.id !== aid);
      db.calendars = db.calendars.filter((c) => !c.id.startsWith(aid + ':'));
      db.items = db.items.filter((i) => !i.calendar.startsWith(aid + ':'));
      save();
    },
    mailRemoved: async () => (db.removed ?? []).map((r) => ({ ...r })),
    mailRemovedDelete: async (ids) => {
      db.removed = (db.removed ?? []).map((r) => (ids.includes(r.account) ? { ...r, deleting: true } : r));
      save();
      eraseRemoved();
    },
    onRemoved: (handler) => { removedChanged = handler; },
    // An account whose address is at fail.example does not answer, to show a problem in Settings › Accounts.
    syncNow: async () => {
      const problems: string[] = [];
      for (const a of db.accounts) {
        // An account already syncing is not read twice.
        if (a.syncing) continue;
        if (a.url.includes('fail.example')) { a.error = 'The server did not answer.'; problems.push(`${a.name}: ${a.error}`); }
        else { a.error = null; a.synced = Date.now(); }
      }
      save(); return problems;
    },
    syncOne: async (aid) => {
      const a = db.accounts.find((x) => x.id === aid);
      if (!a) throw new Error('The account is gone.');
      await new Promise((r) => setTimeout(r, 300));
      if (a.url.includes('fail.example')) a.error = 'The server did not answer.';
      else { a.error = null; a.synced = Date.now(); }
      save(); return a.error ? `${a.name}: ${a.error}` : null;
    },
    setManualSync: async (aid, manual) => {
      const a = db.accounts.find((x) => x.id === aid);
      if (a) { a.manual = manual; save(); }
    },
    testReminder: async () => {},
    ownSounds: async () => ({ can: true, kept: Object.keys(sampleSounds) as NoticeKind[] }),
    keepOwnSound: async (event, data) => {
      if (data !== null && !atob(data).startsWith('RIFF')) throw new Error('The file is not a complete .wav file. Choose another one.');
      if (data === null) delete sampleSounds[event]; else sampleSounds[event] = data;
    },
    testSound: async () => {},
    signInAgain: async (aid) => {
      await wait(300);
      const a = db.accounts.find((x) => x.id === aid);
      if (!a) throw new Error('The account is gone.');
      db.taskRead = (db.taskRead ?? []).filter((x) => x !== aid);
      db.contactRefused = (db.contactRefused ?? []).filter((x) => x !== aid);
      a.error = null; save(); return null;
    },
    signIn: async (provider, space) => {
      await wait(300);
      const aid = id(), google = provider === 'google', user = google ? 'ana.sample@gmail.com' : 'ana@contoso.com';
      const acc: Account = { id: aid, kind: provider, name: google ? 'Google' : 'Microsoft', url: '', user, space, synced: Date.now(), error: null, mail: false, smtp: '' };
      db.accounts.push(acc);
      const cid = `${aid}:main`, today = todayKey();
      db.calendars.push({ id: cid, name: google ? user : 'Calendar', source: provider, account: user, color: google ? '#039BE5' : '#0F6CBD', space, visible: true, readOnly: false, remote: google ? user : 'AAMk', invites: true });
      const title = google ? 'Dentist (Google)' : 'Quarterly review (Outlook)';
      db.items.push({ id: `${cid}~1`, kind: 'event', title, calendar: cid, space: null, date: addKey(today, 2), endDate: null, start: H(google ? 11 : 15), end: H(google ? 12 : 16),
        icon: google ? 'health' : 'meet', location: '', notes: '', tags: [], done: false, estimate: null, fromEmail: false, updated: Date.now(), repeat: null, skip: [], series: null,
        remote: { uid: 'p1', href: '', etag: '"1"', recurring: false },
        guests: google ? [] : [{ address: 'kim@contoso.com', name: 'Kim Park', answer: 'accepted' }, { address: 'priya@contoso.com', name: 'Priya Shah', answer: 'none' }] });
      // A weekly event at the provider, as its times come: each one on its own, with the series it belongs to.
      const weekly = google ? 'Team sync (Google)' : 'Team sync (Outlook)';
      for (const w of [1, 8, 15]) {
        db.items.push({ id: `${cid}~w${w}`, kind: 'event', title: weekly, calendar: cid, space: null, date: addKey(today, w), endDate: null, start: H(9), end: H(9) + 30,
          icon: 'meet', location: 'Room 2', notes: '', tags: [], done: false, estimate: null, fromEmail: false, updated: Date.now(), repeat: null, skip: [], series: null,
          remote: { uid: `w1_${w}`, href: '', etag: '"1"', recurring: true, series: 'w1' } });
      }
      save(); return acc;
    },
    addImap: async (name, address, login, password, imap, smtp, space, aliases) => {
      await wait(250);
      if (!/^imaps?(\+plain)?:\/\//.test(imap)) throw new Error('the incoming server starts with imaps://');
      if (password === 'wrong') throw new Error('the mail server did not accept the user name or password');
      // A server at slow.example never ends its first sync, like a large mailbox or a stalled server.
      const slow = imap.includes('slow.example');
      const acc: Account = { id: id(), kind: 'imap', name: name || address, url: imap, user: address, login, aliases: otherAddresses(aliases, address), space, synced: slow ? 0 : Date.now(), syncing: slow, error: null, mail: true, smtp };
      db.accounts.push(acc); save(); return acc;
    },
    setAliases: async (aid, text) => {
      const acc = db.accounts.find((a) => a.id === aid);
      if (!acc) throw new Error('The account is gone.');
      acc.aliases = otherAddresses(text, acc.user); save(); return acc;
    },
    mailList: async (q) => listed(q).filter((m) => !q.unread || m.unread)
      .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.date - a.date)
      .slice(q.offset, q.offset + Math.min(Math.max(q.limit ?? 200, 1), 200)),
    // As crates/timestack/src/needs.rs does, which also leaves out one-time codes and events that are over.
    mailNeeds: async (accounts) => listed({ folder: 'inbox', accounts, starred: false, files: false, plan: false, query: '' })
      .filter((m) => m.unread && !m.muted)
      .map((m) => ({ ...m, needsReply: m.needsReply && !db.mail.some((x) => x.folder === 'sent' && x.thread === m.thread && x.account === m.account && x.date > m.date) }))
      .filter((m) => m.needsReply || (m.suggestion && !m.tasked))
      .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.date - a.date).slice(0, 3),
    // Sample free/busy: Sam and Kim share theirs (busy mornings and over lunch); everyone else does not.
    freeBusy: async (calendar, guests, from, days) => {
      await wait(150);
      const cal = db.calendars.find((c) => c.id === calendar);
      if (!cal || (cal.source !== 'google' && cal.source !== 'microsoft')) return { people: guests.map((address) => ({ address, busy: null })), note: 'This calendar does not show when guests are free.' };
      const at = (k: string, m: number) => { const d = parseKey(k); d.setHours(0, m, 0, 0); return d.getTime(); };
      return {
        people: guests.map((address) => {
          const shared = /^(sam|kim)/.test(address);
          if (!shared) return { address, busy: null };
          const busy: [number, number][] = [];
          for (let i = 0; i < days; i++) { const k = addKey(from, i); busy.push(address.startsWith('sam') ? [at(k, 9 * 60), at(k, 11 * 60)] : [at(k, 12 * 60), at(k, 13 * 60)]); }
          return { address, busy };
        }),
        note: null,
      };
    },
    mailUnreadCount: async (f) => Math.min(1000, listed({ folder: 'all', starred: false, files: false, plan: false, ...f }).filter((m) => m.unread).length),
    mailFolderCounts: async (accounts) => {
      // As the store counts them: unread as listed, totals with copies, the inbox without what is snoozed until later.
      const out = new Map<string, { account: string; folder: string; unread: number; total: number }>(), now = Date.now();
      const add = (account: string, folder: string, unread: number, total: number) => {
        const k = `${account}|${folder}`, c = out.get(k) ?? { account, folder, unread: 0, total: 0 };
        c.unread += unread; c.total += total; out.set(k, c);
      };
      for (const m of db.mail) {
        if (accounts.length && !accounts.includes(m.account)) continue;
        const later = !!m.snoozed && m.snoozed > now, unread = m.unread && !m.muted && !later && !shadowed(m) ? 1 : 0;
        const total = m.folder === 'inbox' && later ? 0 : 1;
        add(m.account, m.folder, unread, total);
        if (m.folder === 'inbox') add(m.account, `stack:${m.stack}`, unread, total);
        if (m.starred && m.folder !== 'trash') add(m.account, 'starred', 0, 1);
      }
      return [...out.values()];
    },
    mailFolders: async (accounts) => ownFolders().filter((f) => !accounts.length || accounts.includes(f.account)),
    mailFolderNew: async (account, name, parent) => {
      const n = folderName(name), all = ownFolders(), above = parent ? all.find((f) => f.id === parent) : null;
      const path = above ? `${above.id.slice(2)}/${n}` : n;
      if (all.some((f) => f.account === account && f.id.toLowerCase() === `f:${path}`.toLowerCase())) throw new Error('There is a folder with that name here already.');
      all.push({ account, id: `f:${path}`, name: n, parent: above?.id ?? null, depth: above ? above.depth + 1 : 0 });
      db.folders = nestFolders(all); save();
    },
    mailFolderRename: async (account, folder, name) => {
      const n = folderName(name), all = ownFolders(), f = all.find((x) => x.account === account && x.id === folder);
      if (!f) throw new Error('That folder is no longer here.');
      const from = f.id, to = `f:${f.parent ? `${f.parent.slice(2)}/` : ''}${n}`;
      if (all.some((x) => x.account === account && x.id.toLowerCase() === to.toLowerCase() && x !== f)) throw new Error('There is a folder with that name here already.');
      const moved = (id: string) => (id === from || id.startsWith(`${from}/`) ? to + id.slice(from.length) : id);
      for (const x of all) if (x.account === account) { x.id = moved(x.id); x.parent = x.parent && moved(x.parent); }
      f.name = n;
      for (const m of db.mail) if (m.account === account) m.folder = moved(m.folder);
      db.folders = nestFolders(all); save();
    },
    mailFolderDelete: async (account, folder) => {
      const inside = (id: string) => id === folder || id.startsWith(`${folder}/`);
      db.folders = ownFolders().filter((f) => !(f.account === account && inside(f.id)));
      db.mail = db.mail.filter((m) => !(m.account === account && inside(m.folder)));
      save();
    },
    mailBody: async (mid) => {
      const m = db.mail.find((x) => x.id === mid);
      const secure = m?.protection === 'encrypted'
        ? (db.keys.length ? { encrypted: true, signature: { state: db.people.some((p) => p.key && p.emails.includes(m.from.address)) ? 'verified' as const : 'unknown' as const, fingerprint: SAMPLE_FPR }, subject: m.secret?.subject ?? null, attachments: [], error: null } : { encrypted: true, signature: { state: 'none' as const }, subject: null, attachments: [], error: 'This email is encrypted. Add your private key in Settings › Mail › Encryption to read it.' })
        : m?.protection === 'signed' ? { encrypted: false, signature: { state: db.people.some((p) => p.key && p.emails.includes(m.from.address)) ? 'verified' as const : 'unknown' as const, fingerprint: SAMPLE_FPR }, subject: null, attachments: [], error: null } : null;
      if (m?.protection === 'encrypted') return { html: secure?.error ? '' : m.secret?.html ?? '', text: secure?.error ? '' : m.secret?.text ?? '', thread: [], secure };
      return { secure, html: m?.html ?? '', text: m?.text ?? '', thread: m ? db.mail.filter((x) => x.thread === m.thread && x.id !== m.id && !(x.messageId && x.messageId === m.messageId && x.account === m.account) && !shadowed(x, true)).sort((a, b) => a.date - b.date) : [] };
    },
    mailReadAll: async (filter) => markMail(filter.accounts.length ? listed(filter).filter((m) => m.unread).map((m) => m.id) : [], true, true),
    mailMark: async (ids, read, copies) => markMail(ids, read, copies),
    mailAction: async (ids, action) => {
      const moved: Moved[] = [];
      if (action === 'trash') db.mail = db.mail.filter((x) => !(ids.includes(x.id) && x.draft));
      for (const m of db.mail.filter((x) => withCopies(ids).includes(x.id))) {
        if (action === 'read') m.unread = false; else if (action === 'unread') m.unread = true;
        else if (action === 'star') m.starred = true; else if (action === 'unstar') m.starred = false;
        else if (['archive', 'trash', 'spam', 'inbox'].includes(action) || action.startsWith('move:')) {
          const to = action.replace(/^move:/, '');
          if (m.folder === to) continue;
          // A folder of your own is in one mailbox: copies of the email in others stay.
          if (to.startsWith('f:') && !ownFolders().some((f) => f.account === m.account && f.id === to)) continue;
          // A moved email gets another ID, as it does on IMAP and Outlook.
          const now = `${m.id.replace(/@.*$/, '')}@${id()}`;
          moved.push({ was: m.id, id: now, from: m.folder });
          m.id = now;
          m.folder = to;
        }
        else if (action === 'pin') m.pinned = true; else if (action === 'unpin') m.pinned = false;
        else if (action === 'mute') m.muted = true; else if (action === 'unmute') m.muted = false;
        else if (action === 'unsnooze') m.snoozed = null;
        else if (action.startsWith('snooze:')) m.snoozed = Number(action.slice(7));
        else if (action.startsWith('stack:')) m.stack = action.slice(6) as typeof m.stack;
      }
      if (action.startsWith('move:f:') && !moved.length && ids.length) throw new Error('That folder is not in this mailbox. Use Refresh in Mail, then try again.');
      save();
      return moved;
    },
    mailMoveBack: async (moved) => {
      for (const { id: mid, from } of moved) {
        const m = db.mail.find((x) => x.id === mid);
        if (!m) throw new Error('An email could not be moved back. Use Refresh in Mail, then move it from the folder it is in.');
        m.folder = from;
      }
      save();
    },
    mailSend: async (d) => {
      const acc = db.accounts.find((a) => a.id === d.account);
      if (!acc) throw new Error('Pick the account to send from.');
      if (!/@/.test(d.to + d.cc)) throw new Error('add at least one recipient');
      const oid = id(), undo = Number(db.settings.undoSecs ?? 10) * 1000;
      const rcpt = `${d.to},${d.cc}`.split(/[,;]/).map((a) => (/<([^>]+)>/.exec(a)?.[1] ?? a).trim().toLowerCase()).filter(Boolean);
      if (d.sign && !db.keys.some((k) => k.address === (d.from?.trim().toLowerCase() || acc.user))) throw new Error(`There is no key for ${d.from?.trim().toLowerCase() || acc.user} to sign with. Make one in Settings › Mail › Encryption.`);
      if (d.encrypt) {
        const missing = rcpt.filter((a) => sampleKeyOf(db, a) === 'none');
        if (missing.length) throw new Error(`There is no key for ${missing.join(', ')}. Add it to the person in Contacts, or send without encryption.`);
      }
      const at = Math.max(Date.now() + undo, d.sendAt ?? 0);
      const sender = d.from?.trim().toLowerCase() || acc.user;
      if (sender !== acc.user && !(acc.aliases ?? []).includes(sender)) throw new Error(`${acc.name} does not send from ${sender}; add it to the mailbox's addresses in Settings › Accounts.`);
      const msg: SampleMail = { id: `sent-${oid}`, account: acc.id, folder: 'sent', remote: '', thread: d.inReplyTo || oid, messageId: oid, from: { name: d.fromName || 'Ana', address: sender }, to: d.to.split(/[,;]/).map((a) => ({ name: '', address: a.trim() })).filter((c) => c.address),
        cc: [], subject: d.subject || '(No subject)', snippet: d.html.replace(/<[^>]+>/g, ' ').trim().slice(0, 120), date: at, unread: false, starred: false, pinned: false, muted: false, stack: 'people', snoozed: null, tasked: false,
        attachments: d.files.map((f, i) => ({ index: i, name: f.name, mime: f.mime, size: f.data.length })), unsubscribe: null, images: false, suggestion: null, needsReply: false, inReplyTo: d.inReplyTo, html: d.html, text: '' };
      if (d.encrypt) {
        msg.protection = 'encrypted';
        msg.secret = { subject: msg.subject, html: d.html, text: '' };
        if (db.settings.pgpHideSubject !== false) msg.subject = '...';
        msg.snippet = 'Encrypted email';
        msg.html = '';
      } else if (d.sign) msg.protection = 'signed';
      db.outbox.push({ id: oid, at, draft: JSON.stringify(d), msg });
      if (d.followUp && d.followUp > 0) db.followUps.push({ id: oid, account: acc.id, messageId: oid, subject: d.subject || '(No subject)', to: rcpt, sent: Date.now(), due: Date.now() + d.followUp * 86_400_000, state: 'waiting', notified: false });
      save();
      deliver(oid);
      return oid;
    },
    mailUnsend: async (oid) => { const i = db.outbox.findIndex((o) => o.id === oid); if (i < 0) return null; const [o] = db.outbox.splice(i, 1); delete sendErrors[oid]; const f = db.followUps.find((x) => x.id === oid); if (f) f.state = 'done'; save(); return o.draft; },
    mailDraftSave: async (did, d) => {
      const acc = db.accounts.find((a) => a.id === d.account);
      if (!acc) throw new Error('Pick the account to send from.');
      const key = did ?? `draft-${id()}`;
      // Its first save takes the place of the draft from the server it was written from.
      const { replaces, ...kept } = d;
      if (!did && replaces) db.mail = db.mail.filter((m) => !(m.id === replaces && m.folder === 'drafts' && !m.draft));
      const text = d.html.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim();
      const contacts = (v: string) => v.split(/[,;]/).map((a) => ({ name: (/^(.*)</.exec(a)?.[1] ?? '').trim(), address: (/<([^>]+)>/.exec(a)?.[1] ?? a).trim() })).filter((c) => c.address);
      const msg: SampleMail = { id: key, account: acc.id, folder: 'drafts', remote: '', thread: d.inReplyTo || key, messageId: key, from: { name: d.fromName || 'Ana', address: d.from?.trim().toLowerCase() || acc.user }, to: contacts(d.to), cc: contacts(d.cc),
        subject: d.subject || '(No subject)', snippet: text.slice(0, 160), date: Date.now(), unread: false, starred: false, pinned: false, muted: false, stack: 'people', snoozed: null, tasked: false,
        attachments: [], unsubscribe: null, images: false, suggestion: null, needsReply: false, inReplyTo: d.inReplyTo, html: d.html, text, draft: JSON.stringify({ ...kept, files: [], sendAt: null }) };
      const i = db.mail.findIndex((m) => m.id === key);
      if (i >= 0) db.mail[i] = msg; else db.mail.push(msg);
      save();
      return key;
    },
    mailDraftOpen: async (did) => {
      const m = db.mail.find((x) => x.id === did);
      if (!m || m.draft) return m?.draft ?? null;
      if (m.folder !== 'drafts' || !m.remote) return null;
      const typed = (list: { name: string; address: string }[]) => list.map((c) => (c.name ? `${c.name} <${c.address}>` : c.address)).join(', ');
      const d: DraftIn = { account: m.account, from: '', to: typed(m.to), cc: typed(m.cc), subject: m.subject, html: m.html, inReplyTo: m.inReplyTo, sendAt: null, files: [], calendar: null, replaces: m.id };
      return JSON.stringify(d);
    },
    mailDraftDelete: async (did) => { db.mail = db.mail.filter((m) => !(m.id === did && m.draft)); save(); },
    mailOutbox: async () => db.outbox.slice().sort((a, b) => a.at - b.at).map((o) => {
      const d = JSON.parse(o.draft) as DraftIn;
      return { id: o.id, account: o.msg.account, sendAt: o.at, sender: o.msg.from.address, recipients: `${d.to},${d.cc}`.split(/[,;]/).map((a) => a.trim()).filter(Boolean), draft: o.draft, error: sendErrors[o.id] ?? null };
    }),
    mailSendNow: async (oid) => { const o = db.outbox.find((x) => x.id === oid); if (!o) return false; o.at = Date.now(); save(); deliver(oid); return true; },
    mailAttachment: async () => {},
    // A small picture and a one-page PDF stand for any file.
    mailAttachmentPreview: async (mid, index) => {
      const a = db.mail.find((m) => m.id === mid)?.attachments.find((x) => x.index === index);
      if (!a) throw new Error('That attachment is gone.');
      if (/\.pdf$/i.test(a.name)) return { mime: 'application/pdf', data: btoa('%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj 2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj 3 0 obj<</Type/Page/MediaBox[0 0 300 144]/Parent 2 0 R>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF') };
      if (/\.(png|jpe?g|gif|webp|bmp)$/i.test(a.name)) {
        const c = document.createElement('canvas'), g = c.getContext('2d');
        c.width = 640; c.height = 260;
        if (g) {
          g.fillStyle = '#fff'; g.fillRect(0, 0, 640, 260);
          g.fillStyle = '#0f6cbd'; g.fillRect(0, 0, 640, 56);
          g.fillStyle = '#fff'; g.font = '600 22px "Segoe UI", sans-serif'; g.fillText('SkyHigh Air · Boarding pass', 24, 36);
          g.fillStyle = '#1b1b1b'; g.font = '600 18px "Segoe UI", sans-serif'; g.fillText('Ana · Flight SH123 to Tokyo Haneda', 24, 104);
          g.fillStyle = '#5c5c5c'; g.font = '15px "Segoe UI", sans-serif'; g.fillText('Gate 42   ·   Seat 14A   ·   Boarding 09:20', 24, 140);
          for (let x = 24; x < 616; x += 6) { g.fillStyle = '#1b1b1b'; g.fillRect(x, 180, (x * 7) % 4 + 1, 52); }
        }
        return { mime: 'image/png', data: c.toDataURL('image/png').split(',')[1] };
      }
      throw new Error('This file cannot be shown here. Open it in its app.');
    },
    mailToTask: async (mid) => {
      const m = db.mail.find((x) => x.id === mid);
      if (!m) throw new Error('That email is gone.');
      m.tasked = true;
      const acc = db.accounts.find((a) => a.id === m.account);
      const it: Item = { id: id(), kind: 'task', title: `Reply: ${m.subject}`, calendar: 'local', space: acc?.space ?? null, date: todayKey(), endDate: null, start: null, end: null, icon: 'task', location: '', notes: `From ${m.from.name || m.from.address}: ${m.snippet}`,
        tags: [], done: false, estimate: null, fromEmail: true, updated: Date.now(), repeat: null, skip: [], series: null, remote: null };
      db.items.push(it); save(); return it;
    },
    mailInvite: async (mid, answer) => {
      const m = db.mail.find((x) => x.id === mid), s = m?.suggestion;
      if (!m || !s || s.kind !== 'invite') throw new Error('That email is not an invitation.');
      m.unread = false;
      if (answer === 'no') { save(); return null; }
      const acc = db.accounts.find((a) => a.id === m.account);
      const it: Item = { id: id(), kind: 'event', title: s.title, calendar: 'local', space: acc?.space ?? null, date: s.date, endDate: null, start: s.start, end: s.end, icon: 'meet', location: s.location,
        notes: '', tags: [], done: false, estimate: null, fromEmail: true, updated: Date.now(), repeat: null, skip: [], series: null, remote: { uid: s.uid, href: '', etag: '', recurring: false } };
      db.items.push(it); save(); return it;
    },
    mailUnsubscribe: async (mid) => { const m = db.mail.find((x) => x.id === mid); if (!m?.unsubscribe) throw new Error('This email has no unsubscribe address.'); m.folder = 'archive'; save(); return 'Unsubscribed.'; },
    mailAutoReply: async () => [],
    mirrorCalendar: async (_account, name) => `sample-calendar-${name.replace(/\W+/g, '-').toLowerCase()}`,
    mirrorNow: async () => [],
    exportIcs: async (space) => `C:\\Users\\you\\Downloads\\TimeStack - ${space ? (db.spaces.find((s) => s.id === space)?.name ?? space) : 'All'} - ${todayKey()}.ics`,
    importTasks: async (account, token, space) => {
      await wait(200);
      if (!account && token !== 'sample-token') throw new Error('Todoist did not accept that token.');
      const src = account ? (db.accounts.find((a) => a.id === account)?.kind === 'google' ? 'gtask' : 'todo') : 'todoist';
      const found: [string, string, string | null, number | null][] = src === 'todoist'
        ? [['1', 'Edit the launch video', addKey(todayKey(), 2), 90], ['2', 'Mix the intro track', null, null]]
        : [['1', src === 'gtask' ? 'Renew passport' : 'Buy stamps', addKey(todayKey(), 1), null], ['2', 'Call the plumber', null, null]];
      let added = 0, skipped = 0;
      for (const [rid, title, date, est] of found) {
        const iid = `${src}:${rid}`;
        if (db.items.some((i) => i.id === iid)) { skipped++; continue; }
        db.items.push({ id: iid, kind: 'task', title, calendar: 'local', space, date: date ?? todayKey(), endDate: null, start: null, end: null, icon: 'task', location: '', notes: '', tags: [], done: false,
          estimate: est, fromEmail: false, updated: Date.now(), repeat: null, skip: [], series: null, remote: null, taskLink: account ? { account, list: 'L1', id: rid } : null });
        added++;
      }
      if (account && !(db.taskSync ??= []).includes(account)) db.taskSync.push(account);
      save(); return { added, skipped };
    },
    taskSyncAccounts: async () => db.accounts.filter((a) => (db.taskSync ?? []).includes(a.id)).map((a) => a.id),
    stopTaskSync: async (id) => {
      db.taskSync = (db.taskSync ?? []).filter((t) => t !== id);
      for (const i of db.items) if (i.taskLink?.account === id && !i.done) i.taskLink = null;
      save();
    },
    backupStatus: async () => ({ dir: db.settings.backupDir || 'C:\\Users\\you\\Documents\\TimeStack Backups', hasPassword: !!sampleBackup.password, last: sampleBackup.files[0]?.at ?? null, files: [...sampleBackup.files] }),
    backupNow: async () => {
      if (!sampleBackup.password) throw new Error('Set a backup password first.');
      const at = Date.now(), d = new Date(at), p = (n: number) => String(n).padStart(2, '0');
      const name = `TimeStack backup ${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}${sampleBackup.files.length ? '-' + sampleBackup.files.length : ''}.tsbackup`;
      sampleBackup.files.unshift({ path: `sample\\${name}`, name, bytes: JSON.stringify(db).length, at });
      sampleBackup.data[name] = JSON.stringify({ items: db.items.filter((i) => i.calendar === 'local'), habits: db.habits, countdowns: db.countdowns, settings: db.settings });
      return `sample\\${name}`;
    },
    backupPassword: async (pw) => { sampleBackup.password = pw; },
    backupRestore: async (path, pw) => {
      if (pw !== sampleBackup.password) throw new Error('The password is wrong, or the backup was changed.');
      const b = JSON.parse(sampleBackup.data[path.split('\\').pop() ?? ''] ?? '{}') as { items: Item[]; habits: typeof db.habits; countdowns: typeof db.countdowns };
      for (const it of b.items ?? []) { const i = db.items.findIndex((x) => x.id === it.id); if (i >= 0) db.items[i] = it; else db.items.push(it); }
      save();
      return { spaces: db.spaces.length, items: b.items?.length ?? 0, others: (b.habits?.length ?? 0) + (b.countdowns?.length ?? 0) };
    },
    mailStorage: async () => [db.mail.length, JSON.stringify(db.mail).length],
    mailFreeSpace: async () => 0,
    mailOlderCount: async (period) => db.accounts.filter((a) => a.mail).map((a) => {
      const available = a.mail, emails = !available || a.error || ['30', '90'].includes(period) ? 0 : OLDER[a.id] ?? 0;
      return { account: a.id, name: a.name, address: a.user, available, emails, bytes: emails * 120_000, days: Math.ceil((emails * 120_000) / 1e9), error: a.error };
    }),
    mailOlderStart: async (accounts, period) => {
      if (db.settings.offlineMail !== period) throw new Error('The Offline mail setting was not saved. Nothing was downloaded.');
      older = db.accounts.filter((a) => accounts.includes(a.id)).map((a) => ({ account: a.id, name: a.name, state: 'downloading', done: 1200, total: OLDER[a.id] ?? 0, failed: 0, error: null }));
    },
    mailOlderStop: async (account) => { older = older.filter((o) => o.account !== account); },
    mailOlderStatus: async () => older.map((o) => ({ ...o })),
    onOlder: () => {},
    importMail: async (account, files) => {
      let added = 0, skipped = 0;
      for (const [name, b64] of files) {
        const text = atob(b64);
        const parts = name.toLowerCase().endsWith('.eml') || !text.startsWith('From ') ? [text] : text.split(/\r?\n(?=From )/).map((p) => p.replace(/^From [^\n]*\n/, ''));
        for (const raw of parts) {
          const subject = /^Subject: (.*)$/im.exec(raw)?.[1]?.trim() ?? '(no subject)';
          const from = /^From: (.*)$/im.exec(raw)?.[1]?.trim() ?? '';
          const mid = `import-${subject}-${from}`;
          if (db.mail.some((m) => m.id === mid)) { skipped++; continue; }
          const addr = /<([^>]+)>/.exec(from)?.[1] ?? from;
          db.mail.push({ ...db.mail[0], id: mid, messageId: `${mid}@import.example`, thread: mid, account, folder: 'archive', subject, from: { name: from.split('<')[0].trim(), address: addr }, unread: false, starred: false, pinned: false, snippet: raw.split(/\r?\n\r?\n/)[1]?.slice(0, 80) ?? '', date: Date.now(), suggestion: null, unsubscribe: null, attachments: [] } as SampleMail);
          added++;
        }
      }
      save(); return [added, skipped];
    },
    importMailPath: async function (this: Backend, account: string) { return this.importMail(account, [['Inbox', btoa('From a@x Tue Nov 24 2026\nFrom: Old Friend <old@friend.example>\nSubject: Thunderbird letter\n\nKept for years.\n')]]); },
    thunderbirdScan: async () => [{ name: 'abcd1234.default-release', accounts: [{ name: 'Fastmail', address: 'ana@fastmail.example', imap: 'imaps://imap.fastmail.com:993', smtp: 'smtps://smtp.fastmail.com:465' }], folders: [['Inbox', 'C:\\Users\\you\\AppData\\Roaming\\Thunderbird\\Profiles\\abcd1234.default-release\\Mail\\Local Folders\\Inbox', 20480]] }],
    // The browser sample has a newer release waiting, so the dialog can be tried.
    updateStatus: async () => ({ available: true, current: '0.1.0', offer: null, checked: null }),
    updateCheck: async () => { await wait(300); return SAMPLE_OFFER; },
    updateInstall: async () => { await wait(300); return SAMPLE_OFFER.version; },
    onUpdate: () => {},
    // AI in the browser sample: canned answers, the same rules as the app.
    aiKey: async (provider, key) => { if (key.trim()) sampleKeys[provider] = key.trim(); else delete sampleKeys[provider]; },
    aiHasKey: async (provider) => !!sampleKeys[provider],
    aiCheck: async () => { await wait(200); sampleAiReady(db.settings); return sampleModel(db.settings); },
    aiPreview: async (kind, mid, draft, note) => {
      if (kind === 'habit') {
        const h = db.habits.find((x) => x.id === mid), ask = JSON.parse(note ?? '{}') as { need: number; options: { date: string; start: number }[] };
        return `Habit: ${h?.title}, ${h?.minutes} minutes, ${h?.perWeek} times a week\n\nChoose ${ask.need} of these free times:\n${ask.options.map((o, i) => `${i + 1}. ${o.date}, ${Math.floor(o.start / 60)}:${String(o.start % 60).padStart(2, '0')}`).join('\n')}`;
      }
      if (draft) return sampleDraftText(kind, draft);
      const m = db.mail.find((x) => x.id === mid);
      return m ? `From: ${m.from.name} <${m.from.address}>\nSubject: ${m.subject}\n\n${m.snippet}` : 'Today is 2026-11-24 (Tuesday).\n\nEvents:\n- 2026-11-24 13:00–14:00 Design review\n\nOpen tasks:\n- Pay rent (due 2026-11-24)';
    },
    aiEmail: async (kind, mid, note) => {
      await wait(250); sampleAiReady(db.settings);
      const m = db.mail.find((x) => x.id === mid);
      if (!m) throw new Error('That email is gone.');
      if (kind === 'summary') return `${m.from.name} writes about “${m.subject}” and asks for an answer by Friday.`;
      if (kind === 'reply') return note?.trim() ? `Hi ${m.from.name.split(' ')[0]},\n\nThank you for asking. I can't make Friday, but next week works; [choose] a day.\n` : `Hi ${m.from.name.split(' ')[0]},\n\nThank you. Friday works for me; [choose] a time.\n`;
      return [{ title: m.subject, date: addKey(todayKey(), 3), start: 750, end: 810, kind: 'event' as const }];
    },
    // The browser sample's answers for the other AI requests (crates/timestack/src/ai_assist.rs).
    aiDo: async function <K extends keyof AiDoKinds>(kind: K, id: string | null, note: string): Promise<AiDoKinds[K]> {
      await wait(200); sampleAiReady(db.settings);
      const src = (m: SampleMail): AiSource => ({ id: m.id, subject: m.subject, from: m.from.name || m.from.address, date: m.date });
      const first = (m?: SampleMail) => (m?.from.name || 'there').split(' ')[0];
      const out: { [P in keyof AiDoKinds]: () => AiDoKinds[P] } = {
        quick: () => ({ replies: ['Friday works for me.', 'Sorry, I can’t make Friday.', 'What time suits you?'], meeting: true }),
        slots: () => `Hi ${first(db.mail.find((x) => x.id === id))},\n\nI could do Thursday, November 26, 14:00–15:00, or Friday, November 27, 10:00–11:00. Would either suit you?\n`,
        quickadd: () => {
          if (!note.trim()) throw new Error('Type what and when first.');
          return { title: 'Lunch with Sam', date: addKey(todayKey(), 3), start: 750, end: 810, endDate: null, location: 'Café Luna', repeat: 'FREQ=WEEKLY;INTERVAL=2;BYDAY=FR', task: false };
        },
        triage: () => {
          const unread = db.mail.filter((m) => m.folder === 'inbox' && m.unread);
          if (!unread.length) throw new Error('No unread email in your inbox.');
          return unread.slice(0, 30).map((m, i): AiMark => ({ id: m.id, need: i === 0 ? 'reply' : i === 1 ? 'act' : 'read', why: i === 0 ? `${first(m)} asks about Friday` : i === 1 ? 'Something to do' : 'Worth a look' }));
        },
        askmail: () => {
          const words = note.toLowerCase().split(/\W+/).filter((w) => w.length > 3);
          const hit = db.mail.find((m) => words.some((w) => `${m.subject} ${m.snippet}`.toLowerCase().includes(w)));
          return hit ? { answer: `${hit.from.name} wrote about “${hit.subject}”.`, sources: [src(hit)] } : { answer: 'No email on this PC matches that question.', sources: [] };
        },
        plan: () => {
          const open = db.items.filter((i) => i.kind === 'task' && !i.done && i.start === null && i.date <= todayKey());
          if (!open.length) throw new Error('No open tasks without a time for today.');
          return open.slice(0, 2).map((t, i): AiPlanned => ({ id: t.id, title: t.title, start: 15 * 60 + i * 45, end: 15 * 60 + i * 45 + 30 }));
        },
        // The last time of the last days, so it differs from what the window suggests.
        habit: () => {
          const ask = JSON.parse(note) as { need: number; options: { date: string }[] };
          const days = [...new Set(ask.options.map((o) => o.date))].slice(-ask.need);
          return { pick: days.map((d) => ask.options.map((o) => o.date).lastIndexOf(d)), why: 'Short sessions on separate days.' };
        },
        prep: () => ({ answer: 'This is the review of the new layout. Sam asked to see the mockups first, so bring them.', sources: db.mail.slice(0, 1).map(src) }),
        review: () => 'Most of your time went to Work this week, with steady focus mornings. Two tasks slipped; plan them into Monday morning.',
      };
      return out[kind]();
    },
    aiPlans: async (q) => { await wait(250); sampleAiReady(db.settings); return q.trim() ? 'You are free on Thursday afternoon after 14:00.' : 'A design review at 13:00 is the main event today; you have two free hours this afternoon, and one email needs a reply.'; },
    aiDraft: async (kind, draft) => {
      await wait(kind === 'suggest' ? 120 : 250); sampleAiReady(db.settings);
      if (kind === 'suggest') {
        const t = draft.before;
        if (!t.trim() && db.settings.aiOpening === false) throw new Error('Turn on Suggest how to begin in Settings › AI first.');
        if (t.trim() && !db.settings.aiSuggest) throw new Error('Turn on Suggest as I write in Settings › AI first.');
        if (!t.trim()) return /lunch/i.test(draft.subject) ? 'Hi Sam, thanks for asking. Friday works for me.' : draft.subject.trim() ? 'Hi, I hope you are well.' : '';
        return /thank you for\s$/i.test(t) ? 'your quick reply.' : /see you\s$/i.test(t) ? 'on Friday.' : '';
      }
      if (kind === 'rewrite') {
        if (!draft.selection?.trim()) throw new Error('Select the text to change first.');
        return /shorter/i.test(draft.instruction) ? 'Friday works.' : /formal/i.test(draft.instruction) ? 'Friday would suit me well.' : 'Friday works for me!';
      }
      if (!draft.instruction.trim()) throw new Error('Describe what to write first.');
      return `${/\S/.test(draft.before) ? '' : 'Hi Sam,\n\n'}Friday at 12:30 works for me. Shall we meet at [choose]?`;
    },
    programPath: async () => 'C:\\Users\\you\\AppData\\Local\\Programs\\TimeStack\\timestack.exe',
    // Account and devices in the browser sample: a pretend server in memory.
    // The settings file (docs/features/29-storage-backup-and-import.md); in a browser it downloads.
    exportSettings: async () => {
      const own = Object.fromEntries(Object.entries(db.settings).filter(([k]) => !DEVICE_KEYS.includes(k)));
      const text = JSON.stringify({ timestack: 'settings', version: 1, exported: todayKey(), settings: own, spaces: db.spaces }, null, 2);
      const name = `TimeStack settings ${todayKey()}.json`;
      try {
        const a = document.createElement('a');
        a.href = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
        a.download = name;
        a.click();
      } catch { /* not in a browser */ }
      return `Downloads\\${name}`;
    },
    importSettings: async (text) => {
      let f: { timestack?: string; version?: number; settings?: Record<string, unknown>; spaces?: Space[] };
      try { f = JSON.parse(text); } catch { throw new Error('This is not a TimeStack settings file.'); }
      if (f.timestack !== 'settings') throw new Error('This is not a TimeStack settings file.');
      if (!f.version || f.version > 1) throw new Error('This settings file is from a newer TimeStack. Update TimeStack first.');
      const incoming = Object.fromEntries(Object.entries(f.settings ?? {}).filter(([k]) => !DEVICE_KEYS.includes(k)));
      const own = Object.fromEntries(Object.entries(db.settings).filter(([k]) => DEVICE_KEYS.includes(k)));
      db.settings = { ...incoming, ...own };
      for (const sp of f.spaces ?? []) { const i = db.spaces.findIndex((x) => x.id === sp.id); if (i >= 0) db.spaces[i] = sp; else db.spaces.push(sp); }
      await ok();
      return { settings: Object.keys(incoming).length, spaces: (f.spaces ?? []).length };
    },
    onMail: (h) => { mailHandlers.push(h); },
    onMarking: (h) => { markHandlers.push(h); },
    onCommand: () => {},
    // The lock lives in sessionStorage, so a reload keeps it, as the app's does.
    lockStatus: async () => ({ locked: sessionStorage.getItem(LOCK) === '1', available: true }),
    lockNow: async () => {
      if (!(db.settings as { appLock?: boolean }).appLock) return false;
      sessionStorage.setItem(LOCK, '1');
      lockedHandlers.forEach((h) => h());
      return true;
    },
    unlock: async () => { sessionStorage.removeItem(LOCK); return true; },
    lockVerify: async () => true,
    onLocked: (handler) => { lockedHandlers.push(handler); },
    onDataChanged: () => {},
    onAccountsChanged: () => {},
    startCommand: () => new URLSearchParams(location.search).get('cmd'),
    // Contacts, follow-ups and encryption in the browser sample: the same rules as the app.
    peopleList: async () => [...db.people].sort((a, b) => Number(b.favorite) - Number(a.favorite) || a.name.localeCompare(b.name)),
    personSave: async (p) => {
      const out = checkPerson({ ...p, id: p.id || id(), updated: Date.now() });
      if (out.key && !out.key.startsWith('-----BEGIN PGP PUBLIC KEY BLOCK-----')) throw new Error('This is not an OpenPGP public key.');
      const i = db.people.findIndex((x) => x.id === out.id);
      // As contact_sync::save: once in an account's address book, they stay in it.
      const link = db.people[i]?.link ?? (out.link && (db.contactSync ?? []).includes(out.link.account) ? { account: out.link.account, id: out.link.id || `c-${out.id}` } : undefined);
      if (link) out.link = link; else delete out.link;
      if (i >= 0) db.people[i] = out; else db.people.push(out);
      if (out.birthday && !db.calendars.some((c) => c.id === 'birthdays')) db.calendars.push({ id: 'birthdays', name: 'Birthdays', source: 'local', account: '', color: null, space: null, visible: true, readOnly: true, remote: '' });
      save(); return out;
    },
    personDelete: async (pid) => { db.people = db.people.filter((p) => p.id !== pid); save(); },
    peopleImport: async (text) => {
      const found = readVcards(text);
      if (!found.length) throw new Error('No contacts were found in the file.');
      let added = 0, updated = 0;
      for (const p of found) {
        const old = db.people.find((o) => p.emails.some((e) => o.emails.includes(e)));
        if (old) { for (const e of p.emails) if (!old.emails.includes(e)) old.emails.push(e); old.company ||= p.company; old.birthday ||= p.birthday; updated++; }
        else { db.people.push({ ...p, id: id() }); added++; }
      }
      if (db.people.some((p) => p.birthday) && !db.calendars.some((c) => c.id === 'birthdays')) db.calendars.push({ id: 'birthdays', name: 'Birthdays', source: 'local', account: '', color: null, space: null, visible: true, readOnly: true, remote: '' });
      save(); return [added, updated];
    },
    contactSyncStart: async (aid) => {
      await wait(300);
      const a = db.accounts.find((x) => x.id === aid);
      if (!a) throw new Error('The account is gone.');
      if (!(db.contactSync ??= []).includes(aid)) db.contactSync.push(aid);
      // The account's address book: Sam, who is here too, and Lena.
      const there: [string, string, string, string][] = [['c-sam', 'Sam Lee', 'sam@example.com', '+1 555 0199'], ['c-lena', 'Lena Novak', 'lena@example.org', '+1 555 0142']];
      for (const [cid, name, email, phone] of there) {
        const p = db.people.find((x) => x.link?.id === cid || (!x.link && x.emails.includes(email)));
        if (!p) db.people.push({ id: id(), name, emails: [email], phones: [phone], company: '', title: '', birthday: null, address: '', links: [], notes: '', favorite: false, key: '', updated: Date.now(), link: { account: aid, id: cid } });
        else { if (!p.phones.includes(phone)) p.phones.push(phone); p.link = { account: aid, id: cid }; }
      }
      save(); return db.people.filter((p) => p.link?.account === aid).length;
    },
    contactSyncStop: async (aid) => { unlinkPeople(aid); save(); },
    peopleExport: async () => {
      if (!db.people.length) throw new Error('There is no one in Contacts yet.');
      return `C:\\Users\\you\\Downloads\\TimeStack contacts ${todayKey()}.vcf`;
    },
    peopleSuggest: async (query) => {
      const q = query.trim().toLowerCase();
      if (!q) return [];
      const mine = (a: string) => db.accounts.some((acc) => acc.user === a || (acc.aliases ?? []).includes(a));
      const out: { name: string; address: string; person: string | null }[] = [];
      for (const p of [...db.people].sort((a, b) => Number(b.favorite) - Number(a.favorite))) {
        if (![p.name, p.company, ...p.emails].some((x) => x.toLowerCase().includes(q))) continue;
        for (const e of p.emails) if (out.length < 8 && !mine(e)) out.push({ name: p.name, address: e, person: p.id });
      }
      for (const m of db.mail) for (const c of [m.from, ...m.to, ...m.cc]) {
        if (out.length >= 8 || mine(c.address) || out.some((s) => s.address === c.address)) continue;
        if (`${c.name} ${c.address}`.toLowerCase().includes(q)) out.push({ name: c.name, address: c.address, person: null });
      }
      return out;
    },
    followUps: async () => {
      const now = Date.now(), week = now - 7 * 86_400_000;
      for (const f of db.followUps) {
        if (f.state !== 'waiting' && f.state !== 'due') continue;
        const replied = db.mail.some((m) => m.account === f.account && m.folder !== 'sent' && (m.inReplyTo === f.messageId || m.thread === f.messageId) && m.date >= f.sent);
        if (replied) f.state = 'replied'; else if (now >= f.due) f.state = 'due';
      }
      save();
      return db.followUps.filter((f) => f.state === 'waiting' || f.state === 'due' || (f.state === 'replied' && f.due >= week)).sort((a, b) => a.due - b.due);
    },
    followUpDone: async (fid) => { const f = db.followUps.find((x) => x.id === fid); if (f) f.state = 'done'; save(); },
    pgpKeys: async () => db.keys.map(({ secret: _s, ...k }) => k),
    pgpCreate: async (address, _name) => {
      await wait(200);
      const a = address.trim().toLowerCase();
      if (!db.accounts.some((acc) => acc.mail && (acc.user === a || (acc.aliases ?? []).includes(a)))) throw new Error(`${a} is not one of your mailbox addresses.`);
      db.keys = db.keys.filter((k) => k.address !== a);
      const k = { id: id(), address: a, fingerprint: SAMPLE_FPR, created: Date.now(), public: SAMPLE_PRIYA_KEY.replace('Priya', 'You'), secret: 'sample' };
      db.keys.push(k); save();
      const { secret: _s, ...view } = k;
      return view;
    },
    pgpImport: async (armored, passphrase) => {
      if (!armored.includes('-----BEGIN PGP PRIVATE KEY BLOCK-----')) throw new Error('This is not an OpenPGP private key.');
      if (passphrase === 'wrong') throw new Error('The passphrase does not unlock this key.');
      return (makeKey(db, db.accounts.find((a) => a.mail)?.user ?? ''));
    },
    pgpExport: async (kid, passphrase) => {
      if (passphrase.length < 8) throw new Error('Choose a passphrase of at least 8 characters to protect the copy.');
      const k = db.keys.find((x) => x.id === kid); if (!k) throw new Error('That key is gone.');
      return `C:\\Users\\you\\Downloads\\${k.address} private key.asc`;
    },
    pgpDelete: async (kid) => { db.keys = db.keys.filter((k) => k.id !== kid); save(); },
    pgpKeyInfo: async (armored) => {
      if (!armored.trim().startsWith('-----BEGIN PGP PUBLIC KEY BLOCK-----')) throw new Error('This is not an OpenPGP public key.');
      return { fingerprint: SAMPLE_FPR, users: ['Sample <sample@example.com>'], addresses: ['sample@example.com'] };
    },
    pgpRecipients: async (sender, addresses) => [db.keys.some((k) => k.address === sender.trim().toLowerCase()), addresses.map((a) => [a.trim().toLowerCase(), sampleKeyOf(db, a)] as [string, KeySourceT])],
    pgpAutocryptKey: async (address) => db.autocrypt[address.trim().toLowerCase()] ?? null,
  };
  function makeKey(d: Db, address: string) {
    const a = address.toLowerCase();
    d.keys = d.keys.filter((k) => k.address !== a);
    const k = { id: id(), address: a, fingerprint: SAMPLE_FPR, created: Date.now(), public: SAMPLE_PRIYA_KEY.replace('Priya', 'You'), secret: 'imported' };
    d.keys.push(k); save();
    const { secret: _s, ...view } = k;
    return view;
  }
}

type KeySourceT = 'contact' | 'own' | 'autocrypt' | 'none';
function sampleKeyOf(d: Db, address: string): KeySourceT {
  const a = address.trim().toLowerCase();
  if (d.people.some((p) => p.key && p.emails.includes(a))) return 'contact';
  if (d.keys.some((k) => k.address === a)) return 'own';
  return d.autocrypt[a] ? 'autocrypt' : 'none';
}
const SAMPLE_FPR = '3A1F 22C0 9B7E 41D5 0C6A  8E2F 7D10 B4A9 51C3 E806'.replace(/\s/g, '');
const SAMPLE_PRIYA_KEY = '-----BEGIN PGP PUBLIC KEY BLOCK-----\n\nmDMEZ1xAbRYJKwYBBAHaRw8BAQdA0Priya0sample0key0for0the0browser0sample0only\n=SAMP\n-----END PGP PUBLIC KEY BLOCK-----';

/** As Person::checked in crates/timestack-core/src/contact.rs. */
function checkPerson(p: Person): Person {
  const one = (s: string) => s.replace(/[\u0000-\u001f]/g, '').trim();
  const emails: string[] = [];
  for (const e of p.emails.map((x) => one(x).toLowerCase()).filter(Boolean)) {
    if (!/^[^\s@<>()[\]\\,;:"']+@[^\s@<>()[\]\\,;:"']+\.[^\s@<>()[\]\\,;:"'.]+$/.test(e)) throw new Error(`${e} is not an email address.`);
    if (!emails.includes(e)) emails.push(e);
  }
  const links = p.links.map(one).filter(Boolean);
  for (const l of links) if (!/^https:\/\/\S+$/.test(l)) throw new Error(`${l} is not a web address starting with https://.`);
  const name = one(p.name) || emails[0] || '';
  if (!name) throw new Error('Add a name or an email address.');
  return { ...p, name, emails, links, phones: p.phones.map(one).filter(Boolean), company: one(p.company), title: one(p.title) };
}
/** The address book's birthdays as all-day events, as the store makes them. */
function birthdays(people: Person[], from: string, to: string): Item[] {
  const out: Item[] = [];
  for (const p of people) {
    if (!p.birthday) continue;
    const m = /^(\d{4}|-)-?(\d{2})-(\d{2})$/.exec(p.birthday);
    if (!m) continue;
    for (let y = Number(from.slice(0, 4)); y <= Number(to.slice(0, 4)); y++) {
      const day = `${y}-${m[2]}-${m[3]}`;
      if (day < from || day > to) continue;
      const age = m[1] !== '-' ? y - Number(m[1]) : 0;
      out.push({ id: `birthday:${p.id}@${day}`, kind: 'event', title: age > 0 ? `${p.name} turns ${age}` : `${p.name}'s birthday`, calendar: 'birthdays', space: null, date: day, endDate: null, start: null, end: null, icon: 'star', location: '', notes: '', tags: [], done: false, estimate: null, fromEmail: false, updated: 0, repeat: null, skip: [], series: `birthday:${p.id}`, remote: null });
    }
  }
  return out;
}
/** A small vCard reader for the browser sample (the app reads them in Rust). */
function readVcards(text: string): Person[] {
  const out: Person[] = [];
  for (const card of text.replace(/\r?\n[ \t]/g, '').split(/BEGIN:VCARD/i).slice(1)) {
    const get = (k: string) => [...card.matchAll(new RegExp(`^(?:item\\d+\\.)?${k}[^:\\n]*:(.*)$`, 'gim'))].map((x) => x[1].trim().replace(/\\,/g, ',').replace(/\\n/g, '\n'));
    const emails = get('EMAIL').map((e) => e.toLowerCase());
    const name = get('FN')[0] ?? '';
    if (!name && !emails.length) continue;
    const b = get('BDAY')[0]?.replace(/^(\d{4})(\d{2})(\d{2})$/, '$1-$2-$3') ?? null;
    out.push({ id: '', name: name || emails[0], emails, phones: get('TEL'), company: (get('ORG')[0] ?? '').split(';')[0], title: get('TITLE')[0] ?? '', birthday: b, address: '', links: get('URL').filter((u) => u.startsWith('https://')), notes: get('NOTE')[0] ?? '', favorite: false, key: '', updated: Date.now() });
  }
  return out;
}

/** Starts the sample over (Settings › About › Reset in the browser). */
const LOCK = 'timestack-sample-locked';
/** Settings that belong to one PC (as in crates/timestack-core/src/settings_file.rs). */
const DEVICE_KEYS = ['autostart', 'startMode', 'onClose', 'keepReady', 'backupDir', 'backupAuto', 'backupEvery', 'backupKeep', 'mirrors', 'updates', 'beta', 'jumplist', 'taskbarFocus', 'taskbarBadge', 'mcpOn', 'sigs', 'sigProfiles', 'sigUse', 'welcomed', 'appLock', 'lockAfter'];
const lockedHandlers: (() => void)[] = [];

/** As `parse_addresses` in timestack-core: any separator, lowercase, each once, without the mailbox's own. */
function otherAddresses(text: string, own: string): string[] {
  const out: string[] = [], bad: string[] = [];
  for (const part of text.split(/[\s,;]+/).filter(Boolean)) {
    const a = part.replace(/^<|>$/g, '').toLowerCase();
    const [local, domain, extra] = a.split('@');
    if (!local || !domain || extra !== undefined || !domain.includes('.') || domain.startsWith('.') || domain.endsWith('.') || a.includes('..')) bad.push(part);
    else if (!out.includes(a) && a !== own.toLowerCase()) out.push(a);
  }
  if (bad.length) throw new Error(`Check the other addresses: these are not email addresses: ${bad.join(', ')}.`);
  return out;
}

export function resetSample() { try { localStorage.removeItem(KEY); } catch { /* ignore */ } }
