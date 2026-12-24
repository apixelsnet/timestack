// Free time, stacks and load: the same rules as timestack-core/src/day.rs.
// Feature doc: docs/features/08-calendar-views.md

import { tr } from './lang';
export interface Span { from: number; to: number }

export function freeGaps(busy: Span[], from: number, to: number, minLen: number): Span[] {
  const list = busy.filter((b) => b.to > from && b.from < to).sort((a, b) => a.from - b.from);
  const gaps: Span[] = [];
  let cur = from;
  for (const b of list) {
    if (b.from > cur) gaps.push({ from: cur, to: Math.min(b.from, to) });
    cur = Math.max(cur, b.to);
  }
  if (cur < to) gaps.push({ from: cur, to });
  return gaps.filter((g) => g.to - g.from >= minLen);
}

export interface Placed<T> { x: T; lane: number; lanes: number }

/** Groups overlapping spans into stacks; each stack is a list with lanes. */
export function stacks<T>(list: T[], span: (x: T) => Span): Placed<T>[][] {
  const sorted = [...list].sort((a, b) => span(a).from - span(b).from || span(b).to - span(a).to);
  const out: Placed<T>[][] = [];
  let cur: Placed<T>[] = [];
  let end = -1;
  let laneEnds: number[] = [];
  const close = () => { for (const p of cur) p.lanes = laneEnds.length; if (cur.length) out.push(cur); cur = []; laneEnds = []; };
  for (const x of sorted) {
    const s = span(x);
    if (cur.length && s.from >= end) close();
    let lane = laneEnds.findIndex((e) => e <= s.from);
    if (lane < 0) { lane = laneEnds.length; laneEnds.push(s.to); } else laneEnds[lane] = s.to;
    cur.push({ x, lane, lanes: 1 });
    end = cur.length === 1 ? s.to : Math.max(end, s.to);
  }
  close();
  return out;
}

export interface Bar<T> { x: T; /** The first and last of the days it covers. */ from: number; to: number; lane: number; /** It goes on before or after these days. */ before: boolean; after: boolean }

/** What takes several days, as bars over a row of days: each in the first lane that is free on all of them. */
export function weekBars<T>(days: string[], list: T[], span: (x: T) => { first: string; last: string }): Bar<T>[] {
  const end = days.length - 1, taken: number[][] = [], out: Bar<T>[] = [];
  const inside = list.map((x) => ({ x, ...span(x) })).filter((s) => s.last > s.first && s.first <= days[end] && s.last >= days[0])
    .sort((a, b) => a.first.localeCompare(b.first) || b.last.localeCompare(a.last));
  for (const s of inside) {
    const from = Math.max(0, days.indexOf(s.first)), at = days.indexOf(s.last), to = at < 0 ? end : at;
    let lane = taken.findIndex((until) => until.every((d) => d < from || d > to));
    if (lane < 0) { lane = taken.length; taken.push([]); }
    for (let d = from; d <= to; d++) taken[lane].push(d);
    out.push({ x: s.x, from, to, lane, before: s.first < days[0], after: s.last > days[end] });
  }
  return out;
}

export function loadWord(minutes: number): { word: string; p: number } {
  const word = minutes === 0 ? tr('Free') : minutes <= 180 ? tr('Light') : minutes <= 360 ? tr('Busy') : tr('Packed');
  return { word, p: Math.min(minutes / 540, 1) };
}
