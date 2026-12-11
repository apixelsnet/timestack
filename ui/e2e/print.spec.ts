// Printing an email and the days of the calendar (docs/features/14-mail-accounts-and-reading.md,
// docs/features/08-calendar-views.md). The system print dialog is replaced by a recorder of the page.
import { test, expect, nav } from './fixtures';
import type { Page } from '@playwright/test';

type Printed = { title: string; text: string; csp: string };

/** Records what is printed: the print frame's title, text and content policy. */
async function recordPrints(app: Page) {
  await app.evaluate(() => {
    const w = window as unknown as { __printed: Printed[] };
    w.__printed = [];
    const d = Object.getOwnPropertyDescriptor(HTMLIFrameElement.prototype, 'contentWindow')!;
    Object.defineProperty(HTMLIFrameElement.prototype, 'contentWindow', {
      configurable: true,
      get(this: HTMLIFrameElement) {
        const win = d.get!.call(this) as Window | null;
        if (!this.classList.contains('print-frame') || !win) return win;
        return {
          focus() {},
          print: () => w.__printed.push({ title: win.document.title, text: win.document.body.innerText, csp: win.document.querySelector('meta[http-equiv]')?.getAttribute('content') ?? '' }),
        };
      },
    });
  });
}
const printed = (app: Page) => app.evaluate(() => (window as unknown as { __printed: Printed[] }).__printed);

test('an email prints with its subject, people and date, and no remote images unless shown', async ({ app }) => {
  await recordPrints(app);
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Lunch on Friday?' }).click();
  await app.locator('.mread-bar').getByRole('button', { name: 'Print' }).click();
  await expect.poll(async () => (await printed(app)).length).toBe(1);
  const [page] = await printed(app);
  expect(page.title).toBe('Lunch on Friday?');
  expect(page.text).toContain('Sam Lee <sam@example.com>');
  expect(page.text).toContain('Are you free for lunch');
  expect(page.text).toMatch(/\w+day, November \d+, 2026/);
  expect(page.csp, 'remote images stay blocked').toContain('img-src data: cid:;');
  // Ctrl+P prints the open email too.
  await app.keyboard.press('Control+p');
  await expect.poll(async () => (await printed(app)).length).toBe(2);
});

test('Print in the calendar prints the days of the week, and of the month in Month', async ({ app }) => {
  await recordPrints(app);
  await nav(app, 'Calendar');
  await app.locator('.bar .seg button', { hasText: 'Week' }).click();
  await app.locator('.bar').getByRole('button', { name: 'Print' }).click();
  await expect.poll(async () => (await printed(app)).length).toBe(1);
  const [page] = await printed(app);
  expect(page.text).toContain('Tuesday, November 24, 2026');
  expect(page.text).toContain('Standup');
  expect(page.text).toContain('Design review · Room 4');
  expect(page.text.match(/day, (November|December) \d+, 2026/g)?.length, 'seven days').toBe(7);
  await app.locator('.bar .seg button', { hasText: 'Month' }).click();
  await app.keyboard.press('Control+p');
  await expect.poll(async () => (await printed(app)).length).toBe(2);
  expect((await printed(app))[1].text.match(/day, November \d+, 2026/g)?.length, 'every day of November').toBe(30);
});
