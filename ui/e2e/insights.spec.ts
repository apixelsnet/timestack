import { test, expect, nav, seed, settled } from './fixtures';
import { trends, weekInsights } from '../src/lib/insights';
import type { Item } from '../src/lib/types';
import { fmtDur } from '../src/lib/time';

const item = (p: Partial<Item>): Item => ({
  id: Math.random().toString(36), kind: 'event', title: 'x', calendar: 'local', space: 'work', date: '2026-11-24', endDate: null, start: 600, end: 660, icon: 'cal',
  location: '', notes: '', tags: [], done: false, estimate: null, fromEmail: false, updated: 0, repeat: null, skip: [], series: null, remote: null, ...p,
});

test('week numbers come from the items', () => {
  const items = [
    item({ date: '2026-11-23', start: 540, end: 660, icon: 'meet' }), // Mon 2 h meeting, over
    item({ date: '2026-11-24', start: 600, end: 630 }), // Tue 30 min, over at 10:40
    item({ date: '2026-11-24', start: 720, end: 780, icon: 'meet' }), // Tue 1 h meeting, later
    item({ date: '2026-11-26', start: 540, end: 600, space: 'life' }), // Thu life 1 h
    item({ date: '2026-11-26', start: 600, end: 660, notes: 'Held by TimeStack' }), // hold: ignored
    item({ date: '2026-11-30', start: 540, end: 600 }), // next week
    item({ kind: 'task', date: '2026-11-20', start: null, end: null }), // overdue
    item({ kind: 'task', date: '2026-11-24', start: null, end: null, done: true }),
    item({ kind: 'task', date: '2026-11-25', start: null, end: null }),
  ];
  const w = weekInsights({
    items, habits: [{ id: 'h', title: 'Run', space: 'life', perWeek: 3, minutes: 30, done: ['2026-11-23', '2026-11-24', '2026-11-16'] }],
    spaces: [{ id: 'work', name: 'Work', goalHours: 30 } as never, { id: 'life', name: 'Life', goalHours: 0 } as never],
    focusLog: { '2026-11-22': 25, '2026-11-23': 50, '2026-11-24': 25, '2026-11-25': 99 },
    spaceOf: (it) => it.space ?? '', weekStart: '2026-11-23', today: '2026-11-24', now: 640,
  });
  expect(w.spaces[0]).toEqual({ id: 'work', name: 'Work', planned: 210, done: 150 });
  expect(w.spaces[1]).toMatchObject({ planned: 60, done: 0 });
  expect([w.focusTotal, w.focusStreak]).toEqual([75, 3]);
  expect(w.meetings).toEqual({ count: 2, minutes: 180, byDay: [120, 60, 0, 0, 0, 0, 0], busiest: { day: '2026-11-23', minutes: 120 } });
  expect([w.tasks.done, w.tasks.open, w.tasks.overdue.length]).toEqual([1, 1, 1]);
  expect(w.habits[0].done).toBe(2);
});

test('Insights shows the week the items make, and moves overdue tasks', async ({ app }) => {
  await nav(app, 'Insights');
  await expect(app.locator('.ins h2')).toHaveText('Insights');
  await expect(app.locator('.ins .sub')).toHaveText('Week of Nov 23 to Nov 29');
  const items = await app.evaluate(() => { const s = (globalThis as unknown as { __timestack: { items: Item[]; calendars: { id: string; space: string | null }[] } }).__timestack; return JSON.parse(JSON.stringify({ items: s.items, calendars: s.calendars })); });
  const sp = (it: Item) => it.space ?? items.calendars.find((c: { id: string }) => c.id === it.calendar)?.space ?? '';
  const work = (items.items as Item[]).filter((it) => sp(it) === 'work' && it.start !== null && it.kind !== 'task' && it.date >= '2026-11-23' && it.date <= '2026-11-29');
  const planned = work.reduce((a, it) => a + ((it.end ?? 0) - (it.start ?? 0)), 0);
  const fmt = (m: number) => (m ? fmtDur(m) : '0 h');
  await expect(app.locator('[data-space=work] .num small')).toContainText(`of ${fmt(planned)}`);
  await expect(app.locator('.rv')).toContainText(`Work: ${fmt(planned)} planned`);
  await app.getByRole('button', { name: 'Previous week' }).click();
  await expect(app.locator('.ins .sub')).toHaveText('Week of Nov 16 to Nov 22');
  await app.getByRole('button', { name: 'This week' }).click();
  const overdue = app.locator('.od li').first();
  if (await overdue.count()) {
    const title = (await overdue.locator('.tt').textContent()) ?? '';
    await overdue.getByRole('button', { name: 'Move to today' }).click();
    await expect(app.locator('.toast:not([inert])')).toContainText(`Moved “${title}” to today.`);
    await expect(app.locator('.od li', { hasText: title })).toHaveCount(0);
  }
});

test('jump list tasks open the right place', async ({ app }) => {
  const run = (cmd: string) => app.evaluate((c) => (globalThis as unknown as { __timestackRun: (c: string) => void }).__timestackRun(c), cmd);
  await run('new-event');
  await expect(app.locator('#edT')).toHaveText('New event');
  await app.keyboard.press('Escape');
  await run('new-mail');
  await expect(app.locator('#cTo')).toBeVisible();
  await app.getByRole('button', { name: 'Discard' }).click();
  await run('focus');
  await expect(app.locator('.focuspill')).toBeVisible();
  await expect(app.locator('.rail .nav[aria-current=page]')).toContainText('Today');
});

test('trends put the weeks side by side, and compare the later half with the one before', () => {
  const hour = (date: string, n: number, p: Partial<Item> = {}) => item({ date, start: 540, end: 540 + 60 * n, ...p });
  const t = trends({
    items: [
      hour('2026-10-26', 1), hour('2026-11-02', 2), hour('2026-11-09', 4, { icon: 'meet' }), hour('2026-11-16', 6), hour('2026-11-18', 1, { space: 'life' }), hour('2026-11-25', 9),
      hour('2026-10-25', 8), // the week before the span
      item({ kind: 'task', date: '2026-11-17', start: null, end: null, done: true }),
    ],
    habits: [{ id: 'h', title: 'Run', space: 'life', perWeek: 3, minutes: 30, done: ['2026-11-03', '2026-11-10', '2026-11-11', '2026-11-24'] }],
    spaces: [{ id: 'work', name: 'Work' } as never, { id: 'life', name: 'Life' } as never, { id: 'empty', name: 'Empty' } as never],
    focusLog: { '2026-10-27': 25, '2026-11-17': 50, '2026-11-24': 90 },
    spaceOf: (it) => it.space ?? '', today: '2026-11-24', now: 640,
  }, 4, '2026-11-23');
  expect(t.weeks).toEqual(['2026-10-26', '2026-11-02', '2026-11-09', '2026-11-16', '2026-11-23']);
  // This week is shown and not averaged: (60 + 120 + 240 + 420) / 4, and (240 + 420 - 60 - 120) / 2.
  expect(t.time).toEqual({ values: [60, 120, 240, 420, 540], average: 210, change: 240 });
  expect(t.meetings.values).toEqual([0, 0, 240, 0, 0]);
  expect(t.focus).toEqual({ values: [25, 0, 0, 50, 90], average: 18.75, change: 12.5 });
  expect([t.tasks.values, t.habits.values]).toEqual([[0, 0, 0, 1, 0], [0, 1, 2, 0, 1]]);
  expect(t.spaces.map((s) => [s.id, s.line.values])).toEqual([['work', [60, 120, 240, 360, 540]], ['life', [0, 0, 0, 60, 0]]]);
  expect(t.later).toBe(2);
});

test('Trends shows a week under the pointer in every chart, opens it, and has a table', async ({ app }) => {
  await seed(app, [
    { kind: 'event', title: 'Old review', date: '2026-10-08', start: 600, end: 780, space: 'work', icon: 'meet' },
    { kind: 'task', title: 'Old task', date: '2026-10-09', space: 'work', done: true },
  ]);
  await nav(app, 'Insights');
  const card = app.locator('.card.trend'), chart = (id: string) => card.locator(`[data-trend=${id}]`);
  await expect(chart('time').locator('.col')).toHaveCount(9);
  await expect(chart('meetings').locator('figcaption')).toContainText('a week on average');
  await settled(app);
  await chart('time').locator('[data-week="2026-10-05"]').hover();
  await expect(chart('time').locator('figcaption')).toHaveText(/Time in events\s*3 h\s*Week of Oct 5/);
  await expect(chart('meetings').locator('figcaption b')).toHaveText('3 h');
  await expect(chart('tasks').locator('figcaption b')).toHaveText('1');
  await chart('time').locator('[data-week="2026-10-05"]').click();
  await expect(app.locator('.ins .sub')).toHaveText('Week of Oct 5 to Oct 11');
  await expect(app.locator('.ins [data-k=meetings]')).toHaveText('3 h');
  await expect(chart('time').locator('.col.on')).toHaveAttribute('data-week', '2026-10-05');

  await card.getByRole('button', { name: '12 weeks' }).click();
  await expect(chart('time').locator('.col')).toHaveCount(13);
  await card.getByRole('button', { name: 'Show as a table' }).click();
  await expect(card.locator('tbody tr')).toHaveCount(13);
  await expect(card.getByRole('row', { name: /^Week of Oct 5/ })).toContainText('3 h');
  await expect(card.locator('tfoot')).toContainText('Average');
  await card.getByRole('button', { name: 'This week' }).focus();
  await app.keyboard.press('Enter');
  await expect(app.locator('.ins .sub')).toHaveText('Week of Nov 23 to Nov 29');
  await app.reload();
  await nav(app, 'Insights');
  await expect(card.getByRole('button', { name: '12 weeks' }), 'the span is kept').toHaveAttribute('aria-pressed', 'true');
});

test('Trends fits a narrow window', async ({ app }) => {
  await app.setViewportSize({ width: 560, height: 700 });
  await nav(app, 'Insights');
  await app.locator('.card.trend .col').first().waitFor();
  expect(await app.evaluate(() => { const e = document.querySelector('.ins')!; return e.scrollWidth <= e.clientWidth; })).toBe(true);
});
