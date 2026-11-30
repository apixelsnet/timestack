// Progress: streaks with rest days, records, milestones, the mosaic,
// closing the day and celebrations (docs/features/37-progress.md).
import { test as base } from '@playwright/test';
import { test, expect, nav, settings } from './fixtures';
import { dailyStreak, weeklyStreak, records, milestones, tilesByDay, daySpace, type ProgressIn } from '../src/lib/progress';
import type { FocusSession } from '../src/lib/types';

const d = (n: number) => `2026-11-${String(n).padStart(2, '0')}`;

test('streaks forgive rest days, and weekly ones one week in four', () => {
  const days = [d(1), d(2), d(3), d(5), d(6)];
  expect(dailyStreak(days, d(7), 0)).toMatchObject({ current: 2, best: 3 });
  expect(dailyStreak(days, d(7), 2), 'a rest day bridges Nov 4 and today is not over').toMatchObject({ current: 5, best: 5 });
  expect(dailyStreak([d(1), d(2), d(6)], d(6), 2).current).toBe(1);
  const wk = ['2026-11-02', '2026-11-03', '2026-11-09', '2026-11-10', '2026-11-23', '2026-11-24'];
  expect(weeklyStreak(wk, 2, d(24), 1, false)).toMatchObject({ current: 1, best: 2 });
  expect(weeklyStreak(wk, 2, d(24), 1, true)).toMatchObject({ current: 3, best: 3 });
  expect(weeklyStreak(wk.slice(0, 4), 2, d(17), 1, false).current).toBe(2);
});

test('records, milestones and tiles come from the history', () => {
  const f = (date: string, minutes: number, finished = true): FocusSession => ({ id: `${date}-${minutes}`, date, start: 600, minutes, label: '', space: 'work', finished });
  const x: ProgressIn = {
    sessions: [f(d(23), 25), f(d(23), 50), f(d(24), 90, false)],
    tasks: [{ date: d(20), space: 'life', calendar: 'local' }, { date: d(20), space: 'life', calendar: 'local' }, { date: d(24), space: null, calendar: 'local' }],
    habits: [{ id: 'h', title: 'Read', space: 'life', perWeek: 7, minutes: 20, done: [d(22), d(23), d(24)] }],
    taskSpace: (t) => t.space ?? 'work', today: d(24), weekStart: 1, rest: 0,
  };
  const r = Object.fromEntries(records(x).map((row) => [row.id, [row.value, row.when]]));
  expect(r).toEqual({
    'focus-day': [90, d(24)], 'focus-week': [165, d(23)], 'focus-session': [90, d(24)], 'focus-streak': [2, d(24)],
    'tasks-day': [2, d(20)], 'tasks-week': [2, d(16)], 'habit:h': [3, d(24)],
  });
  const m = Object.fromEntries(milestones(x).map((s) => [s.id, s.earned]));
  expect([m['focus-hours-1'], m['focus-hours-10'], m['focus-sessions-1'], m['tasks-1'], m['focus-streak-3'], m['habit-days-7']]).toEqual([d(23), null, d(23), d(20), null, null]);
  const tiles = tilesByDay(x);
  expect([tiles.get(d(23))?.length, tiles.get(d(24))?.filter((t) => t.kind === 'focus').length]).toEqual([4, 4]);
  expect(daySpace(tiles.get(d(20)) ?? [])).toBe('life');
});

test('Insights shows the mosaic, records and milestones, and the switch hides them', async ({ app }) => {
  await nav(app, 'Insights');
  await expect(app.locator('.mosaic')).toBeVisible();
  await expect(app.locator('.year i').first()).toBeVisible();
  await expect(app.locator('[data-record=focus-session]')).toContainText('Longest focus session');
  await expect(app.locator('.mstone.on', { hasText: 'First focus hour' })).toBeVisible();
  await expect(app.locator('.mstone:not(.on)').first()).toContainText(' of ');
  await settings(app, 'Progress');
  await app.getByRole('switch', { name: 'Progress features' }).uncheck();
  await nav(app, 'Insights');
  await expect(app.locator('.ins h2')).toHaveText('Insights');
  await expect(app.locator('.mosaic')).toHaveCount(0);
  await expect(app.locator('.mstone')).toHaveCount(0);
});

test('a focus session is kept in the database and counts after a restart', async ({ app }) => {
  await app.locator('.focuscard').getByRole('button', { name: 'Start' }).click();
  await app.clock.runFor(61_000);
  await app.locator('.focuscard').getByRole('button', { name: 'Stop' }).click();
  await expect(app.locator('.win', { hasText: 'focus time' })).toContainText('1 m');
  await app.reload();
  await expect(app.locator('.win', { hasText: 'focus time' })).toContainText('1 m');
  const kept = await app.evaluate(() => (JSON.parse(localStorage.getItem('timestack-sample-v5') ?? '{}').focus as FocusSession[]).filter((f) => f.date === '2026-11-24'));
  expect(kept).toEqual([expect.objectContaining({ minutes: 1, start: 640, finished: false })]);
});

test('focus minutes from the old window storage move into the database once', async ({ app }) => {
  await app.locator('.task', { hasText: 'Pay rent' }).click(); // saves the sample database
  await expect(app.locator('.task', { hasText: 'Pay rent' })).toHaveClass(/done/);
  await app.evaluate(() => {
    const db = JSON.parse(localStorage.getItem('timestack-sample-v5') ?? '{}');
    localStorage.setItem('timestack-sample-v5', JSON.stringify({ ...db, focus: [] }));
    localStorage.setItem('timestack-ui', JSON.stringify({ focusLog: { '2026-11-20': 99999, '2026-11-21': 'x', junk: 5, '2026-11-23': 30, '2026-11-24': 15 } }));
  });
  await app.reload();
  await expect(app.locator('.win', { hasText: 'focus time' })).toContainText('45 m');
  const after = await app.evaluate(() => ({ ui: JSON.parse(localStorage.getItem('timestack-ui') ?? '{}'), focus: JSON.parse(localStorage.getItem('timestack-sample-v5') ?? '{}').focus }));
  expect(after.ui.focusLog).toBeUndefined();
  expect(after.focus.map((f: FocusSession) => [f.date, f.minutes, f.start])).toEqual([['2026-11-20', 1440, null], ['2026-11-23', 30, null], ['2026-11-24', 15, null]]);
});

const evening = base.extend<{ app: import('@playwright/test').Page }>({
  app: async ({ page }, use) => {
    await page.clock.install({ time: new Date(2026, 10, 24, 23, 30) });
    await page.goto('/');
    await expect(page.locator('.app')).toBeVisible();
    await use(page);
  },
});

evening('closing the day moves open tasks to tomorrow, and stays closed', async ({ app }) => {
  const card = app.getByRole('region', { name: 'Close the day' });
  await expect(card).toContainText('3 tasks are still open.');
  await expect(card).toContainText('Tomorrow starts at 08:00 with Dentist.');
  await card.getByRole('button', { name: 'Move to tomorrow' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Moved 3 tasks to tomorrow.');
  await expect(card).toContainText('No open tasks left today.');
  await card.getByRole('button', { name: 'Done for today' }).click();
  await expect(card).toHaveCount(0);
  await app.reload();
  await expect(app.locator('.todaypage')).toBeVisible();
  await expect(app.getByRole('region', { name: 'Close the day' })).toHaveCount(0);
});

evening('finishing the last task says the day is done; Never hides closing the day', async ({ app }) => {
  for (const t of ['Pay rent', 'Review pull requests']) await app.locator('.task', { hasText: t }).click();
  await expect(app.locator('.task.done')).toHaveCount(3);
  await app.locator('.task', { hasText: 'Export stems' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Everything for today is done.');
  await settings(app, 'Progress');
  await app.getByLabel('Close the day', { exact: true }).selectOption('');
  await nav(app, 'Today');
  await expect(app.getByRole('region', { name: 'Close the day' })).toHaveCount(0);
});

test('every companion frame stays on its grid, one color per pixel', async () => {
  const { pixels, sproutStage, KINDS, GRID } = await import('../src/lib/companion');
  for (const k of KINDS) for (const pose of ['idle', 'focus', 'celebrate', 'rest'] as const) for (let t = 0; t < 48; t++) {
    const px = pixels(k.id, pose, t, { stage: t % 5, color: '#0F6CBD' });
    expect(px.length, `${k.id} ${pose} ${t}`).toBeGreaterThan(20);
    expect(px.every(([x, y]) => x >= 0 && x < GRID.w && y >= 0 && y < GRID.h), `${k.id} ${pose} ${t} inside`).toBe(true);
    expect(new Set(px.map(([x, y]) => `${x},${y}`)).size).toBe(px.length);
  }
  expect([0, 0.9, 1, 9.9, 10, 25, 49, 50, 999].map(sproutStage)).toEqual([0, 0, 1, 1, 2, 3, 3, 4, 4]);
});

test('a picked companion sits on Today, works with the focus timer, and the switch hides it', async ({ app }) => {
  await expect(app.locator('.hero [role=img][data-kind]')).toHaveCount(0);
  await settings(app, 'Progress');
  for (const [id, name] of [['owl', 'Hoot'], ['blob', 'Bit'], ['sprout', 'Sprout'], ['cat', 'Tick']]) {
    await app.getByLabel('Companion', { exact: true }).selectOption(id);
    await expect(app.locator(`.srow [data-kind=${id}]`)).toHaveAttribute('aria-label', new RegExp(`^${name}, `));
  }
  await nav(app, 'Today');
  const pal = app.locator('.hero [data-kind=cat]');
  await expect(pal).toHaveAttribute('data-pose', 'idle'); // a task is already done today
  await app.locator('.focuscard').getByRole('button', { name: 'Start' }).click();
  await expect(pal).toHaveAttribute('data-pose', 'focus');
  await expect(app.locator('.barpal [data-kind=cat]')).toBeVisible();
  await app.locator('.focuscard').getByRole('button', { name: 'Stop' }).click();
  await expect(pal).toHaveAttribute('data-pose', 'idle');
  await settings(app, 'Progress');
  await app.getByRole('switch', { name: 'Progress features' }).uncheck();
  await nav(app, 'Today');
  await expect(app.locator('[data-kind]')).toHaveCount(0);
});
