// Insights for one week: hours per space (planned and done),
// focus time and streak, meeting load, tasks and habits. Pure, so the
// numbers can be checked against the items they come from.
// Feature doc: docs/features/27-insights.md
import type { Habit, Item, Space } from './types';
import { addKey } from './time';
import { dailyStreak } from './progress';

/** The note on busy holds TimeStack writes (never counted). */
export const HOLD_NOTE = 'Held by TimeStack';

export interface InsightsIn {
  items: Item[];
  spaces: Space[];
  habits: Habit[];
  /** Minutes of focus per day key. */
  focusLog: Record<string, number>;
  /** Tasks not done, of any day, for what is overdue; without them, those among `items`. */
  overdue?: Item[];
  spaceOf: (it: Item) => string;
  /** First day of the week (key). */
  weekStart: string;
  today: string;
  /** Minutes since midnight. */
  now: number;
  /** Rest days a month that keep the focus streak going (docs/features/37-progress.md). */
  rest?: number;
}

export interface SpaceHours { id: string; name: string; planned: number; done: number }
export interface WeekInsights {
  days: string[];
  spaces: SpaceHours[];
  /** Minutes of focus per day of the week, and their sum. */
  focusByDay: number[];
  focusTotal: number;
  /** Days in a row with focus, ending today (or yesterday). */
  focusStreak: number;
  /** Meetings: timed events with the meeting icon. */
  meetings: { count: number; minutes: number; byDay: number[]; busiest: { day: string; minutes: number } | null };
  tasks: { done: number; open: number; overdue: Item[] };
  habits: { id: string; title: string; done: number; perWeek: number }[];
}

const len = (it: Item) => Math.max(0, (it.end ?? 0) - (it.start ?? 0));

/** Whether an item counts as time spent: timed, not a task, not a busy hold. */
export const timed = (it: Item) => it.start !== null && it.kind !== 'task' && it.notes !== HOLD_NOTE;

/** Whether a timed item is a meeting. */
export const isMeeting = (it: Item) => timed(it) && it.kind === 'event' && it.icon === 'meet';

export function weekInsights(x: InsightsIn): WeekInsights {
  const days = Array.from({ length: 7 }, (_, i) => addKey(x.weekStart, i));
  const end = days[6];
  const inWeek = (k: string) => k >= x.weekStart && k <= end;
  const over = (it: Item) => it.date < x.today || (it.date === x.today && (it.end ?? 0) <= x.now);
  const week = x.items.filter((it) => inWeek(it.date) && timed(it));

  const spaces = x.spaces.map((s) => {
    const mine = week.filter((it) => x.spaceOf(it) === s.id);
    return {
      id: s.id, name: s.name,
      planned: mine.reduce((a, it) => a + len(it), 0),
      done: mine.filter(over).reduce((a, it) => a + len(it), 0),
    };
  });

  const focusByDay = days.map((d) => (d <= x.today ? x.focusLog[d] ?? 0 : 0));
  const focusStreak = dailyStreak(Object.keys(x.focusLog).filter((k) => x.focusLog[k] > 0), x.today, x.rest ?? 0).current;

  const meets = week.filter(isMeeting);
  const byDay = days.map((d) => meets.filter((it) => it.date === d).reduce((a, it) => a + len(it), 0));
  const top = Math.max(0, ...byDay);
  const tasks = x.items.filter((it) => it.kind === 'task');

  return {
    days,
    spaces,
    focusByDay,
    focusTotal: focusByDay.reduce((a, b) => a + b, 0),
    focusStreak,
    meetings: { count: meets.length, minutes: byDay.reduce((a, b) => a + b, 0), byDay, busiest: top ? { day: days[byDay.indexOf(top)], minutes: top } : null },
    tasks: {
      done: tasks.filter((it) => it.done && inWeek(it.date)).length,
      open: tasks.filter((it) => !it.done && inWeek(it.date)).length,
      overdue: x.overdue ?? tasks.filter((it) => !it.done && it.date < x.today).sort((a, b) => a.date.localeCompare(b.date)),
    },
    habits: x.habits.map((h) => ({ id: h.id, title: h.title, perWeek: h.perWeek, done: h.done.filter(inWeek).length })),
  };
}
