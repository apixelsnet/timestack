// The Tasks page: every open task by when it is due, adding one, and those done
// (docs/features/21-tasks.md).
import type { Page } from '@playwright/test';
import type { Item } from '../src/lib/types';
import { test, expect, nav, seed, settings } from './fixtures';
import { groupTasks, nextTime } from '../src/lib/tasks';

const group = (app: Page, name: string) => app.getByRole('region', { name, exact: true });
const toast = (app: Page) => app.locator('.toast:not([inert])');
const task = (x: Partial<Item>) => ({ id: x.title, kind: 'task', done: false, start: null, end: null, endDate: null, repeat: null, skip: [], notes: '', ...x }) as Item;

test('tasks go in groups by day, and a repeating one shows its next open day', () => {
  const today = '2026-11-24';
  const g = groupTasks([
    task({ title: 'late', date: '2026-11-20' }), task({ title: 'later still', date: '2026-10-01' }), task({ title: 'at nine', date: today, start: 540 }), task({ title: 'any time', date: today }),
    task({ title: 'tomorrow', date: '2026-11-25' }), task({ title: 'in a week', date: '2026-12-01' }), task({ title: 'far', date: '2027-03-01' }),
    task({ title: 'over days', date: '2026-11-22', endDate: '2026-11-26' }), task({ title: 'held', date: today, notes: 'Held by TimeStack' }), task({ title: 'done', date: today, done: true }),
    task({ title: 'weekly', date: '2026-10-05', repeat: 'FREQ=WEEKLY;BYDAY=MO' }),
  ], today);
  expect(Object.fromEntries(Object.entries(g).map(([k, v]) => [k, v.map((x) => x.title)]))).toEqual({
    overdue: ['late', 'later still'], today: ['over days', 'any time', 'at nine'], tomorrow: ['tomorrow'], week: ['weekly', 'in a week'], later: ['far'] });
  const daily = task({ id: 'd', title: 'daily', date: '2026-11-01', repeat: 'FREQ=DAILY', doneOn: [today], skip: ['2026-11-25'] });
  expect(nextTime(daily, today)).toMatchObject({ id: 'd@2026-11-26', series: 'd', date: '2026-11-26' });
  expect(nextTime({ ...daily, repeat: 'FREQ=DAILY;UNTIL=20261120' }, today), 'its last day has passed').toBeNull();
});

test('the page lists open tasks by day, for the space shown, and changes them', async ({ app }) => {
  await seed(app, [
    { kind: 'task', title: 'Old invoice', date: '2026-09-02', space: 'work' }, { kind: 'task', title: 'Old form', date: '2026-11-20', space: 'life' },
    { kind: 'task', title: 'Renew passport', date: '2027-02-01', space: 'life', estimate: 30 },
  ]);
  await nav(app, 'Tasks');
  await expect(app.locator('.tasks .sub')).toHaveText('6 open');
  await expect(group(app, 'Overdue').getByRole('listitem')).toHaveCount(2);
  await expect(group(app, 'Today').getByRole('listitem')).toHaveCount(3);
  await expect(group(app, 'Later')).toContainText('Renew passport');
  await expect(group(app, 'Later')).toContainText('Life · Mon, Feb 1 · 30 m');
  await app.locator('.spc', { hasText: 'Work' }).click();
  await expect(app.locator('.tasks .sub')).toHaveText('2 open');
  await expect(group(app, 'Later')).toHaveCount(0);
  await app.locator('.spc', { hasText: 'All' }).click();

  // Checked off, and taken back.
  await group(app, 'Overdue').getByRole('button', { name: 'Mark done: Old form' }).click();
  await expect(group(app, 'Overdue').getByRole('listitem')).toHaveCount(1);
  await toast(app).getByRole('button', { name: 'Undo' }).click();
  await expect(group(app, 'Overdue').getByRole('listitem')).toHaveCount(2);
  await group(app, 'Overdue').getByRole('button', { name: 'Move all to today' }).click();
  await expect(group(app, 'Overdue')).toHaveCount(0);
  await expect(group(app, 'Today').getByRole('listitem')).toHaveCount(5);
  await group(app, 'Today').getByRole('listitem').filter({ hasText: 'Old form' }).click({ button: 'right' });
  await app.getByRole('menuitem', { name: 'Move to tomorrow' }).click();
  await expect(group(app, 'Tomorrow')).toContainText('Old form');

  // One the calendar has not read opens to be changed, not as a new one.
  await group(app, 'Later').getByRole('button', { name: /^Renew passport/ }).click();
  await expect(app.locator('#edT')).toHaveText('Edit task');
  await app.locator('#ed-title').fill('Renew both passports');
  await app.keyboard.press('Enter');
  await expect(group(app, 'Later')).toContainText('Renew both passports');
  await expect(group(app, 'Later').getByRole('listitem')).toHaveCount(1);
});

test('a task is written in plain words on the page', async ({ app }) => {
  await nav(app, 'Tasks');
  const box = app.getByRole('textbox', { name: 'Add a task' });
  await box.fill('call the bank tomorrow 10am #life');
  await box.press('Enter');
  await expect(group(app, 'Tomorrow')).toContainText('call the bank');
  await expect(group(app, 'Tomorrow')).toContainText('Life · 10:00');
  await expect(box).toHaveValue('');
  await box.fill('task water the plants');
  await app.locator('.tasks').getByRole('button', { name: 'Add', exact: true }).click();
  await expect(group(app, 'Today')).toContainText('water the plants');
  await expect(group(app, 'Today')).not.toContainText('task water');
});

test('one time of a repeating task is done alone', async ({ app }) => {
  await seed(app, [{ kind: 'task', title: 'Water plants', date: '2026-11-02', space: 'life', repeat: 'FREQ=DAILY' }]);
  const today = app.locator('.task', { hasText: 'Water plants' });
  await today.click();
  await expect(today).toHaveAttribute('aria-pressed', 'true');
  await nav(app, 'Tasks');
  await expect(group(app, 'Today')).not.toContainText('Water plants');
  await expect(group(app, 'Tomorrow')).toContainText('Water plants');
  await expect(group(app, 'Tomorrow')).toContainText('Every day');
  await group(app, 'Tomorrow').getByRole('button', { name: 'Mark done: Water plants' }).click();
  await expect(group(app, 'Next 7 days')).toContainText('Water plants');
  await app.getByRole('button', { name: 'Show done tasks' }).click();
  const done = group(app, 'Done');
  await expect(done.getByRole('listitem').filter({ hasText: 'Water plants' })).toHaveCount(2);
  await expect(done.getByRole('listitem').filter({ hasText: 'Book flights' })).toHaveCount(1);
  await done.getByRole('listitem').filter({ hasText: 'Water plants' }).last().getByRole('button', { name: 'Mark not done: Water plants' }).click();
  await expect(done.getByRole('listitem').filter({ hasText: 'Water plants' })).toHaveCount(1);
  await expect(group(app, 'Today')).toContainText('Water plants');
});

test('Tasks can be the page TimeStack opens on, and every page fits the rail of the smallest window', async ({ app }) => {
  await settings(app, 'General');
  await app.getByLabel('Open on').selectOption('tasks');
  await app.clock.runFor(1000);
  await app.reload();
  await expect(app.locator('.tasks h2')).toHaveText('Tasks');
  await app.setViewportSize({ width: 760, height: 520 });
  const over = await app.locator('.rail').evaluate((e) => { const r = e.getBoundingClientRect(); return [...e.querySelectorAll('.nav')].filter((b) => b.getBoundingClientRect().bottom > r.bottom + 0.5).map((b) => b.textContent); });
  expect(over).toEqual([]);
  expect(await app.locator('.rail').evaluate((e) => e.scrollHeight <= e.clientHeight)).toBe(true);
});
