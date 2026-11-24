// Repeat rules, read the same way as timestack-core/src/recur.rs, and the
// choices the editor offers. Feature doc: docs/features/20-event-editing-and-quick-add.md
import { DOWL, MON, addKey, daysBetween, parseKey } from './time';

const CODES = ['SU', 'MO', 'TU', 'WE', 'TH', 'FR', 'SA'];
const NTH = ['first', 'second', 'third', 'fourth', 'last'];

interface Rule { freq: string; interval: number; count?: number; until?: string; byDay: [number, number][]; byMonthDay: number[] }

export function parseRule(text: string): Rule | null {
  const r: Rule = { freq: '', interval: 1, byDay: [], byMonthDay: [] };
  for (const part of text.replace(/^RRULE:/, '').split(';')) {
    const [k, v] = part.split('=');
    if (!v) continue;
    if (k === 'FREQ') r.freq = v;
    else if (k === 'INTERVAL') r.interval = Math.max(1, Number(v));
    else if (k === 'COUNT') r.count = Number(v);
    else if (k === 'UNTIL') r.until = `${v.slice(0, 4)}-${v.slice(4, 6)}-${v.slice(6, 8)}`;
    else if (k === 'BYDAY') for (const d of v.split(',')) { const m = d.match(/^([+-]?\d*)([A-Z]{2})$/); if (m) r.byDay.push([Number(m[1] || 0), CODES.indexOf(m[2])]); }
    else if (k === 'BYMONTHDAY') r.byMonthDay = v.split(',').map(Number);
  }
  return ['DAILY', 'WEEKLY', 'MONTHLY', 'YEARLY'].includes(r.freq) ? r : null;
}

function matches(r: Rule, start: string, day: string): boolean {
  const s = parseKey(start), d = parseKey(day);
  if (r.freq === 'DAILY') return daysBetween(start, day) % r.interval === 0;
  if (r.freq === 'WEEKLY') {
    const mon = (x: Date) => addKey(`${x.getFullYear()}-${String(x.getMonth() + 1).padStart(2, '0')}-${String(x.getDate()).padStart(2, '0')}`, -((x.getDay() + 6) % 7));
    const weeks = Math.round(daysBetween(mon(s), mon(d)) / 7);
    const on = r.byDay.length ? r.byDay.some(([, w]) => w === d.getDay()) : d.getDay() === s.getDay();
    return weeks % r.interval === 0 && on;
  }
  const inMonth = () => {
    const len = new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate();
    if (r.byDay.length) return r.byDay.some(([n, w]) => w === d.getDay() && (n === 0 || n === Math.floor((d.getDate() - 1) / 7) + 1 || (n < 0 && -n === Math.floor((len - d.getDate()) / 7) + 1)));
    if (r.byMonthDay.length) return r.byMonthDay.some((m) => (m > 0 ? d.getDate() === m : d.getDate() === len + 1 + m));
    return d.getDate() === s.getDate();
  };
  if (r.freq === 'MONTHLY') return ((d.getFullYear() - s.getFullYear()) * 12 + d.getMonth() - s.getMonth()) % r.interval === 0 && inMonth();
  return (d.getFullYear() - s.getFullYear()) % r.interval === 0 && d.getMonth() === s.getMonth() && inMonth();
}

/** The days a rule falls on from `start`, between `from` and `to`. */
export function ruleDays(text: string, start: string, from: string, to: string, skip: string[] = [], limit = 1000): string[] {
  const r = parseRule(text);
  if (!r) return [start];
  const out: string[] = [];
  let seen = 0, day = start;
  for (let i = 0; i < 7400 && day <= to; i++) {
    if (r.until && day > r.until) break;
    if (r.count !== undefined && seen >= r.count) break;
    if (day === start || matches(r, start, day)) {
      seen++;
      if (day >= from && !skip.includes(day)) { out.push(day); if (out.length >= limit) break; }
    }
    day = addKey(day, 1);
  }
  return out;
}

/** The repeat choices for an item on `date`. */
export function repeatChoices(date: string): [string, string][] {
  const d = parseKey(date), code = CODES[d.getDay()], nth = Math.min(Math.floor((d.getDate() - 1) / 7), 4);
  const last = new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate() - d.getDate() < 7;
  return [
    ['', 'Does not repeat'],
    ['FREQ=DAILY', 'Every day'],
    ['FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR', 'Every weekday'],
    [`FREQ=WEEKLY;BYDAY=${code}`, `Every week on ${DOWL[d.getDay()]}`],
    [`FREQ=WEEKLY;INTERVAL=2;BYDAY=${code}`, `Every 2 weeks on ${DOWL[d.getDay()]}`],
    [`FREQ=MONTHLY;BYMONTHDAY=${d.getDate()}`, `Every month on day ${d.getDate()}`],
    [`FREQ=MONTHLY;BYDAY=${last ? -1 : nth + 1}${code}`, `Every month on the ${last ? 'last' : NTH[nth]} ${DOWL[d.getDay()]}`],
    ['FREQ=YEARLY', `Every year on ${MON[d.getMonth()]} ${d.getDate()}`],
  ];
}

/** Plain words for a rule. */
export function describeRule(text: string | null): string {
  if (!text) return '';
  const r = parseRule(text);
  if (!r) return 'Repeats';
  const unit = { DAILY: 'day', WEEKLY: 'week', MONTHLY: 'month', YEARLY: 'year' }[r.freq] ?? 'time';
  let out = r.interval === 1 ? `Every ${unit}` : `Every ${r.interval} ${unit}s`;
  if (r.freq === 'WEEKLY' && r.byDay.length) out = r.byDay.length === 5 && !r.byDay.some(([, w]) => w === 0 || w === 6) && r.interval === 1 ? 'Every weekday' : `${out} on ${r.byDay.map(([, w]) => DOWL[w]).join(', ')}`;
  if (r.freq === 'MONTHLY' && r.byDay.length) { const [n, w] = r.byDay[0]; out += ` on the ${n < 0 ? 'last' : NTH[Math.max(0, n - 1)]} ${DOWL[w]}`; }
  if (r.freq === 'MONTHLY' && r.byMonthDay.length) out += ` on day ${r.byMonthDay[0]}`;
  if (r.count) out += `, ${r.count} times`;
  if (r.until) out += `, until ${r.until}`;
  return out;
}
