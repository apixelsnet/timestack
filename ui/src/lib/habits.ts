// When to do a habit: free times on different days, spread over the week. Pure, so the
// tests can check it. Feature doc: docs/features/23-habits.md
import { freeGaps, type Span } from './day';
import { addKey, parseKey } from './time';
import { msg } from './lang';
import type { Habit, HabitPart, Item, Schedule } from './types';

/** The times of day a habit can be for. "Any time" leaves out the night. */
export const PARTS: Record<HabitPart, { name: string; from: number; to: number; best: number }> = {
  any: { name: msg('Any time'), from: 7 * 60, to: 22 * 60, best: 18.5 * 60 },
  morning: { name: msg('Morning (6:00 to 12:00)'), from: 6 * 60, to: 12 * 60, best: 8 * 60 },
  afternoon: { name: msg('Afternoon (12:00 to 18:00)'), from: 12 * 60, to: 18 * 60, best: 15 * 60 },
  evening: { name: msg('Evening (18:00 to 23:00)'), from: 18 * 60, to: 23 * 60, best: 18.5 * 60 },
};
/** Starts are on the half hour, and today's leave this many minutes to get ready. */
const STEP = 30;
/** Times of one day to choose from, at least two hours apart. */
const A_DAY = 3, APART = 120;

export interface Slot { date: string; start: number }
/** A free time, how much is already on that day (minutes), and how well it fits. */
export interface Option extends Slot { load: number; score: number }
export interface HabitIn {
  habit: Habit;
  today: string;
  /** Minutes after midnight. */
  now: number;
  /** The first day of this week. */
  week: string;
  /** Everything on the calendar from some weeks ago to the end of next week. */
  items: Item[];
  /** The time items take, with travel and the time kept after them. */
  busy: (items: Item[]) => Span[];
  spaceOf: (item: Item) => string | null;
  /** The hours of the habit's space. */
  hours: Schedule | null;
}
export interface HabitTimes {
  /** The first day of the week the times are in: this one, or the next when nothing is left to plan or no time is free in this one. */
  week: string;
  /** Sessions still to plan in that week. */
  need: number;
  /** The times that fit best, at most one a day; fewer than needed when fewer days have one. */
  pick: Slot[];
  /** Every time to choose from. */
  options: Option[];
}

const partOf = (h: Habit) => PARTS[h.part ?? 'any'] ?? PARTS.any;
const days = (a: string, b: string) => Math.abs(Math.round((parseKey(a).getTime() - parseKey(b).getTime()) / 86_400_000));

/** Whether an event is a session of a habit. Those planned before 1.1.0-beta.11 carry no habit: their name and space say so. */
export function isSession(h: Habit, it: Item, spaceOf: (item: Item) => string | null): boolean {
  if (it.kind !== 'event' || it.start === null) return false;
  if (it.habit) return it.habit === h.id;
  return it.title.trim().toLowerCase() === h.title.trim().toLowerCase() && spaceOf(it) === h.space;
}

/** The sessions that are still to come, soonest first. One that has passed and is not ticked was missed, and is to plan again. */
export function ahead(x: Pick<HabitIn, 'habit' | 'today' | 'now' | 'items' | 'spaceOf'>): Item[] {
  return x.items
    .filter((it) => isSession(x.habit, it, x.spaceOf) && (it.date > x.today || (it.date === x.today && (it.end ?? it.start ?? 0) > x.now)))
    .sort((a, b) => a.date.localeCompare(b.date) || (a.start ?? 0) - (b.start ?? 0));
}

/** A day of a habit to ask about: today's session that has ended, else yesterday, when it is not logged. */
export interface Ask {
  date: string;
  /** The session of that day, or null for an every-day habit without one. */
  item: Item | null;
  /** What it is remembered by once skipped. */
  key: string;
}

/**
 * What to ask about a habit on Today: a session of today that has ended, else yesterday when it had a
 * session or the habit is every day, so a day is not lost to a forgotten tick. Nothing for a day that is
 * logged or skipped, or for yesterday of a habit with nothing logged before it (a new one).
 */
export function toAsk(x: Pick<HabitIn, 'habit' | 'today' | 'now' | 'items' | 'spaceOf'>, skipped: (key: string) => boolean): Ask | null {
  const h = x.habit, yesterday = addKey(x.today, -1);
  const of = (date: string) => x.items.filter((it) => it.date === date && isSession(h, it, x.spaceOf))
    .sort((a, b) => (a.start ?? 0) - (b.start ?? 0));
  const ask = (date: string, item: Item | null): Ask | null => {
    const key = `${h.id}@${date}`;
    return h.done.includes(date) || skipped(key) ? null : { date, item, key };
  };
  const ended = of(x.today).filter((it) => (it.end ?? it.start ?? 0) <= x.now);
  if (ended.length) {
    const now = ask(x.today, ended[ended.length - 1]);
    if (now) return now;
  }
  if (!h.done.some((d) => d < yesterday)) return null;
  const before = of(yesterday);
  if (before.length) return ask(yesterday, before[0]);
  return h.perWeek >= 7 ? ask(yesterday, null) : null;
}

/** Sessions still to plan in a week. Several on one day, done or planned, are one. */
export function needIn(h: Habit, planned: Item[], week: string): number {
  const end = addKey(week, 7);
  const on = new Set([...h.done, ...planned.map((it) => it.date)].filter((d) => d >= week && d < end));
  return Math.max(0, Math.min(h.perWeek, 7) - on.size);
}

/** When sessions that were done usually started; null before there are two. */
function usualStart(x: HabitIn): number | null {
  const done = new Set(x.habit.done);
  const starts = x.items.filter((it) => it.date < x.today && done.has(it.date) && isSession(x.habit, it, x.spaceOf))
    .sort((a, b) => b.date.localeCompare(a.date)).slice(0, 10).map((it) => it.start ?? 0).sort((a, b) => a - b);
  return starts.length < 2 ? null : starts[Math.floor(starts.length / 2)];
}

/** The free times of a day, best first. */
function timesOn(x: HabitIn, date: string, usual: number | null): Option[] {
  const onDay = x.items.filter((it) => it.date <= date && (it.endDate ?? it.date) >= date);
  if (onDay.some((it) => it.start === null && it.kind === 'event' && it.icon === 'travel')) return [];
  const busy = x.busy(onDay.filter((it) => it.date === date && it.start !== null && !(it.kind === 'task' && it.done)));
  const load = busy.reduce((n, b) => n + b.to - b.from, 0);
  const weekday = parseKey(date).getDay(), weekend = weekday === 0 || weekday === 6;
  const len = x.habit.minutes, part = partOf(x.habit), any = part === PARTS.any;
  const best = usual !== null && usual >= part.from && usual + len <= part.to ? usual : any && weekend ? 10 * 60 : part.best;
  const recent = x.habit.done.filter((d) => d < x.today && days(d, x.today) <= 56);
  const habitual = recent.length ? recent.filter((d) => parseKey(d).getDay() === weekday).length / recent.length : 0;
  const earliest = date === x.today ? Math.ceil((x.now + STEP) / STEP) * STEP : 0;

  const find = (from: number, to: number, cost: number) => {
    const out: Option[] = [];
    if (Math.max(from, earliest) >= to) return out;
    for (const gap of freeGaps(busy, Math.max(from, earliest), to, len)) {
      for (let start = Math.ceil(gap.from / STEP) * STEP; start + len <= gap.to; start += STEP) {
        // Straight before or after something else leaves no time to get there or to change.
        const tight = busy.some((b) => (b.to <= start && start - b.to < 30) || (b.from >= start + len && b.from - start - len < 30));
        out.push({ date, start, load, score: 4 * habitual - cost - (2 * Math.abs(start - best)) / 60 - load / 120 - (tight ? 3 : 0) });
      }
    }
    return out.sort((a, b) => b.score - a.score || a.start - b.start);
  };
  // First in the hours of its space; then in its time of day; then, rather than not at all, at another time.
  const open = x.hours ? x.hours[weekday] : { from: 0, to: 1440 };
  const inHours = open ? find(Math.max(part.from, open.from), Math.min(part.to, open.to), 0) : [];
  if (inHours.length) return inHours;
  const inPart = find(part.from, part.to, 8);
  return inPart.length || any ? inPart : find(PARTS.any.from, PARTS.any.to, 20);
}

/** Every way to choose `n` of a list, in its order. */
function choices<T>(list: T[], n: number): T[][] {
  if (n === 0) return [[]];
  return list.flatMap((first, i) => choices(list.slice(i + 1), n - 1).map((rest) => [first, ...rest]));
}

/** Free times for the sessions still to plan this week, else next week. Null when there are none. */
export function habitTimes(x: HabitIn): HabitTimes | null {
  const h = x.habit, planned = ahead(x), usual = usualStart(x);
  const taken = [...new Set([...h.done, ...planned.map((it) => it.date)])];
  for (const week of [x.week, addKey(x.week, 7)]) {
    const need = needIn(h, planned, week);
    if (!need) continue;
    const free = Array.from({ length: 7 }, (_, i) => addKey(week, i))
      .filter((d) => d >= x.today && !taken.includes(d))
      .map((d) => timesOn(x, d, usual)).filter((list) => list.length);
    if (!free.length) continue;

    // At most 35 ways to choose the days, so each is tried: good times, as far from the
    // other sessions as their number a week allows.
    const apart = Math.max(1, 7 / h.perWeek);
    const worth = (some: Option[]) => some.reduce((sum, o) => {
      const others = [...taken, ...some.filter((s) => s !== o).map((s) => s.date)];
      return sum + o.score + 6 * Math.min(apart, ...others.map((d) => days(d, o.date)));
    }, 0);
    let pick: Option[] = [], most = -Infinity;
    for (const some of choices(free.map((list) => list[0]), Math.min(need, free.length))) {
      const n = worth(some);
      if (n > most) [pick, most] = [some, n];
    }
    const options = free.flatMap((list) => {
      const some: Option[] = [];
      for (const o of list) if (some.length < A_DAY && some.every((s) => Math.abs(s.start - o.start) >= APART)) some.push(o);
      return some.sort((a, b) => a.start - b.start);
    });
    return { week, need, pick: pick.map(({ date, start }) => ({ date, start })), options };
  }
  return null;
}
