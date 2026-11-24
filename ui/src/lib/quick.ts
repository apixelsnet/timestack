// Quick add words, read the same way as timestack-core/src/quickadd.rs. The
// window asks Rust; the sample backend uses this copy.
// Feature doc: docs/features/20-event-editing-and-quick-add.md
import type { QuickAdd } from './types';
import { addKey, keyOf, parseKey } from './time';

const WD: [string, string][] = [['sun', 'sunday'], ['mon', 'monday'], ['tue', 'tuesday'], ['wed', 'wednesday'], ['thu', 'thursday'], ['fri', 'friday'], ['sat', 'saturday']];
const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];

const weekday = (w: string) => WD.findIndex(([s, f]) => w.startsWith(s) && f.startsWith(w));
const month = (w: string) => (w.length < 3 ? -1 : MONTHS.findIndex((m) => w.startsWith(m)));
const dayNum = (w?: string) => { if (!w) return null; const n = parseInt(w.replace(/[,.]$/, '').replace(/[a-z]+$/, ''), 10); return Number.isFinite(n) && /^\d/.test(w) ? n : null; };

function time(w: string, afterAt: boolean): number | null {
  if (w === 'noon' || w === 'midday') return 720;
  if (w === 'midnight') return 0;
  let pm: boolean | null = null, body = w;
  if (w.endsWith('am')) { pm = false; body = w.slice(0, -2); } else if (w.endsWith('pm')) { pm = true; body = w.slice(0, -2); }
  let h: number, m = 0;
  const parts = body.split(/[:.]/);
  if (parts.length === 2) { h = Number(parts[0]); m = Number(parts[1]); }
  else if (pm !== null || afterAt) h = Number(body);
  else return null;
  if (!/^\d+$/.test(parts[0]) || !Number.isFinite(h) || !Number.isFinite(m) || m >= 60) return null;
  if (pm !== null) { if (h < 1 || h > 12) return null; h = (h % 12) + (pm ? 12 : 0); } else if (h >= 24) return null;
  return h * 60 + m;
}

function length(word: string): number | null {
  const w = word.replace(/s$/, '');
  const hm = w.match(/^(\d+)h(?:our|r)?(?:(\d+)m?)?$/);
  if (hm) return Number(hm[1]) * 60 + (hm[2] ? Number(hm[2]) : 0);
  const mm = w.match(/^(\d+)(?:min|m)$/);
  return mm ? Number(mm[1]) : null;
}

export function parseQuick(text: string, today: string, defaultMinutes: number): QuickAdd {
  const words = text.split(/\s+/).filter(Boolean);
  const lower = words.map((w) => w.toLowerCase().replace(/[,;]$/, ''));
  const keep = words.map(() => true);
  let date: string | null = null, start: number | null = null, minutes: number | null = null, space: string | null = null;
  let task = false, next = false;
  const t = parseKey(today);
  for (let i = 0; i < words.length; i++) {
    const w = lower[i], prev = i > 0 ? lower[i - 1] : undefined, following = lower[i + 1];
    let used = true;
    if (w.startsWith('#') && w.length > 1) space = w.slice(1);
    else if (w === 'today' || w === 'tonight') { date = today; if (w === 'tonight' && start === null) start = 19 * 60; }
    else if (['tomorrow', 'tmr', 'tmrw'].includes(w)) date = addKey(today, 1);
    else if (w === 'next' && following !== undefined && weekday(following) >= 0) next = true;
    else if (weekday(w.replace(/\.$/, '')) >= 0) {
      const ahead = (weekday(w.replace(/\.$/, '')) - t.getDay() + 7) % 7;
      date = addKey(today, ahead + (next ? 7 : 0)); next = false;
    } else if (month(w) >= 0) {
      const m = month(w), after = dayNum(following), before = i > 0 && keep[i - 1] ? dayNum(prev) : null;
      const resolve = (d: number) => { let c = new Date(t.getFullYear(), m, d); if (keyOf(c) < today) c = new Date(t.getFullYear() + 1, m, d); return keyOf(c); };
      if (after !== null) { keep[i + 1] = false; date = resolve(after); keep[i] = false; i++; continue; }
      else if (before !== null) { keep[i - 1] = false; date = resolve(before); }
      else used = false;
    } else if (w === 'all-day' || (w === 'all' && following === 'day')) { if (w === 'all') { keep[i + 1] = false; keep[i] = false; i++; continue; } minutes = 0; }
    else if (w === 'todo' || w === 'task') task = true;
    else { const tm = time(w, prev === 'at');
      if (tm !== null) { start = tm; if (prev === 'at') keep[i - 1] = false; }
      else { const len = length(w); if (len !== null) { minutes = len; if (prev === 'for') keep[i - 1] = false; } else used = false; } }
    if (used) keep[i] = false;
  }
  // "all day" was consumed above; mark it.
  if (lower.some((w, i) => w === 'all' && lower[i + 1] === 'day') || lower.includes('all-day')) minutes = 0;
  const allDay = minutes === 0;
  return {
    title: words.filter((_, i) => keep[i]).join(' '),
    date: date ?? today,
    start: allDay ? null : start,
    minutes: allDay ? 0 : (minutes ?? defaultMinutes),
    space,
    task,
  };
}
