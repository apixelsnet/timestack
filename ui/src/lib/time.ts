// Dates as 'YYYY-MM-DD' keys in local time; times as minutes from midnight. Day and month names, and
// dates written out, come from Intl in the language of the window (docs/features/13-accessibility-and-language.md).
import { langNow, tr } from './lang';

const names = new Map<string, string[]>();
function namesOf(what: 'weekday' | 'month', width: 'narrow' | 'short' | 'long'): string[] {
  const key = `${langNow()}|${what}|${width}`;
  let out = names.get(key);
  if (!out) {
    const f = new Intl.DateTimeFormat(langNow(), { [what]: width, timeZone: 'UTC' });
    // January 1, 2023 was a Sunday.
    out = Array.from({ length: what === 'weekday' ? 7 : 12 }, (_, i) => f.format(what === 'weekday' ? Date.UTC(2023, 0, 1 + i) : Date.UTC(2023, i, 1)));
    names.set(key, out);
  }
  return out;
}
/** Day names from Sunday (0): Tue, Tuesday, T. */
export const dow = (day: number) => namesOf('weekday', 'short')[day];
export const dowLong = (day: number) => namesOf('weekday', 'long')[day];
export const dowNarrow = (day: number) => namesOf('weekday', 'narrow')[day];
/** Month names from January (0): Nov, November. */
export const mon = (month: number) => namesOf('month', 'short')[month];
export const monLong = (month: number) => namesOf('month', 'long')[month];
/** A date written out in the language of the window, such as `{ weekday: 'short', month: 'short', day: 'numeric' }`: Tue, Nov 24. */
export const dateText = (d: Date | number, o: Intl.DateTimeFormatOptions) => new Date(d).toLocaleDateString(langNow(), o);
/** A date and time written out in the language of the window. */
export const whenText = (d: Date | number, o: Intl.DateTimeFormatOptions) => new Date(d).toLocaleString(langNow(), o);
/** A time of day written out in the language of the window. */
export const timeText = (d: Date | number, o: Intl.DateTimeFormatOptions) => new Date(d).toLocaleTimeString(langNow(), o);

export const pad = (n: number) => String(n).padStart(2, '0');
export const keyOf = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
export function parseKey(k: string): Date {
  const [y, m, d] = k.split('-').map(Number);
  return new Date(y, m - 1, d);
}
export const addDays = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
export const addKey = (k: string, n: number) => keyOf(addDays(parseKey(k), n));
export function startOfWeek(d: Date, weekStart: number): Date {
  const back = (d.getDay() - weekStart + 7) % 7;
  return addDays(d, -back);
}
export const daysBetween = (a: string, b: string) => Math.round((parseKey(b).getTime() - parseKey(a).getTime()) / 86400000);
export const nowMinutes = () => { const d = new Date(); return d.getHours() * 60 + d.getMinutes(); };
export const todayKey = () => keyOf(new Date());

const twelve = new Map<string, Intl.DateTimeFormat>();
/** A time from minutes after midnight. The 12-hour clock writes AM and PM in the language of the window (午前, م, …). */
export function fmtT(min: number, h12: boolean): string {
  const h = Math.floor(min / 60), m = Math.round(min % 60);
  if (h12) {
    const lang = langNow();
    if (lang.startsWith('en')) {
      const H = ((h + 11) % 12) + 1;
      return `${H}:${pad(m)} ${h < 12 || h === 24 ? 'AM' : 'PM'}`;
    }
    let f = twelve.get(lang);
    if (!f) twelve.set(lang, (f = new Intl.DateTimeFormat(lang, { hour: 'numeric', minute: '2-digit', hour12: true })));
    return f.format(new Date(2000, 0, 1, h, m));
  }
  return `${pad(h)}:${pad(m)}`;
}
export function fmtDur(min: number): string {
  const m = Math.round(min), H = Math.floor(m / 60), M = m % 60;
  return H && M ? tr('{h} h {m} m', { h: H, m: M }) : H ? tr('{h} h', { h: H }) : tr('{m} m', { m: M });
}
/** Settings › Language and time › Date format: the language's own order, day before month, or year-month-day. */
export type DayOrder = 'us' | 'eu' | 'iso';
let dayOrder: () => DayOrder = () => 'us';
/** Tells the formatters where the Date format setting lives; read on each call, so a change shows at once. */
export const useDayOrder = (get: () => DayOrder) => { dayOrder = get; };
/** A short day in a given order: Tue, Nov 24 (in the language's order) · Tue 24 Nov · Tue 2026-11-24. */
export function dayIn(order: DayOrder, d: Date): string {
  if (order === 'eu') return `${dow(d.getDay())} ${d.getDate()} ${mon(d.getMonth())}`;
  if (order === 'iso') return `${dow(d.getDay())} ${keyOf(d)}`;
  return dateText(d, { weekday: 'short', month: 'short', day: 'numeric' });
}
/** A short day as the Date format setting asks. */
export const fmtDay = (d: Date) => dayIn(dayOrder(), d);
export const fmtDayKey = (k: string) => fmtDay(parseKey(k));
export const fmtClock = (secs: number) => `${Math.floor(secs / 60)}:${pad(Math.max(0, secs) % 60)}`;
export function halfHours(from: number, to: number, h12: boolean): [number, string][] {
  const out: [number, string][] = [];
  for (let m = from; m <= to; m += 30) out.push([m, m === 1440 ? tr('midnight') : fmtT(m, h12)]);
  return out;
}

let allZones: string[] | null = null;
/** Every time zone the system knows (docs/features/42-world-clock.md), read the first time it is asked for. */
export function zones(): string[] {
  if (!allZones) {
    try { allZones = (Intl as unknown as { supportedValuesOf(k: string): string[] }).supportedValuesOf('timeZone'); }
    catch { allZones = ['UTC', 'America/New_York', 'America/Los_Angeles', 'Europe/London', 'Europe/Berlin', 'Asia/Manila', 'Asia/Tokyo', 'Australia/Sydney']; }
  }
  return allZones;
}
export const zoneName = (z: string) => z.replace(/_/g, ' ').replace('/', ' · ');
