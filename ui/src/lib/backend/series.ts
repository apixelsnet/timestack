// Changes to some times of an item that repeats here, for the sample backend. The app does this in
// Rust, the same way (crates/timestack-core/src/recur.rs).
// Feature doc: docs/features/20-event-editing-and-quick-add.md
import { addKey, daysBetween } from '../time';
import { parseRule, ruleDays } from '../recur';
import type { Item, Scope } from '../types';

/** The item that repeats, with a change to its time on `day` made to every time. One left out is there again. */
export function changeAll(master: Item, day: string, change: Item): Item {
  const moved = daysBetween(day, change.date), shift = (d: string) => addKey(d, moved), date = shift(master.date);
  const doneOn = (master.doneOn ?? []).map(shift);
  const it: Item = { ...change, id: master.id, series: null, date, endDate: change.endDate ? addKey(date, daysBetween(change.date, change.endDate)) : null,
    skip: master.skip.filter((d) => d !== day).map(shift), doneOn, done: master.done, repeat: change.repeat ?? master.repeat };
  if (change.done === (master.done || doneOn.includes(change.date))) return it;
  return { ...it, done: false, doneOn: change.done ? [...doneOn, change.date].sort() : doneOn.filter((d) => d !== change.date) };
}

const endless = (rule: string) => rule.replace(/^RRULE:/, '').split(';').filter((p) => p && !/^(COUNT|UNTIL)=/i.test(p)).join(';');
const timesBefore = (m: Item, day: string) => ruleDays(m.repeat ?? '', m.date, m.date, addKey(day, -1), [], Infinity).length;

/** The item without its time on `day`, or without that one and the later ones; null when none is left. */
export function without(master: Item, day: string, scope: Scope): Item | null {
  if (scope === 'one') return { ...master, skip: [...new Set([...master.skip, day])], doneOn: (master.doneOn ?? []).filter((d) => d !== day) };
  if (scope === 'all' || !timesBefore(master, day)) return null;
  return { ...master, repeat: `${endless(master.repeat ?? '')};UNTIL=${addKey(day, -1).replaceAll('-', '')}`, skip: master.skip.filter((d) => d < day), doneOn: (master.doneOn ?? []).filter((d) => d < day) };
}

/** What is left of the item, and the item that the change makes. */
export function split(master: Item, day: string, change: Item, scope: Scope, id: string): { kept: Item | null; changed: Item } {
  const kept = without(master, day, scope);
  if (!kept) return { kept, changed: changeAll(master, day, change) };
  if (scope === 'one') return { kept, changed: { ...change, id, series: null, repeat: null, remote: null, skip: [], doneOn: [] } };
  const count = parseRule(master.repeat ?? '')?.count;
  const rest: Item = { ...master, id, date: day, skip: master.skip.filter((d) => d >= day), doneOn: (master.doneOn ?? []).filter((d) => d >= day),
    repeat: count ? `${endless(master.repeat ?? '')};COUNT=${Math.max(1, count - timesBefore(master, day))}` : master.repeat };
  return { kept, changed: changeAll(rest, day, { ...change, remote: null, repeat: change.repeat === master.repeat ? null : change.repeat }) };
}
