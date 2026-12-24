// Progress, the focus timer, habits and countdowns: the state and actions behind them.
// Feature doc: docs/features/22-focus-timer.md, 23-habits.md, 37-progress.md
import { backend } from './backend';
import type { Countdown, FocusRun, FocusSession, Habit, Item } from './types';
import { addKey, daysBetween, fmtDayKey, fmtDur } from './time';
import { langNow, msg, tr, trn } from './i18n.svelte';
import { dailyStreak, habitStreak as habitRun, milestones, records, runLeft, type ProgressIn, type Unit } from './progress';
import { sproutStage, type Pose } from './companion';
import type { HabitIn, Slot } from './habits';
import { app, calById, spaceOf, weekStartKey, toast, fail, saveUi, refresh, settingsChanged, newItem, busySpans } from './state.svelte';

// ------------------------------------------------------------ progress (docs/features/37-progress.md)
export const celebrating = () => app.settings.progress && app.settings.celebrate;

let cheerTimer: ReturnType<typeof setTimeout> | undefined;
/** The companion jumps for a few seconds: a focus session ran to the end, the day is done, a milestone, a record. */
export function cheer() {
  app.cheering = true;
  clearTimeout(cheerTimer);
  cheerTimer = setTimeout(() => { app.cheering = false; }, 4000);
}
/** The companion that shows, if any: progress features on and one picked. */
export const companionKind = () => (app.settings.progress && app.settings.companion !== 'off' ? app.settings.companion : null);
/** What the companion does now: celebrates, focuses with the timer, naps when the day is closed or nothing is done yet, or idles. */
export function companionPose(): Pose {
  if (app.cheering) return 'celebrate';
  if (app.focus.on) return app.focus.rest ? 'rest' : 'focus';
  if (app.dayClosed === app.today) return 'rest';
  const did = (app.focusLog[app.today] ?? 0) > 0
    || app.habits.some((h) => h.done.includes(app.today))
    || app.items.some((it) => it.kind === 'task' && it.done && it.date === app.today);
  return did ? 'idle' : 'rest';
}
/** Sprout's stage, from all focus time. */
export const companionStage = () => sproutStage(app.focusSessions.reduce((a, s) => a + s.minutes, 0) / 60);
/** Bit's color: the space that is showing, or the accent in All. */
export const companionColor = () => (app.space === 'all' ? 'var(--accent)' : `var(--sp-${app.space})`);
const showRecords = () => app.settings.progress && app.settings.records;
export function progressIn(): ProgressIn {
  return {
    sessions: app.focusSessions, tasks: app.doneTasks, habits: app.habits, today: app.today, weekStart: app.settings.weekStart, rest: restDays(),
    taskSpace: (t) => t.space ?? calById(t.calendar)?.space ?? '',
  };
}
/** Reads the done tasks after the first paint; the first time ever, the milestones already earned count as seen. */
export async function loadProgress() {
  try { app.doneTasks = await backend.doneTasks(); } catch { return; }
  if (app.settings.milestonesSeen === null) {
    app.settings.milestonesSeen = milestones(progressIn()).filter((m) => m.earned).map((m) => m.id);
    settingsChanged();
  }
  app.progressReady = true;
}
type Snap = { records: Map<string, number>; earned: Set<string> };
export function progressNow(): Snap | null {
  if (!app.progressReady || !showRecords()) return null;
  const x = progressIn();
  return { records: new Map(records(x).map((r) => [r.id, r.value])), earned: new Set(milestones(x).filter((m) => m.earned).map((m) => m.id)) };
}
export function fmtUnit(v: number, unit: Unit): string {
  const n = Math.round(v * 10) / 10;
  switch (unit) {
    case 'min': return fmtDur(Math.round(v));
    case 'hours': return trn(n, '{n} hour', '{n} hours');
    case 'days': return trn(n, '{n} day', '{n} days');
    case 'weeks': return trn(n, '{n} week', '{n} weeks');
    case 'tasks': return trn(n, '{n} task', '{n} tasks');
    case 'sessions': return trn(n, '{n} session', '{n} sessions');
  }
}
/** What a change brought: a milestone first, else a record beaten (never a first one). Marks the milestone seen. */
export function progressNews(before: Snap | null): string | null {
  if (!before || !showRecords()) return null;
  const x = progressIn();
  const seen = app.settings.milestonesSeen ?? [];
  const fresh = milestones(x).filter((m) => m.earned && !before.earned.has(m.id) && !seen.includes(m.id));
  if (fresh.length) {
    app.settings.milestonesSeen = [...seen, ...fresh.map((m) => m.id)];
    settingsChanged();
    cheer();
    return tr('Milestone: {name}.', { name: fresh[fresh.length - 1].name });
  }
  const beat = records(x).find((r) => (before.records.get(r.id) ?? 0) > 0 && r.value > (before.records.get(r.id) ?? 0));
  if (beat) cheer();
  return beat ? tr('New record: {name}, {value}.', { name: langNow().startsWith('en') ? beat.name.charAt(0).toLowerCase() + beat.name.slice(1) : beat.name, value: fmtUnit(beat.value, beat.unit) }) : null;
}
// ------------------------------------------------------------ focus timer (docs/features/22-focus-timer.md)
// The app keeps the timer and ends it on time (crates/timestack/src/focus.rs); the window shows how much is left.
let focusTimer: ReturnType<typeof setInterval> | undefined;
let focusRun: FocusRun | null = null;
/** Shows the timer that is running or paused, or none. */
export function showFocus(run: FocusRun | null) {
  clearInterval(focusTimer);
  focusRun = run;
  if (!run) { app.focus.on = false; return; }
  Object.assign(app.focus, { on: true, paused: run.pausedLeft !== null, total: run.total, left: runLeft(run, Date.now()), label: run.label, rest: !!run.rest, offer: 0 });
  if (run.pausedLeft === null) focusTimer = setInterval(() => { app.focus.left = runLeft(run, Date.now()); }, 500);
}
async function keepRun(run: FocusRun | null): Promise<boolean> {
  const was = focusRun;
  showFocus(run);
  try { await backend.saveFocusRun(run); return true; } catch (e) { showFocus(was); fail(e); return false; }
}
export async function startFocus(min: number, label: string) {
  // One timer at a time: the minutes of the one before are kept.
  if (focusRun) await endFocus();
  // The space: the task's, when the timer is for one, or the space that is showing.
  const task = label ? app.items.find((it) => it.kind === 'task' && it.title === label && it.date === app.today) : undefined;
  const space = (task ? spaceOf(task) : '') || (app.space !== 'all' ? app.space : '') || null;
  try {
    const run: FocusRun = { id: await backend.newId(), date: app.today, start: app.now, total: min * 60, endsAt: Date.now() + min * 60_000, pausedLeft: null, label, space };
    if (!(await keepRun(run))) return;
  } catch (e) { fail(e); return; }
  toast(label ? trn(min, 'Focus for {n} minute: {label}.', 'Focus for {n} minutes: {label}.', { label }) : trn(min, 'Focus for {n} minute.', 'Focus for {n} minutes.'));
}
/** The length of the break after focusing: 5 minutes after 25, 10 after 50, 15 after 90 (as in timestack-core/src/progress.rs). */
export const breakAfter = (min: number) => (min < 40 ? 5 : min < 75 ? 10 : 15);
let lastLabel = '';
/** A break, timed like a focus and not recorded. */
export async function startBreak(min: number) {
  if (focusRun) await endFocus();
  try {
    await keepRun({ id: await backend.newId(), date: app.today, start: app.now, total: min * 60, endsAt: Date.now() + min * 60_000, pausedLeft: null, label: '', space: null, rest: true });
  } catch (e) { fail(e); }
}
export function breakDone() {
  showFocus(null);
  toast(tr('Break over. Ready to focus again?'), { action: msg('Start focus'), fn: () => { void startFocus(app.settings.focusMin, lastLabel); } });
}
export function pauseFocus() {
  if (!focusRun) return;
  const left = runLeft(focusRun, Date.now());
  void keepRun(focusRun.pausedLeft === null ? { ...focusRun, pausedLeft: left } : { ...focusRun, pausedLeft: null, endsAt: Date.now() + left * 1000 });
}
export function addFocus(min: number) {
  if (!focusRun) return;
  const secs = min * 60, { total, endsAt, pausedLeft } = focusRun;
  void keepRun({ ...focusRun, total: total + secs, endsAt: endsAt + secs * 1000, pausedLeft: pausedLeft === null ? null : pausedLeft + secs });
}
/** Stops the timer before its end; its minutes count. */
export async function endFocus() {
  const run = focusRun;
  if (!run) return;
  const mins = Math.round((run.total - runLeft(run, Date.now())) / 60);
  if (!(await keepRun(null)) || run.rest) return;
  const msg = trn(mins, 'Focus stopped after {n} minute. It counts toward today.', 'Focus stopped after {n} minutes. It counts toward today.');
  if (mins <= 0) { toast(msg); return; }
  const before = progressNow();
  const f: FocusSession = { id: run.id, date: run.date, start: run.start, minutes: mins, label: run.label, space: run.space, finished: false };
  try { await backend.saveFocus(f); } catch (e) { fail(e); return; }
  app.focusSessions.push(f);
  const news = progressNews(before);
  toast(news ? `${msg} ${news}` : msg);
}
/** The timer reached its end and the app recorded it. */
export function focusDone(f: FocusSession) {
  if (focusRun?.id === f.id) showFocus(null);
  lastLabel = f.label;
  app.focus.offer = breakAfter(f.minutes);
  if (app.focusSessions.some((s) => s.id === f.id)) return;
  const before = progressNow();
  app.focusSessions.push(f);
  cheer();
  const said = trn(f.minutes, 'Focus done: {n} minute. Take a short break.', 'Focus done: {n} minutes. Take a short break.');
  const news = progressNews(before), n = app.focus.offer;
  toast(news ? `${said} ${news}` : said, { action: tr('{n}-minute break', { n }), fn: () => { void startBreak(n); } });
}
export function focusMinutesThisWeek() {
  const ws = weekStartKey(app.today);
  return Object.entries(app.focusLog).filter(([k]) => k >= ws && k <= app.today).reduce((a, [, v]) => a + v, 0) + (app.focus.on ? Math.round((app.focus.total - app.focus.left) / 60) : 0);
}
/** Rest days a month that keep streaks going; none when progress features are off. */
export const restDays = () => (app.settings.progress ? app.settings.restDays : 0);
export function focusStreak() {
  return dailyStreak(Object.keys(app.focusLog).filter((k) => app.focusLog[k] > 0), app.today, restDays()).current;
}

// ------------------------------------------------------------ habits and countdowns (docs/features/23-habits.md)
export async function saveHabit(h: Habit) {
  await backend.saveHabit($state.snapshot(h) as Habit);
  const i = app.habits.findIndex((x) => x.id === h.id);
  if (i >= 0) app.habits[i] = h; else app.habits.push(h);
}
/**
 * Logs a habit as done on a day (today by default), or takes that back, and ticks or unticks the day's
 * sessions of it on the calendar to match.
 */
export async function logHabit(h: Habit, date = app.today) {
  const adding = !h.done.includes(date);
  const done = adding ? [...h.done, date] : h.done.filter((d) => d !== date);
  const before = progressNow();
  try { await saveHabit({ ...h, done }); } catch (e) { fail(e); return; }
  await tickSessions(h, date, adding);
  if (!adding) return;
  if (date !== app.today) {
    toast(date === addKey(app.today, -1) ? tr('“{title}” is logged for yesterday.', { title: h.title }) : tr('“{title}” is logged for {date}.', { title: h.title, date: fmtDayKey(date) }), { action: msg('Undo'), fn: () => { void logHabit({ ...h, done }, date); } });
    return;
  }
  const news = progressNews(before);
  const met = h.perWeek < 7 && habitWeek({ ...h, done }) === h.perWeek && celebrating();
  if (met) cheer();
  if (news || met) toast([met ? tr('{title}: done for this week.', { title: h.title }) : '', news ?? ''].filter(Boolean).join(' '));
}
/** Ticks (or unticks) the sessions of a habit on a day, so the calendar shows what was logged. */
async function tickSessions(h: Habit, date: string, done: boolean) {
  const mine = app.items.filter((it) => it.habit === h.id && it.kind === 'event' && it.date === date && !it.series && it.done !== done);
  if (!mine.length) return;
  try { for (const it of mine) await backend.saveItem({ ...it, done }); await refresh(); } catch (e) { fail(e); }
}
/** Days of habits not to ask about again on Today ("habit id@date"), the last 50. */
export function skipAsk(key: string) {
  app.habitSkips = [...app.habitSkips.filter((k) => k !== key), key].slice(-50);
  saveUi();
}
export const habitWeek = (h: Habit) => { const ws = weekStartKey(app.today); return h.done.filter((d) => d >= ws && d < addKey(ws, 7)).length; };
/** A habit's streak now and its best, in days for an every-day habit and in weeks otherwise. */
export const habitStreaks = (h: Habit) => habitRun(h, app.today, app.settings.weekStart, restDays());
export const habitStreak = (h: Habit): number => habitStreaks(h).current;
/** What planning a habit goes by: eight weeks back, for when it was done, to the end of next week. */
export const habitItems = () => backend.itemsBetween(addKey(app.today, -56), addKey(weekStartKey(app.today), 13));
export function habitIn(habit: Habit, items: Item[]): HabitIn {
  return { habit, today: app.today, now: app.now, week: weekStartKey(app.today), items, busy: busySpans, spaceOf, hours: app.spaces.find((s) => s.id === habit.space)?.schedule ?? null };
}
/** Adds sessions of a habit, with one Undo for all. Returns how many could not be added. */
export async function addSessions(h: Habit, slots: Slot[]): Promise<number> {
  const added: string[] = [];
  for (const slot of slots) {
    try {
      const it = await newItem({ title: h.title, space: h.space, date: slot.date, start: slot.start, end: slot.start + h.minutes, icon: 'star', habit: h.id });
      added.push((await backend.saveItem(it)).id);
    } catch { /* counted below */ }
  }
  if (added.length) {
    await refresh().catch(fail);
    toast(trn(added.length, 'Planned {n} session of “{title}”.', 'Planned {n} sessions of “{title}”.', { title: h.title }), {
      action: msg('Undo'),
      fn: () => { void Promise.all(added.map((id) => backend.deleteItem(id))).catch(fail).then(refresh).catch(fail); },
    });
  }
  return slots.length - added.length;
}
export async function saveCountdown(c: Countdown) {
  await backend.saveCountdown($state.snapshot(c) as Countdown);
  const i = app.countdowns.findIndex((x) => x.id === c.id);
  if (i >= 0) app.countdowns[i] = c; else app.countdowns.push(c);
  app.countdowns.sort((a, b) => a.date.localeCompare(b.date));
}
export const daysTo = (k: string) => daysBetween(app.today, k);
