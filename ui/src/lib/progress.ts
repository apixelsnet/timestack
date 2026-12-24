// Progress: forgiving streaks, personal records, milestones and the
// mosaic. Pure, so every number can be checked against the data it
// comes from.
// Feature doc: docs/features/37-progress.md
import type { DoneTask, FocusRun, FocusSession, Habit } from './types';
import { addKey, keyOf, parseKey, startOfWeek } from './time';
import { msg, tr, trn } from './lang';

export interface Streak {
  /** The run that is still going (today not done yet does not end it). */
  current: number;
  /** The longest run ever. */
  best: number;
  /** The day the longest run reached its length. */
  bestAt: string;
  /** The first day each length in `marks` was reached. */
  reached: Record<number, string>;
}

const empty = (): Streak => ({ current: 0, best: 0, bestAt: '', reached: {} });

/**
 * Days in a row. Up to `rest` missed days each calendar month keep the run
 * going without counting toward it; today not done yet never ends it.
 */
export function dailyStreak(days: Iterable<string>, today: string, rest: number, marks: number[] = []): Streak {
  const set = new Set([...days].filter((d) => d <= today));
  const out = empty();
  if (!set.size) return out;
  const used: Record<string, number> = {};
  let run = 0;
  for (let k = [...set].sort()[0]; k <= today; k = addKey(k, 1)) {
    const month = k.slice(0, 7);
    if (set.has(k)) {
      run++;
      if (run > out.best) { out.best = run; out.bestAt = k; }
      for (const m of marks) if (run >= m && !(m in out.reached)) out.reached[m] = k;
    } else if (k === today) {
      // Today is not over yet.
    } else if (run > 0 && (used[month] ?? 0) < rest) {
      used[month] = (used[month] ?? 0) + 1;
    } else run = 0;
  }
  out.current = run;
  return out;
}

/** The first day of the week that holds `k`. */
export const weekOf = (k: string, weekStart: number) => keyOf(startOfWeek(parseKey(k), weekStart));

/**
 * Weeks in a row with at least `per` days done. With `rest` on, one missed
 * week in any four keeps the run going without counting toward it; the
 * current week counts once met and never ends the run.
 */
export function weeklyStreak(days: Iterable<string>, per: number, today: string, weekStart: number, rest: boolean, marks: number[] = []): Streak {
  const counts = new Map<string, number>();
  for (const d of days) if (d <= today) { const w = weekOf(d, weekStart); counts.set(w, (counts.get(w) ?? 0) + 1); }
  const out = empty();
  if (!counts.size) return out;
  const thisWeek = weekOf(today, weekStart);
  const lastDay = (w: string) => { const e = addKey(w, 6); return e < today ? e : today; };
  let run = 0, lastRest = -4, i = 0;
  for (let w = [...counts.keys()].sort()[0]; w <= thisWeek; w = addKey(w, 7), i++) {
    if ((counts.get(w) ?? 0) >= per) {
      run++;
      if (run > out.best) { out.best = run; out.bestAt = lastDay(w); }
      for (const m of marks) if (run >= m && !(m in out.reached)) out.reached[m] = lastDay(w);
    } else if (w === thisWeek) {
      // This week is not over yet.
    } else if (rest && run > 0 && i - lastRest >= 4) {
      lastRest = i;
    } else run = 0;
  }
  out.current = run;
  return out;
}

/** A habit's streak: in days for an every-day habit, in weeks otherwise. */
export function habitStreak(h: Habit, today: string, weekStart: number, rest: number, marks: number[] = []): Streak {
  return h.perWeek >= 7 ? dailyStreak(h.done, today, rest, marks) : weeklyStreak(h.done, h.perWeek, today, weekStart, rest > 0, marks);
}

/** The seconds left of a focus timer at `now` (Unix ms): by the clock, so a slowed or closed window does not stretch it. */
export const runLeft = (r: FocusRun, now: number) => r.pausedLeft ?? Math.min(r.total, Math.max(0, Math.ceil((r.endsAt - now) / 1000)));
/** Focus minutes per day, from the sessions. */
export function focusByDay(sessions: FocusSession[]): Record<string, number> {
  const out: Record<string, number> = {};
  for (const s of sessions) out[s.date] = (out[s.date] ?? 0) + s.minutes;
  return out;
}

export interface ProgressIn {
  sessions: FocusSession[];
  tasks: DoneTask[];
  habits: Habit[];
  /** The space a done task counts toward. */
  taskSpace: (t: DoneTask) => string;
  today: string;
  weekStart: number;
  /** Rest days a month; 0 keeps streaks strict. */
  rest: number;
}

export type Unit = 'min' | 'days' | 'weeks' | 'tasks' | 'hours' | 'sessions';
export interface RecordRow { id: string; name: string; value: number; unit: Unit; /** The day it was set, or the first day of its week. */ when: string; week: boolean }

function top(counts: Record<string, number>): [string, number] {
  let best: [string, number] = ['', 0];
  for (const [k, v] of Object.entries(counts)) if (v > best[1] || (v === best[1] && k < best[0])) best = [k, v];
  return best;
}
function byWeek(perDay: Record<string, number>, weekStart: number): Record<string, number> {
  const out: Record<string, number> = {};
  for (const [k, v] of Object.entries(perDay)) { const w = weekOf(k, weekStart); out[w] = (out[w] ?? 0) + v; }
  return out;
}

/** Personal bests: only ever against your own past. */
export function records(x: ProgressIn): RecordRow[] {
  const focus = focusByDay(x.sessions.filter((s) => s.date <= x.today));
  const tasks: Record<string, number> = {};
  for (const t of x.tasks) if (t.date <= x.today) tasks[t.date] = (tasks[t.date] ?? 0) + 1;
  const longest = x.sessions.filter((s) => s.date <= x.today).reduce<FocusSession | null>((a, s) => (!a || s.minutes > a.minutes ? s : a), null);
  const fStreak = dailyStreak(Object.keys(focus).filter((k) => focus[k] > 0), x.today, x.rest);
  const [fDay, fDayV] = top(focus), [fWeek, fWeekV] = top(byWeek(focus, x.weekStart));
  const [tDay, tDayV] = top(tasks), [tWeek, tWeekV] = top(byWeek(tasks, x.weekStart));
  const rows: RecordRow[] = [
    { id: 'focus-day', name: tr('Most focus in a day'), value: fDayV, unit: 'min', when: fDay, week: false },
    { id: 'focus-week', name: tr('Most focus in a week'), value: fWeekV, unit: 'min', when: fWeek, week: true },
    { id: 'focus-session', name: tr('Longest focus session'), value: longest?.minutes ?? 0, unit: 'min', when: longest?.date ?? '', week: false },
    { id: 'focus-streak', name: tr('Longest focus streak'), value: fStreak.best, unit: 'days', when: fStreak.bestAt, week: false },
    { id: 'tasks-day', name: tr('Most tasks done in a day'), value: tDayV, unit: 'tasks', when: tDay, week: false },
    { id: 'tasks-week', name: tr('Most tasks done in a week'), value: tWeekV, unit: 'tasks', when: tWeek, week: true },
  ];
  for (const h of x.habits) {
    const s = habitStreak(h, x.today, x.weekStart, x.rest);
    rows.push({ id: `habit:${h.id}`, name: tr('Longest {habit} streak', { habit: h.title }), value: s.best, unit: h.perWeek >= 7 ? 'days' : 'weeks', when: s.bestAt, week: false });
  }
  return rows.filter((r) => r.value > 0);
}

export interface Milestone { id: string; group: Group; name: string; goal: number; have: number; unit: Unit; /** The day it was earned. */ earned: string | null }

export const GOALS = {
  'focus-hours': [1, 10, 25, 50, 100, 250, 500, 1000],
  'focus-sessions': [1, 10, 50, 100, 500],
  'focus-streak': [3, 7, 14, 30, 60, 100],
  tasks: [1, 10, 50, 100, 250, 500, 1000],
  'habit-weeks': [4, 12, 26, 52],
  'habit-days': [7, 30, 100, 365],
} as const;
export type Group = keyof typeof GOALS;
export const GROUP_NAME: Record<Group, string> = {
  'focus-hours': msg('Focus time'), 'focus-sessions': msg('Full focus sessions'), 'focus-streak': msg('Focus streak'),
  tasks: msg('Tasks done'), 'habit-weeks': msg('Weekly habits'), 'habit-days': msg('Every-day habits'),
};

function milestoneName(g: Group, n: number): string {
  switch (g) {
    case 'focus-hours': return n === 1 ? tr('First focus hour') : trn(n, '{n} focus hour', '{n} focus hours');
    case 'focus-sessions': return n === 1 ? tr('First full focus session') : trn(n, '{n} full focus session', '{n} full focus sessions');
    case 'focus-streak': return trn(n, '{n}-day focus streak', '{n}-day focus streak');
    case 'tasks': return n === 1 ? tr('First task done') : trn(n, '{n} task done', '{n} tasks done');
    case 'habit-weeks': return trn(n, '{n}-week habit streak', '{n}-week habit streak');
    case 'habit-days': return trn(n, '{n}-day habit streak', '{n}-day habit streak');
  }
}

/** The first day a running total of dated amounts reaches each goal. */
function firstReach(entries: [string, number][], goals: readonly number[]): Record<number, string> {
  const out: Record<number, string> = {};
  let sum = 0;
  for (const [k, v] of entries.sort((a, b) => a[0].localeCompare(b[0]))) {
    sum += v;
    for (const g of goals) if (sum >= g - 1e-9 && !(g in out)) out[g] = k;
  }
  return out;
}

/** Every milestone, earned or not, worked out from history. */
export function milestones(x: ProgressIn): Milestone[] {
  const past = x.sessions.filter((s) => s.date <= x.today);
  const focusMin = past.reduce((a, s) => a + s.minutes, 0);
  const full = past.filter((s) => s.finished);
  const doneTasks = x.tasks.filter((t) => t.date <= x.today);
  const focus = focusByDay(past);
  const fs = dailyStreak(Object.keys(focus).filter((k) => focus[k] > 0), x.today, x.rest, [...GOALS['focus-streak']]);
  const habitGroup = (daily: boolean, goals: readonly number[]) => {
    let best = 0;
    const reached: Record<number, string> = {};
    for (const h of x.habits.filter((h) => (h.perWeek >= 7) === daily)) {
      const s = habitStreak(h, x.today, x.weekStart, x.rest, [...goals]);
      best = Math.max(best, s.best);
      for (const [g, k] of Object.entries(s.reached)) if (!reached[Number(g)] || k < reached[Number(g)]) reached[Number(g)] = k;
    }
    return { best, reached };
  };
  const hw = habitGroup(false, GOALS['habit-weeks']), hd = habitGroup(true, GOALS['habit-days']);
  const groups: [Group, number, Unit, Record<number, string>][] = [
    ['focus-hours', focusMin / 60, 'hours', firstReach(past.map((s) => [s.date, s.minutes / 60]), GOALS['focus-hours'])],
    ['focus-sessions', full.length, 'sessions', firstReach(full.map((s) => [s.date, 1]), GOALS['focus-sessions'])],
    ['focus-streak', fs.best, 'days', fs.reached],
    ['tasks', doneTasks.length, 'tasks', firstReach(doneTasks.map((t) => [t.date, 1]), GOALS.tasks)],
    ['habit-weeks', hw.best, 'weeks', hw.reached],
    ['habit-days', hd.best, 'days', hd.reached],
  ];
  return groups.flatMap(([g, have, unit, reached]) => GOALS[g].map((goal) => ({ id: `${g}-${goal}`, group: g, name: milestoneName(g, goal), goal, have, unit, earned: reached[goal] ?? null })));
}

export type TileKind = 'focus' | 'task' | 'habit';
export interface Tile { space: string; kind: TileKind }

/** What each day added up to: a tile per started 25 minutes of focus, per done task and per habit logged. */
export function tilesByDay(x: Pick<ProgressIn, 'sessions' | 'tasks' | 'habits' | 'taskSpace'>): Map<string, Tile[]> {
  const out = new Map<string, Tile[]>();
  const add = (k: string, t: Tile) => { const l = out.get(k); if (l) l.push(t); else out.set(k, [t]); };
  for (const s of x.sessions) for (let i = 0; i < Math.ceil(s.minutes / 25); i++) add(s.date, { space: s.space ?? '', kind: 'focus' });
  for (const t of x.tasks) add(t.date, { space: x.taskSpace(t), kind: 'task' });
  for (const h of x.habits) for (const d of h.done) add(d, { space: h.space, kind: 'habit' });
  return out;
}

/** The space with the most tiles on a day; on a tie, the one that came first. */
export function daySpace(tiles: Tile[]): string {
  const n = new Map<string, number>();
  for (const t of tiles) n.set(t.space, (n.get(t.space) ?? 0) + 1);
  let best = '', most = 0;
  for (const [s, c] of n) if (c > most) { best = s; most = c; }
  return best;
}
