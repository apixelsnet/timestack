// Overdue tasks on Today, a focus timer that outlives the window, the whole day in the calendar,
// older weeks in Insights, forgiving search in the palette, and the accent color of Windows
// (docs/features/07, 08, 11, 12, 21 and 27).
import type { Page } from '@playwright/test';
import type { FocusSession, Item } from '../src/lib/types';
import { test, expect, nav, settings, settled } from './fixtures';

const KEY = 'timestack-sample-v6';
type Db = { items: Item[]; focus: FocusSession[] };

/** Adds items to the sample data and loads the window again. `base` is a task or event to copy. */
async function seed(app: Page, items: (Partial<Item> & { kind: 'task' | 'event' })[]) {
  await settings(app, 'Storage');
  await app.getByLabel('Download attachments').selectOption('all');
  await app.clock.runFor(1000);
  await app.evaluate(([key, list]) => {
    const db = JSON.parse(localStorage.getItem(key as string) ?? 'null') as Db;
    (list as Partial<Item>[]).forEach((x, i) => {
      const base = db.items.find((it) => it.kind === x.kind && !it.done) as Item;
      db.items.push({ ...base, id: `seed${i}`, start: null, end: null, done: false, repeat: null, remote: null, notes: '', location: '', fromEmail: false, ...x } as Item);
    });
    localStorage.setItem(key as string, JSON.stringify(db));
  }, [KEY, items] as const);
  await app.reload();
  await expect(app.locator('.app')).toBeVisible();
}
const toast = (app: Page) => app.locator('.toast:not([inert])');

test('Today shows tasks of earlier days, moves them to today and takes it back', async ({ app }) => {
  await expect(app.locator('.late')).toHaveCount(0);
  await seed(app, [
    { kind: 'task', title: 'Older one', date: '2026-10-02' }, { kind: 'task', title: 'Older two', date: '2026-11-20', start: 540, end: 570 },
    { kind: 'task', title: 'Older three', date: '2026-11-21' }, { kind: 'task', title: 'Older four', date: '2026-11-23' },
  ]);
  const late = app.locator('.late');
  // The oldest is weeks back, outside what the calendar has read.
  await expect(late.locator('.laterow')).toHaveCount(3);
  await late.getByRole('button', { name: 'Show all 4' }).click();
  await expect(late.locator('.laterow')).toHaveCount(4);
  await expect(late).toContainText('Older one');

  await late.getByRole('button', { name: 'Move to today: Older two' }).click();
  await expect(toast(app)).toContainText('Moved “Older two” to today.');
  await expect(late.locator('.laterow')).toHaveCount(3);
  await expect(app.locator('.task', { hasText: 'Older two' })).toHaveCount(1);
  await toast(app).getByRole('button', { name: 'Undo' }).click();
  await expect(late.locator('.laterow', { hasText: 'Older two' })).toHaveCount(1);

  await late.locator('.laterow', { hasText: 'Older one' }).locator('.task').click();
  await expect(toast(app)).toContainText('Checked off “Older one”.');
  await expect(late.locator('.laterow', { hasText: 'Older one' })).toHaveCount(0);

  await late.getByRole('button', { name: 'Move all to today' }).click();
  await expect(toast(app)).toContainText('Moved 3 tasks to today.');
  await expect(late).toHaveCount(0);
  const dates = await app.evaluate((key) => (JSON.parse(localStorage.getItem(key) ?? '{}') as Db).items.filter((i) => i.id.startsWith('seed') && !i.done).map((i) => i.date), KEY);
  expect(dates).toEqual(['2026-11-24', '2026-11-24', '2026-11-24']);
});

test('a running focus timer is still there after the window is loaded again, and is recorded once at its end', async ({ app }) => {
  await app.locator('.focuscard').getByRole('button', { name: 'Start' }).click();
  await app.clock.runFor(5 * 60_000);
  await expect(app.locator('.fbig b')).toHaveText('20:00');
  await app.reload();
  await expect(app.locator('.fbig b')).toHaveText('20:00');
  await app.getByRole('button', { name: 'Pause' }).click();
  await app.reload();
  await app.clock.runFor(60_000);
  await expect(app.locator('.fbig b')).toHaveText('20:00');
  await app.getByRole('button', { name: 'Resume' }).click();
  await app.clock.runFor(21 * 60_000);
  await expect(app.locator('.fbig b')).toHaveCount(0);
  const kept = await app.evaluate((key) => (JSON.parse(localStorage.getItem(key) ?? '{}') as Db).focus.filter((f) => f.date === '2026-11-24'), KEY);
  expect(kept).toEqual([expect.objectContaining({ minutes: 25, start: 640, finished: true })]);
  await expect(app.locator('.win', { hasText: 'focus time' })).toContainText('25 m');
});

test('the calendar has the whole day, opens at 7:00 and keeps the days in sight', async ({ app }) => {
  await seed(app, [{ kind: 'event', title: 'Night train', date: '2026-11-26', start: 90, end: 150 }]);
  await nav(app, 'Calendar');
  await settled(app);
  const body = app.locator('.calbody'), top = async (sel: string) => (await app.locator(sel).first().boundingBox())?.y ?? 0;
  // It opens at the first event of the week when that is before 7:00.
  const night = app.locator('.dcol button.ev', { hasText: 'Night train' });
  await expect(night).toBeInViewport();
  await expect(app.locator('.hr').first()).toHaveText('01:00');
  await expect(app.locator('.hr').last()).toHaveText('23:00');
  const head = await top('.dh');
  await body.evaluate((el) => el.scrollTo({ top: el.scrollHeight }));
  expect(await top('.dh')).toBe(head);
  await expect(night).not.toBeInViewport();
  // Another week keeps the hour that was on screen; Today comes back to the time now.
  const at = await body.evaluate((el) => { el.scrollTo({ top: 300 }); return el.scrollTop; });
  await app.getByRole('button', { name: 'Next' }).click();
  await settled(app);
  expect(await body.evaluate((el) => el.scrollTop)).toBe(at);
  await body.evaluate((el) => el.scrollTo({ top: 0 }));
  await app.locator('div.bar').getByRole('button', { name: 'Today' }).click();
  await expect(app.locator('.now')).toBeInViewport();
});

test('without an early event the calendar opens at 7:00, and clicking an all-day item does not move it', async ({ app }) => {
  await nav(app, 'Calendar');
  await settled(app);
  const at = () => app.locator('.calbody').evaluate((el) => el.scrollTop);
  const start = await at();
  expect(Math.round((start + 8) / 46)).toBe(7);
  await app.locator('.ad button.ev', { hasText: 'Pay rent' }).click();
  await expect(app.locator('.detail h4')).toHaveText('Pay rent');
  expect(await at()).toBe(start);
  // The details stand beside the days, under the bar: the bar's own buttons stay in reach.
  const [pane, days, bar] = [await app.locator('.detail').boundingBox(), await app.locator('.calbody').boundingBox(), await app.locator('div.bar').boundingBox()];
  expect(pane && days && days.x + days.width <= pane.x + 1).toBe(true);
  expect(pane && bar && pane.y >= bar.y + bar.height).toBe(true);
  await app.getByRole('button', { name: 'New event' }).click();
  await expect(app.locator('#edT')).toHaveText('New event');
});

test('an item opened from elsewhere is scrolled to, and a stack shows whole lines', async ({ app }) => {
  await seed(app, [{ kind: 'event', title: 'Late show', date: '2026-11-26', start: 1380, end: 1430 }]);
  await app.keyboard.press('Control+k');
  await app.locator('.palette.cmd input').fill('late show');
  await app.locator('.ci', { hasText: 'Late show' }).click();
  await expect(app.locator('.detail h4')).toHaveText('Late show');
  await expect(app.locator('.dcol button.ev', { hasText: 'Late show' })).toBeInViewport();
  const cut = await app.evaluate(() => [...document.querySelectorAll('.stackcard')].flatMap((card) => {
    const r = card.getBoundingClientRect();
    return [...card.querySelectorAll('span span, .n')].filter((s) => s.getBoundingClientRect().bottom > r.bottom).map((s) => s.textContent);
  }));
  expect(cut).toEqual([]);
  await expect(app.locator('.stackcard').first()).toContainText('1:1 with Priya');
});

test('Insights reads a week the calendar never showed', async ({ app }) => {
  await seed(app, [{ kind: 'event', title: 'Long ago', date: '2026-08-05', start: 600, end: 720, space: 'studio' }]);
  await nav(app, 'Insights');
  for (let i = 0; i < 16; i++) await app.getByRole('button', { name: 'Previous week' }).click();
  await expect(app.locator('.ins .sub')).toHaveText('Week of Aug 3 to Aug 9');
  await expect(app.locator('[data-space=studio] .num small')).toContainText('of 2 h');
});

test('the palette takes words in any order and forgives a typo', async ({ app }) => {
  const open = async (text: string) => { await app.keyboard.press('Control+k'); await app.locator('.palette.cmd input').fill(text); };
  await open('calendar go');
  await expect(app.locator('.ci').first()).toContainText('Go to Calendar');
  await app.locator('.palette.cmd input').fill('isnights');
  await expect(app.locator('.ci').first()).toContainText('Go to Insights');
  await app.keyboard.press('Enter');
  await expect(app.locator('.ins h2')).toHaveText('Insights');
  await open('agenda view');
  await app.keyboard.press('Enter');
  await expect(app.locator('.ag')).toBeVisible();
});

test('quick add shows how something repeats, and adds it so', async ({ app }) => {
  await app.keyboard.press('n');
  await app.locator('#pin').fill('yoga every tue 7-8am');
  await expect(app.locator('.pv')).toContainText('07:00–08:00');
  await expect(app.locator('.pv .rep')).toHaveText('Every week on Tuesday');
  await app.keyboard.press('Enter');
  await expect(toast(app)).toContainText('Added “yoga”');
  const rule = await app.evaluate((key) => (JSON.parse(localStorage.getItem(key) ?? '{}') as Db).items.find((i) => i.title === 'yoga')?.repeat, KEY);
  expect(rule).toContain('FREQ=WEEKLY');
});

test('the accent color can follow Windows', async ({ app }) => {
  await settings(app, 'Appearance');
  const accent = () => app.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--accent').trim());
  const before = await accent();
  await app.getByRole('button', { name: 'Match Windows' }).click();
  await expect.poll(accent).toBe('#5B2A86');
  await app.clock.runFor(1000);
  await app.reload();
  await expect.poll(accent).toBe('#5B2A86');
  await settings(app, 'Appearance');
  await app.getByRole('button', { name: 'Windows blue' }).click();
  await expect.poll(accent).toBe(before);
});

test('a contrast theme still shows what is selected', async ({ app }) => {
  await app.emulateMedia({ forcedColors: 'active' });
  await nav(app, 'Calendar');
  await settled(app);
  const paint = (sel: string, pseudo?: string) => app.locator(sel).first().evaluate((el, p) => getComputedStyle(el, p ?? null).backgroundColor, pseudo);
  const canvas = await paint('.calbody');
  expect(await paint('.nav[aria-current="page"]', '::before')).not.toBe(canvas);
  expect(await paint('.bar .seg button[aria-pressed="true"]')).not.toBe(await paint('.bar .seg button[aria-pressed="false"]'));
  expect(await paint('.dh.today .d b')).not.toBe(canvas);
  expect(await paint('.now')).not.toBe(canvas);
});
