// The calendar's keys, right-click menus, dragging over time, events of several days in Month,
// Ctrl+Z, messages that wait, and the reading pane's toolbar
// (docs/features/08, 11, 12, 14 and 20).
import type { Page } from '@playwright/test';
import type { Item } from '../src/lib/types';
import { test, expect, nav, settings, settled } from './fixtures';
import { weekBars } from '../src/lib/day';

const toast = (app: Page) => app.locator('.toast:not([inert])');
const items = (app: Page) => app.evaluate(() => JSON.parse(JSON.stringify((globalThis as unknown as { __timestack: { items: Item[] } }).__timestack.items)) as Item[]);
const col = (app: Page, day: string) => app.locator(`.dcol[data-day="${day}"]`);
/** A point in a day's column at a time, in the window. */
async function at(app: Page, day: string, minutes: number) {
  const box = await col(app, day).boundingBox();
  if (!box) throw new Error(`${day} does not show`);
  return { x: box.x + box.width / 2, y: box.y + (minutes / 60) * 46 + 2 };
}

test('several days over a week take one bar each, in the first free lane', () => {
  const week = ['2026-11-30', '2026-12-01', '2026-12-02', '2026-12-03', '2026-12-04', '2026-12-05', '2026-12-06'];
  const list = [{ n: 'trip', first: '2026-12-03', last: '2026-12-09' }, { n: 'fair', first: '2026-11-28', last: '2026-12-01' }, { n: 'visit', first: '2026-12-04', last: '2026-12-05' },
    { n: 'one day', first: '2026-12-02', last: '2026-12-02' }, { n: 'long ago', first: '2026-10-01', last: '2026-10-05' }];
  expect(weekBars(week, list, (x) => x).map((b) => [b.x.n, b.from, b.to, b.lane, b.before, b.after])).toEqual([
    ['fair', 0, 1, 0, true, false], ['trip', 3, 6, 0, false, true], ['visit', 4, 5, 1, false, false]]);
});

test('the keys of the calendar change the view and move through time', async ({ app }) => {
  await nav(app, 'Calendar');
  const on = app.locator('.bar .seg button[aria-pressed="true"]');
  for (const [key, view] of [['m', 'Month'], ['a', 'Agenda'], ['d', 'Day'], ['w', 'Week']]) {
    await app.keyboard.press(key);
    await expect(on).toHaveText(view);
  }
  await app.keyboard.press('ArrowRight');
  await expect(app.locator('.dh .d b').first()).toHaveText('30');
  await app.keyboard.press('ArrowLeft');
  await app.keyboard.press('ArrowLeft');
  await expect(app.locator('.dh .d b').first()).toHaveText('16');
  await app.keyboard.press('t');
  await expect(app.locator('.dh.today')).toHaveCount(1);
  // Not while typing.
  await app.locator('.bar input').fill('');
  await app.locator('.bar input').press('m');
  await expect(on).toHaveText('Week');
  await app.locator('.bar input').fill('');
  await app.locator('.bar h2').click();
  await app.keyboard.press('?');
  await expect(app.getByRole('dialog', { name: 'Keyboard shortcuts' }).locator('h4').first()).toHaveText('Calendar');
});

test('dragging over empty time makes an event of that length; a click and Escape make none', async ({ app }) => {
  await nav(app, 'Calendar');
  await settled(app);
  const from = await at(app, '2026-11-26', 11 * 60), to = await at(app, '2026-11-26', 12 * 60 + 40);
  await app.mouse.click(from.x, from.y);
  await expect(app.locator('#edT')).toHaveCount(0);
  await app.mouse.move(from.x, from.y);
  await app.mouse.down();
  await app.mouse.move(to.x, to.y, { steps: 5 });
  await expect(app.locator('.landing')).toHaveText('11:00–12:45');
  await app.keyboard.press('Escape');
  await expect(app.locator('.landing')).toHaveCount(0);
  await app.mouse.up();
  await expect(app.locator('#edT')).toHaveCount(0);
  await app.mouse.move(from.x, from.y);
  await app.mouse.down();
  await app.mouse.move(to.x, to.y, { steps: 5 });
  await app.mouse.up();
  await expect(app.locator('#edT')).toHaveText('New event');
  await app.locator('#ed-title').fill('Workshop');
  await app.keyboard.press('Enter');
  await expect(app.locator('.dcol button.ev', { hasText: 'Workshop' })).toContainText('11:00–12:45');
});

test('a task is dragged from the top onto a time, and Ctrl+Z puts it back', async ({ app }) => {
  await nav(app, 'Calendar');
  await settled(app);
  const task = app.locator('.ad button.ev', { hasText: 'Export stems' }), box = await task.boundingBox(), to = await at(app, '2026-11-25', 13 * 60);
  if (!box) throw new Error('no task');
  await app.mouse.move(box.x + 30, box.y + 8);
  await app.mouse.down();
  await app.mouse.move(to.x, to.y, { steps: 8 });
  await expect(app.locator('.landing')).toHaveText('13:00 Export stems');
  await app.mouse.up();
  await expect(toast(app)).toContainText('Moved “Export stems” to Wed, Nov 25, 13:00.');
  const now = async () => { const it = (await items(app)).find((i) => i.title === 'Export stems'); return [it?.date, it?.start, it?.end]; };
  expect(await now()).toEqual(['2026-11-25', 780, 840]);
  // The click that ends a drag opens nothing.
  await expect(app.locator('.detail')).toHaveCount(0);
  // The message can be gone: Ctrl+Z still takes the change back.
  await app.clock.runFor(8000);
  await expect(toast(app)).toHaveCount(0);
  await app.keyboard.press('Control+z');
  await expect(toast(app)).toContainText('Undone.');
  await expect.poll(now).toEqual(['2026-11-24', null, null]);
  await app.keyboard.press('Control+z');
  await expect(toast(app)).toContainText('Nothing to undo.');
});

test('Undo of a moved event, an edit, and a new event', async ({ app }) => {
  await nav(app, 'Calendar');
  await settled(app);
  const dentist = app.locator('.dcol button.ev', { hasText: 'Dentist' }), box = await dentist.boundingBox();
  if (!box) throw new Error('no event');
  await app.mouse.move(box.x + 20, box.y + 8);
  await app.mouse.down();
  await app.mouse.move(box.x + 20, box.y + 8 - 46, { steps: 5 });
  await app.mouse.up();
  await expect(dentist).toContainText('07:00–08:00');
  await toast(app).getByRole('button', { name: 'Undo' }).click();
  await expect(dentist).toContainText('08:00–09:00');
  await dentist.click();
  await app.locator('.detail').getByRole('button', { name: 'Edit' }).click();
  await app.locator('#ed-title').fill('Dentist (moved)');
  await app.keyboard.press('Enter');
  await expect(app.locator('.detail h4')).toHaveText('Dentist (moved)');
  await app.locator('.bar h2').click();
  await app.keyboard.press('Control+z');
  await expect(app.locator('.detail h4')).toHaveText('Dentist');
  await app.keyboard.press('n');
  await app.locator('#pin').fill('Haircut fri 3pm');
  await app.keyboard.press('Enter');
  await expect(app.locator('.dcol button.ev', { hasText: 'Haircut' })).toHaveCount(1);
  await app.keyboard.press('Control+z');
  await expect(app.locator('.dcol button.ev', { hasText: 'Haircut' })).toHaveCount(0);
});

test('right-click: an event, an empty time, a day, a task and an email', async ({ app }) => {
  const menu = app.getByRole('menu', { name: /^Actions for/ });
  await app.locator('.task', { hasText: 'Pay rent' }).click({ button: 'right' });
  await menu.getByRole('menuitem', { name: 'Move to tomorrow' }).click();
  await expect(toast(app)).toContainText('Moved “Pay rent” to tomorrow.');
  await expect(app.locator('.task', { hasText: 'Pay rent' })).toHaveCount(0);

  await nav(app, 'Calendar');
  await settled(app);
  const dentist = app.locator('.dcol button.ev', { hasText: 'Dentist' });
  // From the keyboard too: the arrows move, Escape closes it and the event has the focus again.
  await dentist.focus();
  await dentist.dispatchEvent('contextmenu', { clientX: 700, clientY: 400, bubbles: true });
  await expect(menu.getByRole('menuitem').first()).toBeFocused();
  await app.keyboard.press('End');
  await expect(menu.getByRole('menuitem', { name: 'Delete' })).toBeFocused();
  await app.keyboard.press('Escape');
  await expect(menu).toHaveCount(0);
  await expect(dentist).toBeFocused();
  await dentist.click({ button: 'right' });
  await menu.getByRole('menuitem', { name: 'Duplicate' }).click();
  await expect(app.locator('#ed-title')).toHaveValue('Dentist');
  await app.keyboard.press('Enter');
  await expect.poll(async () => (await items(app)).filter((i) => i.title === 'Dentist').length).toBe(2);

  const free = await at(app, '2026-11-28', 14 * 60);
  await app.mouse.click(free.x, free.y, { button: 'right' });
  await menu.getByRole('menuitem', { name: 'New task at 14:00' }).click();
  await app.locator('#ed-title').fill('Water plants');
  await app.keyboard.press('Enter');
  await expect(app.locator('.dcol button.ev.task', { hasText: 'Water plants' })).toBeVisible();

  await app.keyboard.press('m');
  await app.getByRole('button', { name: /^Thu, Nov 12,/ }).click({ button: 'right' });
  await menu.getByRole('menuitem', { name: 'Open day' }).click();
  await expect(app.locator('.dh .d b')).toHaveText('12');

  await nav(app, 'Mail');
  const mail = app.locator('.msg', { hasText: 'Lunch on Friday?' });
  await mail.click({ button: 'right' });
  await menu.getByRole('menuitem', { name: 'Star' }).click();
  await app.locator('.fold', { hasText: 'Starred' }).click();
  await expect(mail).toHaveCount(1);
  await mail.click({ button: 'right' });
  await menu.getByRole('menuitem', { name: 'Reply', exact: false }).first().click();
  await expect(app.locator('#cTo')).toHaveValue(/sam@example\.com/);
});

test('an event of several days is one bar in Month, cut where the week ends', async ({ app }) => {
  await nav(app, 'Calendar');
  await app.keyboard.press('m');
  await settled(app);
  await expect(app.locator('.mc.today'), 'the week of today shows').toBeInViewport({ ratio: 0.95 });
  const bars = app.locator('.mbar', { hasText: 'Tokyo' });
  const n = await bars.count(), trip = (await items(app)).find((i) => i.title === 'Tokyo');
  expect(trip?.endDate).toBeTruthy();
  await expect(app.locator('.mc .ev', { hasText: 'Tokyo' })).toHaveCount(0);
  const first = await bars.first().boundingBox(), day = await app.locator('.mc').first().boundingBox();
  expect(first && day && first.width > day.width * 1.5).toBe(true);
  // Nothing in the days under a bar is covered by it.
  const hit = await app.evaluate(() => {
    const bar = [...document.querySelectorAll('.mbar')].map((e) => e.getBoundingClientRect());
    return [...document.querySelectorAll('.mc .ev, .mc .n, .mc .more')].filter((e) => { const r = e.getBoundingClientRect(); return bar.some((b) => b.left < r.right - 1 && r.left < b.right - 1 && b.top < r.bottom - 1 && r.top < b.bottom - 1); }).map((e) => e.textContent);
  });
  expect(hit).toEqual([]);
  expect(n).toBeGreaterThan(0);
  await bars.first().click();
  await expect(app.locator('.detail h4')).toHaveText('Tokyo');
});

test('a message with a button waits while the pointer is on it', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Lunch on Friday?' }).click();
  await app.keyboard.press('e');
  await expect(toast(app)).toContainText('Archived.');
  await expect(toast(app).locator('.left')).toBeAttached();
  await toast(app).hover();
  await app.clock.runFor(20_000);
  await expect(toast(app)).toContainText('Archived.');
  await app.mouse.move(10, 10);
  await app.clock.runFor(8000);
  await expect(toast(app)).toHaveCount(0);
  await app.keyboard.press('Control+z');
  await expect(app.locator('.msg', { hasText: 'Lunch on Friday?' })).toHaveCount(1);
});

for (const lang of ['en-US', 'fr', 'ar']) {
  test(`the toolbar of an email is one row with every button in it, in a narrow window and with AI on (${lang})`, async ({ app }) => {
    if (lang !== 'en-US') {
      await settings(app, 'Language and time');
      await app.locator('.sbody').getByRole('combobox', { name: 'Language', exact: true }).selectOption(lang);
      await expect(app.locator('html')).toHaveAttribute('lang', lang);
    }
    await app.evaluate(() => { const s = (globalThis as unknown as { __timestack: { nav: string; settings: { aiOn: boolean } } }).__timestack; s.nav = 'mail'; s.settings.aiOn = true; });
    await app.locator('.msg', { hasText: 'This week in Rust' }).click();
    const bar = app.locator('.mread-bar');
    await expect(bar.locator('svg[data-icon="spark"]')).toBeVisible();
    // Another font can have much wider letters.
    for (const [width, letters] of [1920, 1440, 1280, 1100, 900, 760].flatMap((w) => [[w, '1.5px'], [w, '']] as const)) {
      await app.setViewportSize({ width, height: 900 });
      await app.evaluate((x) => { document.body.style.letterSpacing = x; }, letters);
      await expect(bar).toBeVisible();
      // The buttons that stick out of the bar, or stand lower than the first.
      await expect.poll(() => bar.evaluate((e) => {
        const box = e.getBoundingClientRect(), all = [...e.querySelectorAll('button')].filter((b) => b.offsetParent).map((b) => ({ r: b.getBoundingClientRect(), t: b.getAttribute('aria-label') ?? b.textContent }));
        return all.filter(({ r }) => r.left < box.left || r.right > box.right + 0.5 || Math.abs(r.top + r.height / 2 - all[0].r.top - all[0].r.height / 2) > 4).map(({ t }) => t);
      }), { message: `${width} px, ${letters || 'no'} spacing` }).toEqual([]);
    }
    await bar.locator('.rowmenu > button').click();
    await expect(bar.locator('.menu svg[data-icon="forward"]')).toBeVisible();
    // The smallest window shows the email in place of the list, with a way back.
    await app.keyboard.press('Escape');
    await expect(app.locator('.mlistcol')).toBeHidden();
    await bar.locator('.back-btn').click();
    await expect(app.locator('.msg', { hasText: 'This week in Rust' })).toBeVisible();
    await expect(app.locator('.mread')).toBeHidden();
  });
}
