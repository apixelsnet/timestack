// Dates as 'YYYY-MM-DD' keys in local time; times as minutes from midnight.

export const DOW = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
export const DOWL = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
export const MON = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
export const MONL = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];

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

export function fmtT(min: number, h12: boolean): string {
  const h = Math.floor(min / 60), m = Math.round(min % 60);
  if (h12) {
    const H = ((h + 11) % 12) + 1;
    return `${H}:${pad(m)} ${h < 12 || h === 24 ? 'AM' : 'PM'}`;
  }
  return `${pad(h)}:${pad(m)}`;
}
export function fmtDur(min: number): string {
  const m = Math.round(min), H = Math.floor(m / 60), M = m % 60;
  return H && M ? `${H} h ${M} m` : H ? `${H} h` : `${M} m`;
}
export const fmtDay = (d: Date) => `${DOW[d.getDay()]}, ${MON[d.getMonth()]} ${d.getDate()}`;
export const fmtDayKey = (k: string) => fmtDay(parseKey(k));
export const fmtClock = (secs: number) => `${Math.floor(secs / 60)}:${pad(Math.max(0, secs) % 60)}`;
export function halfHours(from: number, to: number, h12: boolean): [number, string][] {
  const out: [number, string][] = [];
  for (let m = from; m <= to; m += 30) out.push([m, m === 1440 ? 'midnight' : fmtT(m, h12)]);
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
