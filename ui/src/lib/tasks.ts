// The open tasks by when they are due, for the Tasks page.
// Feature doc: docs/features/21-tasks.md
import { addKey } from './time';
import { ruleDays } from './recur';
import type { Item } from './types';

export type When = 'overdue' | 'today' | 'tomorrow' | 'week' | 'later';
export const WHENS: When[] = ['overdue', 'today', 'tomorrow', 'week', 'later'];

/** A task TimeStack keeps for something else, not one of the person's. */
export const heldBy = (it: Item) => it.notes === 'Held by TimeStack';

/** The next time of a repeating task that is not done, from `today` on and within a year. */
export function nextTime(it: Item, today: string): Item | null {
  if (!it.repeat) return it;
  const day = ruleDays(it.repeat, it.date, it.date > today ? it.date : today, addKey(today, 366), [...it.skip, ...(it.doneOn ?? [])], 1)[0];
  return day ? { ...it, id: `${it.id}@${day}`, series: it.id, date: day, endDate: null, doneOn: [] } : null;
}

export function whenDue(it: Item, today: string): When {
  if ((it.endDate ?? it.date) < today) return 'overdue';
  if (it.date <= today) return 'today';
  if (it.date === addKey(today, 1)) return 'tomorrow';
  return it.date <= addKey(today, 7) ? 'week' : 'later';
}

/** The open tasks in their groups, each in order: day, those without a time first, then time and title. A repeating task is there once, on its next day. */
export function groupTasks(open: Item[], today: string): Record<When, Item[]> {
  const out: Record<When, Item[]> = { overdue: [], today: [], tomorrow: [], week: [], later: [] };
  for (const task of open) {
    const it = task.done || heldBy(task) ? null : nextTime(task, today);
    if (it) out[whenDue(it, today)].push(it);
  }
  const order = (a: Item, b: Item) => a.date.localeCompare(b.date) || (a.start ?? -1) - (b.start ?? -1) || a.title.localeCompare(b.title);
  for (const w of WHENS) out[w].sort(w === 'overdue' ? (a, b) => b.date.localeCompare(a.date) || a.title.localeCompare(b.title) : order);
  return out;
}
