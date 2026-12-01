// Event reminder and morning digest choices, each one dropdown whose first option turns it off.
// The settings stay as before (remind + lead, digest + digestAt), so the agent reads them unchanged.
// Shared by Settings › Notifications and the first-start setup.
// Feature doc: docs/features/26-reminders.md
import type { NoticeKind, Settings } from './types';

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

/** Least minutes between two notifications of new email. */
export const MAIL_EVERY: [number, string][] = [[0, 'As it arrives'], [5, 'Every 5 minutes at most'], [15, 'Every 15 minutes at most'], [30, 'Every 30 minutes at most'], [60, 'Every hour at most']];
/** Which email brings a notification, as the agent reads it. */
export const MAIL_RULES: [string, string][] = [['All email', 'All email'], ['Important people only', 'People only'], ['Off', 'Off']];

export const NOTICES: [NoticeKind, string][] = [['reminder', 'Event reminders'], ['mail', 'New email'], ['followUp', 'No reply yet'], ['digest', 'Morning digest'], ['update', 'TimeStack updates']];
/** The sounds to choose from: value, name, and more about it. */
export const SOUNDS: [string, string, string][] = [
  ['default', 'Windows default', ''],
  ['email', 'Windows email', ''],
  ['message', 'Windows message', ''],
  ['calendar', 'Windows calendar', ''],
  ['none', 'No sound', 'The notification still shows.'],
  ['own', 'Your own sound', 'A short .wav file.'],
];
export const soundOf = (s: Settings, kind: NoticeKind) => SOUNDS.find(([v]) => v === s.sounds[kind])?.[0] ?? 'default';
export const soundText = (s: Settings, kind: NoticeKind) => {
  const v = soundOf(s, kind);
  return (v === 'own' && s.soundNames[kind]) || (SOUNDS.find(([x]) => x === v)?.[1] ?? '');
};
