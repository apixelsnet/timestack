// A mail list a page at a time (docs/features/14-mail-accounts-and-reading.md), What needs me
// beyond the page showing, and the groups of Settings › Accounts (docs/features/11-design.md).
import { test, expect, nav, settings } from './fixtures';
import type { Page } from '@playwright/test';

/** Turns AI on with Ollama, sending without asking first; it also keeps the sample data in the page's storage. */
async function aiOn(app: Page) {
  await nav(app, 'Settings');
  await app.locator('.snav').getByRole('button', { name: 'AI', exact: true }).click();
  await app.getByLabel('AI features').check();
  await app.getByLabel('AI provider').selectOption('ollama');
  await app.getByLabel('Show what will be sent').uncheck();
  await app.clock.runFor(1000);
}

/** Puts `count` read emails in the inbox, newer than every other, and reloads. */
async function longInbox(app: Page, count: number) {
  await aiOn(app);
  await app.evaluate((count) => {
    const key = 'timestack-sample-v5';
    const db = JSON.parse(localStorage.getItem(key) ?? 'null');
    if (!db) throw new Error('no sample data kept');
    const like = db.mail.find((m: { folder: string }) => m.folder === 'inbox');
    for (let i = 0; i < count; i++) {
      db.mail.push({ ...like, id: `bulk${i}`, remote: `INBOX\nbulk${i}`, thread: `bulk${i}`, messageId: `bulk${i}@example.com`,
        subject: `Report ${i}`, snippet: `Report number ${i}`, text: `Report number ${i}`, html: `<p>Report number ${i}</p>`,
        from: { name: `Sender ${i}`, address: `sender${i}@example.com` }, date: Date.now() - i * 1000, unread: false,
        starred: i % 40 === 0, pinned: false, needsReply: false, suggestion: null, attachments: [], stack: 'people' });
    }
    localStorage.setItem(key, JSON.stringify(db));
  }, count);
  await app.reload();
  await expect(app.locator('.app')).toBeVisible();
  await nav(app, 'Mail');
}

test('a long inbox loads 50 emails at a time, keeps them through a reload, and starts again for another list', async ({ app }) => {
  await longInbox(app, 200);
  const rows = app.locator('.mlist .msg');
  const more = app.getByRole('button', { name: 'Show more' });
  await expect(rows).toHaveCount(50);
  await expect(more).toBeVisible();
  // Scrolling to the end loads the next page.
  await app.locator('.mlist').evaluate((el) => el.scrollTo(0, el.scrollHeight));
  await expect(rows).toHaveCount(100);
  // Clicked where it is, without scrolling to it: scrolling would bring the end of the list
  // into view and load a page of its own.
  await more.dispatchEvent('click');
  await expect(rows).toHaveCount(150);
  // A star reloads the list: the pages scrolled to stay.
  await app.locator('.mlist .mrow').nth(3).locator('.mpick').check();
  await app.locator('.bulk').getByRole('button', { name: 'Star' }).click();
  await expect(app.locator('.mlist .mrow').nth(3).locator('.pill', { hasText: 'Starred' })).toBeVisible();
  await expect(rows).toHaveCount(150);
  // Another list starts again from one page; Starred lists only starred email.
  const starred = app.locator('.mlist-h').getByRole('button', { name: 'Starred', exact: true });
  await starred.click();
  await expect(rows.first()).toContainText('Starred');
  await expect(app.locator('.mlist .msg:not(:has(.pill:text("Starred")))')).toHaveCount(0);
  await starred.click();
  await expect(rows).toHaveCount(50);
  // Every inbox email comes in the end, once.
  for (let i = 0; i < 6 && (await more.count()); i++) {
    const shown = await rows.count();
    await more.dispatchEvent('click');
    await expect(rows).not.toHaveCount(shown);
  }
  await expect(more).toHaveCount(0);
  const texts = await app.locator('.mlist .msg .subj').allTextContents();
  expect(new Set(texts.filter((t) => t.startsWith('Report '))).size).toBe(200);
  expect(texts.filter((t) => t.startsWith('Report ')).length).toBe(200);
});

test('What needs me marks unread email beyond the first page, and lists it', async ({ app }) => {
  // 60 newer read emails put the unread ones beyond the first page.
  await longInbox(app, 60);
  const rows = app.locator('.mlist .msg');
  await expect(rows).toHaveCount(50);
  await expect(app.locator('.mlist .msg', { hasText: 'Lunch on Friday?' })).toHaveCount(0);
  await app.getByRole('button', { name: 'What needs me' }).click();
  const needs = app.getByRole('button', { name: /need(s)? you$/ });
  await expect(needs).toHaveText('2 need you');
  await expect(app.locator('.mlist .msg', { hasText: 'Lunch on Friday?' }).locator('.pill.need')).toContainText('Needs a reply');
  await needs.click();
  await expect(rows).toHaveCount(2);
  await expect(app.locator('.msg:not(:has(.pill.need))')).toHaveCount(0);
});

test('Settings › Accounts keeps sync, the accounts and the calendars in groups of their own', async ({ app }) => {
  await settings(app, 'Accounts');
  await expect(app.locator('.sgroup > h3')).toHaveText(['Sync', 'Connected accounts', 'Import tasks', 'Copies in other calendars', 'Calendars and spaces']);
  const accounts = app.getByRole('list', { name: 'Connected accounts' });
  const first = accounts.locator('.acct-row').first();
  await expect(first.locator('.acct-ic svg')).toBeVisible();
  await expect(first).toContainText(/ space|Every space/);
  // Status and Add an account are not among the accounts.
  await expect(accounts.locator('.srow', { hasText: 'Add an account' })).toHaveCount(0);
  const sync = app.locator('.sgroup', { has: app.locator('h3', { hasText: 'Sync' }) });
  await expect(sync.getByRole('button', { name: 'Add account' })).toBeVisible();
});
