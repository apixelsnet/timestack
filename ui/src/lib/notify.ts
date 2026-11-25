// Event reminder and morning digest choices, each one dropdown whose first option turns it off.
// The settings stay as before (remind + lead, digest + digestAt), so the agent reads them unchanged.
// Shared by Settings › Notifications and the first-start setup.
// Feature doc: docs/features/26-reminders.md
import type { Settings } from './types';

/** Reminder lead times in minutes; -1 is Never. */
export const LEADS: [number, string][] = [[-1, 'Never'], [0, 'At the start'], [5, '5 minutes before'], [10, '10 minutes before'], [15, '15 minutes before'], [30, '30 minutes before']];
/** Digest times; 'off' is Off. */
export const DIGESTS: [string, string][] = [['off', 'Off'], ...['06:30', '07:00', '07:30', '08:00', '08:30'].map((v): [string, string] => [v, v])];

export const remindValue = (s: Settings) => (s.remind ? s.lead : -1);
export function setRemind(s: Settings, v: number) {
  s.remind = v >= 0;
  if (v >= 0) s.lead = v;
}

export const digestValue = (s: Settings) => (s.digest ? s.digestAt : 'off');
export function setDigest(s: Settings, v: string) {
  s.digest = v !== 'off';
  if (v !== 'off') s.digestAt = v;
}
