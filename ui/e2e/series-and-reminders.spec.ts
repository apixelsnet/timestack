// Times of a repeating item changed alone or with the later ones, reminders of an item's own,
// breaks after a focus, and the unread count on the taskbar icon (docs/features/20-event-editing-and-quick-add.md,
// 22-focus-timer.md, 26-reminders.md, 28-taskbar-and-widgets.md).
import type { Page } from '@playwright/test';
import type { Item } from '../src/lib/types';
import { test, expect, nav, seed, settings, settled } from './fixtures';
import { changeAll, split, without } from '../src/lib/backend/series';
import { ruleDays } from '../src/lib/recur';
import { badgeText } from '../src/lib/badge';

const toast = (app: Page) => app.locator('.toast:not([inert])');
const card = (app: Page, title: string) => app.locator('.ev', { hasText: title });
const GYM = { kind: 'event' as const, title: 'Cello', date: '2026-11-23', start: 915, end: 945, repeat: 'FREQ=DAILY', space: 'life', guests: [] };

/** The week as the calendar has it: the days (of the month) that show an item, with its time. */
const week = (app: Page, title: string) => app.evaluate((name) => {
  const { items } = (globalThis as unknown as { __timestack: { items: Item[] } }).__timestack;
  return items.filter((i) => i.title === name && i.date >= '2026-11-23' && i.date <= '2026-11-29').map((i) => `${i.date.slice(8)} ${i.start}`);
}, title);
async function open(app: Page, title: string, nth: number) {
  await nav(app, 'Calendar');
  await card(app, title).nth(nth).click();
  await app.locator('.detail').getByRole('button', { name: 'Edit', exact: true }).click();
  return app.getByRole('dialog', { name: 'Edit event' });
}

test('some times of a repeating item change as in the Rust store', () => {
  const master = { id: 'w', title: 'Water', date: '2026-11-02', endDate: null, repeat: 'FREQ=WEEKLY;BYDAY=MO;COUNT=10', done: false,
    doneOn: ['2026-11-09', '2026-11-30'], skip: ['2026-11-16', '2026-12-07'], series: null } as unknown as Item;
  const time = (day: string): Item => ({ ...master, id: `w@${day}`, series: 'w', date: day, done: !!master.doneOn?.includes(day), doneOn: [] });
  const days = (it: Item) => ruleDays(it.repeat ?? '', it.date, it.date, '2027-12-31', it.skip);
  const day = '2026-11-23';
  const one = split(master, day, { ...time(day), date: '2026-11-24' }, 'one', 'new');
  expect(days(one.kept as Item)).toHaveLength(7);
  expect(one.changed).toMatchObject({ id: 'new', date: '2026-11-24', repeat: null, series: null, skip: [] });
  const rest = split(master, day, { ...time(day), date: '2026-11-24', repeat: 'FREQ=WEEKLY;BYDAY=TU' }, 'following', 'new');
  expect(days(rest.kept as Item)).toEqual(['2026-11-02', '2026-11-09']);
  expect(rest.changed).toMatchObject({ id: 'new', date: '2026-11-24', doneOn: ['2026-12-01'], skip: ['2026-12-08'] });
  expect(split(master, day, time(day), 'following', 'new').changed.repeat, 'ten in all').toBe('FREQ=WEEKLY;BYDAY=MO;COUNT=7');
  expect(split(master, '2026-11-02', time('2026-11-02'), 'following', 'new')).toEqual({ kept: null, changed: master });
  expect(changeAll(without(master, day, 'one') as Item, day, time(day)), 'left out, and there again').toEqual(master);
});

test('one time of a repeating event is moved alone, and Undo puts it back', async ({ app }) => {
  await seed(app, [GYM]);
  await nav(app, 'Calendar');
  await expect.poll(() => week(app, 'Cello')).toEqual(['23 915', '24 915', '25 915', '26 915', '27 915', '28 915', '29 915']);
  const at = card(app, 'Cello').nth(2);
  await at.scrollIntoViewIfNeeded();
  await settled(app);
  const box = (await at.boundingBox())!;
  await app.mouse.move(box.x + 20, box.y + 12);
  await app.mouse.down();
  await app.mouse.move(box.x + 20, box.y - 20, { steps: 4 });
  await app.mouse.up();
  await expect(toast(app)).toContainText('Moved “Cello” to Wed, Nov 25');
  const moved = await week(app, 'Cello');
  expect(moved.filter((x) => x.endsWith(' 915')), 'the others stay').toHaveLength(6);
  expect(moved.filter((x) => x.startsWith('25 '))).toHaveLength(1);
  expect(moved).not.toContain('25 915');
  await toast(app).getByRole('button', { name: 'Undo' }).click();
  await expect.poll(() => week(app, 'Cello')).toEqual(['23 915', '24 915', '25 915', '26 915', '27 915', '28 915', '29 915']);
});

test('the editor changes one time, this and the later ones, or all', async ({ app }) => {
  await seed(app, [GYM]);
  let ed = await open(app, 'Cello', 1);
  await expect(ed.getByRole('button', { name: 'This event', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(ed.getByLabel('Repeat')).toHaveCount(0);
  await ed.getByLabel('Title').fill('Yoga');
  await ed.getByRole('button', { name: 'Save changes' }).click();
  await expect.poll(() => week(app, 'Yoga')).toEqual(['24 915']);
  await expect(app.locator('.detail h4')).toHaveText('Yoga');
  // Ctrl+Z takes a change to one time back too.
  await app.keyboard.press('Control+z');
  await expect.poll(() => week(app, 'Yoga')).toEqual([]);
  await expect.poll(async () => (await week(app, 'Cello')).length).toBe(7);

  ed = await open(app, 'Cello', 3);
  await ed.getByRole('button', { name: 'This and later', exact: true }).click();
  await expect(ed.getByLabel('Repeat').locator('option', { hasText: 'Does not repeat' })).toHaveCount(0);
  await ed.getByLabel('Title').fill('Swim');
  await ed.getByRole('button', { name: 'Save changes' }).click();
  await expect(toast(app)).toContainText('Changed “Swim” from Thu, Nov 26 on.');
  await expect.poll(() => week(app, 'Swim')).toEqual(['26 915', '27 915', '28 915', '29 915']);
  await expect.poll(() => week(app, 'Cello')).toEqual(['23 915', '24 915', '25 915']);
  await expect(app.locator('.detail h4')).toHaveText('Swim');

  ed = await open(app, 'Cello', 1);
  await ed.getByRole('button', { name: 'All events', exact: true }).click();
  await ed.getByLabel('Title').fill('Run');
  await ed.getByRole('button', { name: 'Save changes' }).click();
  await expect(toast(app)).toContainText('Changed every “Run”.');
  await expect.poll(() => week(app, 'Run')).toEqual(['23 915', '24 915', '25 915']);
});

test('one time is deleted with Undo, or with the later ones', async ({ app }) => {
  await seed(app, [GYM]);
  await nav(app, 'Calendar');
  const ask = async (nth: number, button: string) => {
    await card(app, 'Cello').nth(nth).click();
    await app.locator('.detail').getByRole('button', { name: 'Delete', exact: true }).click();
    await app.getByRole('dialog', { name: 'Delete a repeating event' }).getByRole('button', { name: button, exact: true }).click();
  };
  await ask(1, 'This time');
  await expect.poll(async () => (await week(app, 'Cello')).length).toBe(6);
  await toast(app).getByRole('button', { name: 'Undo' }).click();
  await expect.poll(async () => (await week(app, 'Cello')).length).toBe(7);
  await ask(4, 'This and later');
  await expect(toast(app)).toContainText('Deleted “Cello” from Fri, Nov 27 on.');
  await expect.poll(() => week(app, 'Cello')).toEqual(['23 915', '24 915', '25 915', '26 915']);
  await ask(0, 'Every time');
  await expect.poll(() => week(app, 'Cello')).toEqual([]);
});

test('moving open tasks to tomorrow moves one day of a repeating task', async ({ app }) => {
  await seed(app, [{ kind: 'task', title: 'Stretch', date: '2026-11-20', repeat: 'FREQ=DAILY', space: 'life' }]);
  await app.evaluate(async () => { const s = (globalThis as unknown as { __timestack: { now: number } }).__timestack; s.now = 21 * 60; });
  const count = (day: string) => app.evaluate((d) => (globalThis as unknown as { __timestack: { items: Item[] } }).__timestack.items.filter((i) => i.title === 'Stretch' && i.date === d).length, day);
  await app.getByRole('button', { name: /to tomorrow$/i }).click();
  await expect(toast(app)).toContainText('to tomorrow.');
  expect([await count('2026-11-24'), await count('2026-11-25'), await count('2026-11-26')]).toEqual([0, 2, 1]);
});

test('an event has a reminder of its own', async ({ app }) => {
  await seed(app, [{ ...GYM, title: 'Dentist', date: '2026-11-25', repeat: null }]);
  let ed = await open(app, 'Dentist', 0);
  const remind = ed.getByLabel('Reminder');
  await expect(remind.locator('option:checked')).toHaveText('As in Settings (10 minutes before)');
  await expect(app.locator('.detail', { hasText: 'Reminder' })).toHaveCount(0);
  await remind.selectOption({ label: '1 day before' });
  await ed.getByRole('button', { name: 'Save changes' }).click();
  await expect(app.locator('.detail')).toContainText('1 day before');
  // Without a time it counts from 9:00 of the day; one that is not offered there goes.
  ed = await open(app, 'Dentist', 0);
  await ed.getByLabel('All day').check();
  await expect(ed.getByLabel('Reminder').locator('option:checked')).toHaveText('1 day before, at 09:00');
  await expect(ed.getByLabel('Reminder').locator('option').first()).toHaveText('None');
  await ed.getByLabel('All day').uncheck();
  await ed.getByLabel('Reminder').selectOption({ label: '15 minutes before' });
  await ed.getByLabel('All day').check();
  await expect(ed.getByLabel('Reminder').locator('option:checked')).toHaveText('None');
  await ed.getByLabel('All day').uncheck();
  await ed.getByLabel('Reminder').selectOption({ label: 'Never' });
  await ed.getByRole('button', { name: 'Save changes' }).click();
  await expect(app.locator('.detail .row', { hasText: 'Reminder' })).toContainText('Never');
});

test('a focus that ended offers a break, which is timed and not recorded', async ({ app }) => {
  const focus = app.locator('.focuscard');
  const sessions = () => app.evaluate(() => (globalThis as unknown as { __timestack: { focusSessions: unknown[] } }).__timestack.focusSessions.length);
  const before = await sessions();
  await focus.getByRole('button', { name: '50 min' }).click();
  await focus.getByRole('button', { name: 'Start', exact: true }).click();
  await app.clock.runFor(50 * 60_000 + 1000);
  await expect(toast(app)).toContainText('Focus done: 50 minutes.');
  expect(await sessions()).toBe(before + 1);
  await expect(focus.getByRole('button', { name: '10-minute break' })).toBeVisible();
  await toast(app).getByRole('button', { name: '10-minute break' }).click();
  await expect(focus.locator('h3')).toHaveText('Break');
  await expect(app.locator('.focuspill')).toContainText('Break');
  await app.reload();
  await expect(focus.locator('h3'), 'it goes on').toHaveText('Break');
  await app.clock.runFor(10 * 60_000 + 1000);
  await expect(toast(app)).toContainText('Break over. Ready to focus again?');
  expect(await sessions(), 'a break does not count').toBe(before + 1);
  await toast(app).getByRole('button', { name: 'Start focus' }).click();
  await expect(focus.locator('h3')).toHaveText('Focus');
  await expect(focus.getByRole('button', { name: 'Stop' })).toBeVisible();
});

test('the taskbar icon has the unread count of Mail, unless that is off', async ({ app }) => {
  expect([1, 42, 99, 100, 5000].map(badgeText)).toEqual(['1', '42', '99', '99+', '99+']);
  const shown = () => app.evaluate(() => (globalThis as unknown as { __timestackBadge?: number }).__timestackBadge ?? -1);
  const mail = () => app.evaluate(() => (globalThis as unknown as { __timestack: { mail: { counts: Record<string, number> } } }).__timestack.mail.counts.inbox);
  await expect.poll(shown).toBeGreaterThan(0);
  expect(await shown()).toBe(await mail());
  await settings(app, 'General');
  await app.getByRole('switch', { name: 'Unread email on the icon' }).uncheck();
  await expect.poll(shown).toBe(0);
  await expect(app.getByRole('switch', { name: 'Focus timer on the icon' })).toBeChecked();
});
