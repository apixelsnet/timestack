// Quick add words, read the same way as timestack-core/src/quickadd.rs. The
// window asks Rust; the sample backend uses this copy. Both are held to
// crates/timestack-core/src/quickadd-cases.json.
// Feature doc: docs/features/20-event-editing-and-quick-add.md
import type { QuickAdd } from './types';
import { addKey, keyOf, parseKey } from './time';

const DAY = 24 * 60, NOON = 12 * 60;
const WEEKDAYS = ['sunday', 'monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday'];
const CODES = ['SU', 'MO', 'TU', 'WE', 'TH', 'FR', 'SA'];
const MONTHS = ['january', 'february', 'march', 'april', 'may', 'june', 'july', 'august', 'september', 'october', 'november', 'december'];
/** Read together with the number before them: "7 pm" as 7pm, "2 hours" as 2hours. */
const JOINED = ['am', 'pm', 'a.m', 'p.m', 'a.m.', 'p.m.', 'h', 'hr', 'hrs', 'hour', 'hours', 'min', 'mins', 'minute', 'minutes'];
/** When a part of the day starts, for words right after a day. */
const PARTS = new Map([['morning', 9 * 60], ['afternoon', 14 * 60], ['evening', 19 * 60], ['night', 20 * 60]]);
const COUNTS = new Map([['a', 1], ['one', 1], ['two', 2], ['three', 3], ['four', 4]]);
const DASH = /[-–—]/;

/** A number of up to `most` digits and nothing else. */
const digits = (t: string, most: number) => (t.length <= most && /^[0-9]+$/.test(t) ? Number(t) : null);
const bare = (w: string) => w.replace(/\.+$/, '');
const weekday = (word: string) => { const w = bare(word); return w.length < 3 ? -1 : WEEKDAYS.findIndex((d) => d.startsWith(w)); };
const month = (word: string) => { const w = bare(word); return w === 'sept' ? 9 : w.length < 3 ? 0 : MONTHS.findIndex((m) => m.startsWith(w)) + 1; };
/** "3", "3rd", "3.": a day of the month, else 0. */
const dayNumber = (w: string) => { const d = digits(w.replace(/(st|nd|rd|th|\.)$/, ''), 2) ?? 0; return d <= 31 ? d : 0; };
const year = (w: string) => { const y = digits(w, 4); return y !== null && y >= 2000 && y < 2200 ? y : null; };

/** A day that exists, as a key. */
function dateKey(y: number, m: number, d: number): string | null {
  const x = new Date(y, m - 1, d);
  return m >= 1 && m <= 12 && d >= 1 && x.getMonth() === m - 1 && x.getDate() === d ? keyOf(x) : null;
}
/** A day of a month, this year or else the next. */
function comingDate(today: string, m: number, d: number): string | null {
  const y = parseKey(today).getFullYear(), now = dateKey(y, m, d);
  return now !== null && now >= today ? now : dateKey(y + 1, m, d);
}
/** The first `day` (0 is Sunday) from `date` on. */
const coming = (date: string, day: number) => addKey(date, (day - parseKey(date).getDay() + 7) % 7);
/** Saturday, or today while the weekend is on. */
const weekend = (today: string) => (parseKey(today).getDay() === 0 ? today : coming(today, 6));
function plusMonths(date: string, n: number): string {
  const d = parseKey(date), y = d.getFullYear(), m = d.getMonth() + n;
  return keyOf(new Date(y, m, Math.min(d.getDate(), new Date(y, m + 1, 0).getDate())));
}

/** "2026-12-24", "24.12.", "24.12.2026", "12/24", "24/12/26". */
function numericDate(word: string, today: string, dayFirst: boolean): string | null {
  // "24/7" is always on, not July 24.
  if (word === '24/7') return null;
  const iso = word.split('-');
  if (iso.length === 3) {
    const y = year(iso[0]), m = digits(iso[1], 2), d = digits(iso[2], 2);
    return y === null || m === null || d === null ? null : dateKey(y, m, d);
  }
  const slashed = word.includes('/'), parts = word.split(slashed ? '/' : '.');
  let y: number | null = null;
  if (parts.length === 3 && (parts[2] !== '' || slashed)) {
    const two = parts[2].length === 2 ? digits(parts[2], 2) : null;
    y = parts[2].length === 4 ? year(parts[2]) : two === null ? null : 2000 + two;
    if (y === null) return null;
  } else if (parts.length !== (slashed ? 2 : 3)) return null;
  const a = digits(parts[0], 2), b = digits(parts[1], 2);
  if (a === null || b === null) return null;
  // Dots are day first everywhere; a number over 12 can only be the day.
  const [d, m] = !slashed || a > 12 || (b <= 12 && dayFirst) ? [a, b] : [b, a];
  return y === null ? comingDate(today, m, d) : dateKey(y, m, d);
}

interface Clock { hour: number; minute: number; pm: boolean | null; colon: boolean }

/** `9`, `9am`, `9:30`, `21.15`, `noon`. */
function clock(word: string): Clock | null {
  if (word === 'noon' || word === 'midday') return { hour: 12, minute: 0, pm: true, colon: false };
  if (word === 'midnight') return { hour: 12, minute: 0, pm: false, colon: false };
  const m = word.match(/^([0-9]{1,2})(?:[:.]([0-9]{2}))?(am|pm)?$/);
  if (!m) return null;
  const hour = Number(m[1]), minute = Number(m[2] ?? 0), pm = m[3] ? m[3] === 'pm' : null;
  const fits = pm !== null ? hour >= 1 && hour <= 12 : hour < 24 || (hour === 24 && minute === 0);
  return fits && minute < 60 ? { hour, minute, pm, colon: m[2] !== undefined } : null;
}
/** Reads as a time on its own, not as a plain number. */
const explicit = (c: Clock) => c.pm !== null || c.colon;
/** Minutes from midnight, with `pm` for a time that does not say. */
function minutesOf(c: Clock, pm: boolean | null): number {
  const half = c.pm ?? (c.hour >= 1 && c.hour <= 12 ? pm : null);
  return (half === null ? c.hour : (c.hour % 12) + (half ? 12 : 0)) * 60 + c.minute;
}
/** Start and end of "9-10am", "11am-1", "22:00-1:00"; past midnight it ends at midnight. */
function range(from: Clock | null, to: Clock | null, known: boolean): [number, number] | null {
  if (!from || !to || !(known || explicit(from) || explicit(to))) return null;
  let start = minutesOf(from, to.pm), end = minutesOf(to, from.pm);
  if (start >= end) {
    // 11-1pm is from 11 in the morning; 11:30-1:00 is until 1 in the afternoon.
    if (from.pm === null && to.pm !== null && start >= NOON) start -= NOON;
    else if (to.pm === null && end <= NOON && end + NOON > start) end += NOON;
  }
  return start < DAY ? [start, end <= start ? DAY : end] : null;
}

/** A length such as `1h`, `90m`, `1h30`, `1.5h`, `45min`, `2hours`. */
function length(word: string): number | null {
  let n = 0;
  const min = word.match(/^([0-9]{1,4})(?:m|min|mins|minute|minutes)$/), part = word.match(/^([0-9]{1,2})[.,]([0-9]{1,2})(?:hours|hour|hrs|hr|h)$/);
  const hours = word.match(/^([0-9]{1,2})(?:hours|hour|hrs|hr|h)(?:([0-9]{1,2})(?:min|m)?)?$/);
  if (min) n = Number(min[1]);
  else if (part) n = Number(part[1]) * 60 + Math.floor((Number(part[2].padEnd(2, '0')) * 60) / 100);
  else if (hours && Number(hours[2] ?? 0) < 60) n = Number(hours[1]) * 60 + Number(hours[2] ?? 0);
  return n > 0 ? Math.min(n, DAY) : null;
}

interface Token { text: string; words: string[]; title: boolean }
interface Repeat { freq: string; interval: number; days: number[] }

function tokens(words: string[]): Token[] {
  const lower = words.map((w) => w.toLowerCase().replace(/[,;]+$/, '')), out: Token[] = [];
  for (let i = 0; i < words.length; i++) {
    const unit = /^[0-9][0-9:.]*$/.test(lower[i]) && JOINED.includes(lower[i + 1] ?? '') ? lower[i + 1].replaceAll('.', '') : '';
    out.push({ text: lower[i] + unit, words: unit ? [words[i], words[i + 1]] : [words[i]], title: true });
    if (unit) i++;
  }
  return out;
}

function rule(r: Repeat, first: string): string {
  const d = parseKey(first);
  let out = `FREQ=${r.freq}${r.interval > 1 ? `;INTERVAL=${r.interval}` : ''}`;
  if (r.freq === 'WEEKLY') out += `;BYDAY=${(r.days.length ? r.days : [d.getDay()]).map((x) => CODES[x]).join(',')}`;
  if (r.freq === 'MONTHLY') out += `;BYMONTHDAY=${d.getDate()}`;
  return out;
}

/** Whether 3/4 is April 3, for the Date format setting and the language showing (`DateOrder` in timestack-core). */
export const dayFirst = (dateFmt: string | undefined, lang: string) => dateFmt === 'eu' || (dateFmt !== 'iso' && !/^(en|ja|ko|zh)/.test(lang));

/** Reads quick add words. `dayFirst`: 3/4 is April 3 rather than March 4. */
export function parseQuick(text: string, today: string, defaultMinutes: number, dayFirst = false): QuickAdd {
  const list = tokens(text.split(/\s+/).filter(Boolean));
  const word = (i: number) => list[i]?.text ?? '';
  let date: string | null = null, start: number | null = null, part: number | null = null, minutes: number | null = null;
  let space: string | null = null, repeat: Repeat | null = null, allDay = false, task = false;
  /** Takes the word before out of the title when it only leads to what follows. */
  const drop = (i: number, leads: string[]) => { if (i > 0 && leads.includes(word(i - 1))) list[i - 1].title = false; };

  // Each reads what starts at a word and returns how many it took, 0 for none.
  const mark = (i: number): number => {
    const w = word(i);
    if (w.startsWith('#') && w.length > 1) { space = w.slice(1); return 1; }
    if (w === 'todo' || w === 'task') { task = true; return 1; }
    if (w === 'all-day') { allDay = true; return 1; }
    if (w === 'all' && word(i + 1) === 'day') { allDay = true; return 2; }
    return 0;
  };
  const repeats = (i: number): number => {
    if (word(i) !== 'every' && word(i) !== 'each') return 0;
    let at = i + 1;
    const n = word(at) === 'other' ? 2 : (digits(word(at), 2) ?? 1), interval = n >= 2 ? n : 1;
    if (interval > 1) at++;
    const unit = ['day', 'week', 'month', 'year'].findIndex((u) => word(at) === u || word(at) === `${u}s`);
    let days: number[] = [];
    if (unit < 0 && interval === 1 && /^weekdays?$/.test(word(at))) days = [1, 2, 3, 4, 5];
    else if (unit < 0) {
      if (weekday(word(at)) < 0) return 0;
      days.push(weekday(word(at)));
      for (;;) {
        const skip = ['and', '&', '+'].includes(word(at + 1)) ? 1 : 0, day = weekday(word(at + 1 + skip));
        if (day < 0) break;
        if (!days.includes(day)) days.push(day);
        at += skip + 1;
      }
      days.sort((a, b) => ((a + 6) % 7) - ((b + 6) % 7));
    }
    repeat = { freq: unit < 0 ? 'WEEKLY' : ['DAILY', 'WEEKLY', 'MONTHLY', 'YEARLY'][unit], interval, days };
    return at + 1 - i;
  };
  const written = (i: number): [string, number] | null => {
    const a = word(i), b = word(i + 1);
    const [m, d] = month(a) && dayNumber(b) ? [month(a), dayNumber(b)] : month(b) && dayNumber(a) ? [month(b), dayNumber(a)] : [0, 0];
    if (m) {
      const y = year(word(i + 2)), key = y === null ? comingDate(today, m, d) : dateKey(y, m, d);
      return key === null ? null : [key, y === null ? 2 : 3];
    }
    const key = numericDate(a, today, dayFirst);
    return key === null ? null : [key, 1];
  };
  const dated = (i: number): [string, number] | null => {
    const w = bare(word(i)), next = word(i + 1), day = weekday(next);
    if (w === 'today') return [today, 1];
    if (w === 'tonight') { part = 19 * 60; return [today, 1]; }
    if (['tomorrow', 'tmr', 'tmrw'].includes(w)) return [addKey(today, 1), 1];
    if (w === 'weekend') return [weekend(today), 1];
    if (w === 'this') {
      if (next === 'weekend') return [weekend(today), 2];
      if (PARTS.has(next)) { part = PARTS.get(next)!; return [today, 2]; }
      return day < 0 ? null : [coming(today, day), 2];
    }
    if (w === 'next') {
      if (next === 'week') return [coming(addKey(today, 1), 1), 2];
      if (next === 'month') return [plusMonths(`${today.slice(0, 7)}-01`, 1), 2];
      if (next === 'weekend') return [addKey(weekend(today), 7), 2];
      return day < 0 ? null : [addKey(coming(today, day), 7), 2];
    }
    if (w === 'in') {
      const n = COUNTS.get(next) ?? digits(next, 3), unit = word(i + 2).replace(/s$/, '');
      if (n === null) return null;
      if (unit === 'day' || unit === 'week') return [addKey(today, unit === 'day' ? n : n * 7), 3];
      return unit === 'month' ? [plusMonths(today, n), 3] : null;
    }
    return weekday(w) < 0 ? written(i) : [coming(today, weekday(w)), 1];
  };
  const day = (i: number): number => {
    const found = dated(i);
    if (!found) return 0;
    const [key, used] = found;
    date = key;
    drop(i, ['on', 'by', 'from', 'starting']);
    // "tomorrow morning"; elsewhere these words are part of the title.
    if (!PARTS.has(word(i + used))) return used;
    part = PARTS.get(word(i + used))!;
    return used + 1;
  };
  const time = (i: number): number => {
    const led = i > 0 ? word(i - 1) : '', known = led === 'at' || led === 'from', w = word(i);
    let span: [number, number] | null, used = 1;
    const dash = w.search(DASH);
    if (dash >= 0) span = range(clock(w.slice(0, dash)), clock(w.slice(dash + 1)), known);
    else {
      const from = clock(w);
      if (!from) return 0;
      span = ['to', 'until', 'till', '-', '–', '—'].includes(word(i + 1)) ? range(from, clock(word(i + 2)), known) : null;
      used = 3;
      if (!span) {
        if ((!explicit(from) && led !== 'at') || minutesOf(from, null) >= DAY) return 0;
        start = minutesOf(from, null);
        drop(i, ['at', 'from', 'by']);
        return 1;
      }
    }
    if (!span) return 0;
    start = span[0]; minutes = span[1] - span[0];
    drop(i, ['at', 'from']);
    return used;
  };
  const lasts = (i: number): number => {
    // "in 20 minutes" is not a length.
    const n = i > 0 && ['in', 'every', 'each'].includes(word(i - 1)) ? null : length(word(i));
    if (n === null) return 0;
    minutes = n;
    drop(i, ['for']);
    return 1;
  };

  for (let i = 0; i < list.length;) {
    const used = mark(i) || repeats(i) || day(i) || time(i) || lasts(i);
    for (const t of list.slice(i, i + used)) t.title = false;
    i += used || 1;
  }
  // "standup 9:30 daily" repeats; "daily standup 9:30" and "write weekly report" keep the word.
  const last = list.filter((t) => t.title);
  if (!repeat && last.length > 1) {
    const t = last[last.length - 1];
    const freq = ({ daily: 'DAILY', weekly: 'WEEKLY', biweekly: 'WEEKLY', fortnightly: 'WEEKLY', monthly: 'MONTHLY', yearly: 'YEARLY', annually: 'YEARLY' } as Record<string, string>)[t.text];
    if (freq) { t.title = false; repeat = { freq, interval: ['biweekly', 'fortnightly'].includes(t.text) ? 2 : 1, days: [] }; }
  }
  let first: string = date ?? today;
  // The closures above set it, which the type checker does not follow.
  const r = repeat as Repeat | null;
  // The first of its days, from the day given on.
  if (r?.days.length) first = r.days.map((d) => coming(first, d)).sort()[0];
  return {
    title: list.filter((t) => t.title).flatMap((t) => t.words).join(' ').replace(/[,;]+$/, ''),
    date: first,
    start: allDay ? null : (start ?? part),
    minutes: allDay ? 0 : (minutes ?? defaultMinutes),
    space,
    task,
    repeat: r ? rule(r, first) : null,
  };
}
