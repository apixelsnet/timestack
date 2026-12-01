// Unread counts of a large mailbox (docs/features/14-mail-accounts-and-reading.md).
import { test, expect, nav, settled } from './fixtures';
import type { Page } from '@playwright/test';

/** Puts `count` unread newsletters in the inbox and reloads. Returns how many unread emails it then holds. */
async function manyUnread(app: Page, count: number): Promise<number> {
  // A changed setting keeps the sample data in the page's storage.
  await nav(app, 'Settings');
  await app.locator('.snav').getByRole('button', { name: 'AI', exact: true }).click();
  await app.getByLabel('AI features').check();
  await app.clock.runFor(1000);
  await app.evaluate((count) => {
    const key = 'timestack-sample-v5';
    const db = JSON.parse(localStorage.getItem(key) ?? 'null');
    if (!db) throw new Error('no sample data kept');
    const like = db.mail.find((m: { folder: string }) => m.folder === 'inbox');
    for (let i = 0; i < count; i++) {
      db.mail.push({ ...like, id: `bulk${i}`, remote: `INBOX\nbulk${i}`, thread: `bulk${i}`, messageId: `bulk${i}@example.com`,
        subject: `Issue ${i}`, snippet: '', text: '', html: '', date: Date.now() - i * 1000, unread: true, muted: false, snoozed: null,
        starred: false, pinned: false, needsReply: false, suggestion: null, attachments: [], stack: 'newsletters' });
    }
    localStorage.setItem(key, JSON.stringify(db));
  }, count);
  await app.reload();
  await expect(app.locator('.app')).toBeVisible();
  await nav(app, 'Mail');
  return app.evaluate(() => JSON.parse(localStorage.getItem('timestack-sample-v5') ?? '{}').mail
    .filter((m: { folder: string; unread: boolean; muted: boolean }) => m.folder === 'inbox' && m.unread && !m.muted).length);
}

test('more than 999 unread: exact in the folder list, 999+ on the Mail button, and the icon stays visible', async ({ app }) => {
  const unread = await manyUnread(app, 1250);
  expect(unread).toBeGreaterThan(1250);
  const exact = unread.toLocaleString('en-US');
  expect(exact, 'written with a comma').toMatch(/^1,\d{3}$/);
  const folders = app.locator('.mnav .fold');
  await expect(folders.filter({ hasText: 'All inboxes' }).locator('small')).toHaveText(exact);
  await expect(folders.filter({ hasText: 'Newsletters' }).locator('small')).toHaveText(/^1,2\d{2}$/);

  const badge = app.locator('.nav .badge');
  await expect(badge.locator('[aria-hidden]')).toHaveText('999+');
  await expect(badge).toHaveAttribute('title', `${exact} emails unread`);
  await expect(app.locator('.rail .nav', { has: app.locator('.badge') })).toHaveAccessibleName(`Mail : ${exact} emails unread`);
  // The font of the app, and a wide one, such as a PC without it can use.
  for (const font of ['', 'Verdana, "DejaVu Sans", sans-serif']) {
    await badge.evaluate((el, font) => { (el as HTMLElement).style.fontFamily = font; }, font);
    await settled(app);
    const at = await app.evaluate(() => {
      const box = (s: string) => document.querySelector(s)!.getBoundingClientRect();
      return { badge: box('.nav .badge'), icon: box('.nav:has(.badge) svg'), rail: box('.rail') };
    });
    expect(at.badge.left, `most of the icon shows (${font})`).toBeGreaterThan(at.icon.left + at.icon.width / 2);
    expect(at.badge.right, `inside the rail (${font})`).toBeLessThan(at.rail.right);
  }
});

test('Mark all as read takes in every one of more than 999 emails, beyond the page showing', async ({ app }) => {
  await manyUnread(app, 1250);
  await expect(app.locator('.mlist .msg')).toHaveCount(50);
  const badge = app.locator('.nav .badge');
  const ask = app.getByRole('dialog', { name: /^Mark 1,2\d\d emails as read\?$/ });
  // So many are marked only after a question.
  await app.getByRole('button', { name: 'Mark all as read' }).click();
  await expect(ask).toContainText('All inboxes');
  await expect(ask.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await ask.getByRole('button', { name: 'Cancel' }).click();
  await expect(ask).toHaveCount(0);
  await expect(badge).toBeVisible();
  await app.getByRole('button', { name: 'Mark all as read' }).click();
  await ask.getByRole('button', { name: 'Mark as read' }).click();
  await expect(badge).toHaveCount(0);
  // Undo shows for longer than other messages.
  const undo = app.locator('.toast:not([inert])', { hasText: /^Marked 1,2\d\d emails as read\./ }).getByRole('button', { name: 'Undo' });
  await expect(undo).toBeVisible();
  await app.clock.runFor(15_000);
  await undo.click();
  await expect(badge).toBeVisible();
  await app.getByRole('button', { name: 'Mark all as read' }).click();
  await ask.getByRole('button', { name: 'Mark as read' }).click();
  await expect(badge).toHaveCount(0);
  await expect(app.locator('.mnav .fold').filter({ hasText: 'All inboxes' }).locator('small')).toHaveText('');
});

test('999 or fewer unread show as they are', async ({ app }) => {
  const unread = await manyUnread(app, 900);
  await expect(app.locator('.nav .badge [aria-hidden]')).toHaveText(String(unread));
});
