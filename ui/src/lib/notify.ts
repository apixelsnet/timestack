// Event reminder and morning digest choices, each one dropdown whose first option turns it off.
// The settings stay as before (remind + lead, digest + digestAt), so the agent reads them unchanged.
// Shared by Settings › Notifications and the first-start setup.
// Feature doc: docs/features/26-reminders.md
import type { Item, NoticeKind, Settings } from './types';
import { msg, tr, trn } from './lang';

/** Reminder lead times in minutes; -1 is Never. */
export const LEADS: [number, string][] = [[-1, msg('Never')], [0, msg('At the start')], [5, msg('5 minutes before')], [10, msg('10 minutes before')], [15, msg('15 minutes before')], [30, msg('30 minutes before')]];
/** Digest times; 'off' is Off. */
export const DIGESTS: [string, string][] = [['off', msg('Off')], ...['06:30', '07:00', '07:30', '08:00', '08:30'].map((v): [string, string] => [v, v])];

export const remindValue = (s: Settings) => (s.remind ? s.lead : -1);
export function setRemind(s: Settings, v: number) {
  s.remind = v >= 0;
  if (v >= 0) s.lead = v;
}

const HOUR = 60, DAY = 24 * HOUR, WEEK = 7 * DAY;
/** The times an item of its own can remind, in minutes before: with a time of day, and without. */
export const OWN_LEADS = [0, 5, 10, 15, 30, HOUR, 2 * HOUR, DAY, 2 * DAY, WEEK];
export const DAY_LEADS = [0, DAY, 2 * DAY, WEEK];
/** "1 hour before", and for an item without a time "1 day before, at 9:00". */
export function leadText(min: number, timed: boolean, nine: string): string {
  if (!min) return timed ? tr('At the start') : tr('On the day, at {time}', { time: nine });
  const before = min < HOUR ? trn(min, '{n} minute before', '{n} minutes before')
    : min < DAY ? trn(Math.round(min / HOUR), '{n} hour before', '{n} hours before')
    : min < WEEK ? trn(Math.round(min / DAY), '{n} day before', '{n} days before')
    : trn(Math.round(min / WEEK), '{n} week before', '{n} weeks before');
  return timed ? before : tr('{when}, at {time}', { when: before, time: nine });
}
/** The value of an item's reminder in its dropdown: '' as in Settings, 'never', or the minutes. */
export function ownRemind(it: Pick<Item, 'remind'>, timed: boolean): string {
  if (!it.remind) return '';
  if (it.remind === 'never') return timed ? 'never' : '';
  return timed || DAY_LEADS.includes(it.remind.before) ? String(it.remind.before) : '';
}
export const toRemind = (v: string): Item['remind'] => (v === '' ? null : v === 'never' ? 'never' : { before: Number(v) });

export const digestValue = (s: Settings) => (s.digest ? s.digestAt : 'off');
export function setDigest(s: Settings, v: string) {
  s.digest = v !== 'off';
  if (v !== 'off') s.digestAt = v;
}

/** Least minutes between two notifications of new email. */
export const MAIL_EVERY: [number, string][] = [[0, msg('As it arrives')], [5, msg('Every 5 minutes at most')], [15, msg('Every 15 minutes at most')], [30, msg('Every 30 minutes at most')], [60, msg('Every hour at most')]];
/** Which email brings a notification, as the agent reads it. */
export const MAIL_RULES: [string, string][] = [['All email', msg('All email')], ['Important people only', msg('People only')], ['Off', msg('Off')]];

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
