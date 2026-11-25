// Active-hours presets for spaces, shared by Settings › Spaces and the first-start setup.
// Feature doc: docs/features/09-spaces.md

import type { HourRange, Schedule } from './types';

const ALL: HourRange = { from: 0, to: 1440 };

/** [key, label, the hours of one weekday (0 = Sunday)] */
export const SCHEDULE_PRESETS: [string, string, (d: number) => HourRange | null][] = [
  ['any', 'Any time', () => ALL],
  ['weekdays', 'Weekdays, 9 to 6', (d) => (d > 0 && d < 6 ? { from: 540, to: 1080 } : null)],
  ['evenings', 'Evenings and weekends', (d) => (d > 0 && d < 6 ? { from: 1080, to: 1440 } : ALL)],
  ['weekends', 'Weekends only', (d) => (d === 0 || d === 6 ? ALL : null)],
  ['none', 'Never, I switch by hand', () => null],
];

/** The week of a preset. */
export function schedulePreset(key: string): Schedule {
  return [0, 1, 2, 3, 4, 5, 6].map((d) => SCHEDULE_PRESETS.find((p) => p[0] === key)?.[2](d) ?? null);
}

/** The preset a week matches, or ''. */
export function presetOf(s: Schedule): string {
  return SCHEDULE_PRESETS.find(([k]) => JSON.stringify(schedulePreset(k)) === JSON.stringify(s))?.[0] ?? '';
}
