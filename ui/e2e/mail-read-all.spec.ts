// Mark all as read (docs/features/16-mail-organizing.md): only what the list holds, in the
// background with its progress, with Undo, and saying what could not be marked.
import type { Page } from '@playwright/test';
import { test, expect, nav } from './fixtures';

type Mail = { id: string; unread: boolean; starred: boolean; stack: string; subject: string };
type Marked = { emails: number; changed: string[]; failed: number; error: string | null };
type Backend = {
  mailList(q: object): Promise<Mail[]>;
  mailAction(ids: string[], action: string): Promise<void>;
  mailReadAll(filter: object): Promise<Marked>;
  mailMark(ids: string[], read: boolean, copies: boolean): Promise<Marked>;
};
type Win = typeof globalThis & { __b: Backend; __calls: number; __go: () => void; __timestack: { accounts: { id: string; mail: boolean }[]; mail: { list: Mail[]; marking: { done: number; total: number } | null } } };

const toast = (app: Page) => app.locator('.toast:not([inert])').last();
const button = (app: Page) => app.getByRole('button', { name: 'Mark all as read' });

/** Opens Mail with every inbox email unread and the first one starred. */
async function openMail(app: Page) {
  await nav(app, 'Mail');
  await expect(app.locator('.mlist .msg').first()).toBeVisible();
  await app.evaluate(async () => {
    const path = '/src/lib/backend/index.ts';
    const w = globalThis as Win;
    w.__b = ((await import(/* @vite-ignore */ path)) as { backend: Backend }).backend;
    const all = await w.__b.mailList({ folder: 'inbox', accounts: [], unread: false, starred: false, files: false, plan: false, query: '', offset: 0, limit: 200 });
    await w.__b.mailAction(all.map((m) => m.id), 'unread');
    await w.__b.mailAction(all.filter((m) => m.starred).map((m) => m.id), 'unstar');
    await w.__b.mailAction([all[0].id], 'star');
  });
  await app.getByRole('button', { name: 'Refresh' }).click();
  await expect(app.locator('.mlist .msg:not(.unread)')).toHaveCount(0);
}
/** The unread emails of the inbox, whatever the window shows. */
const unread = (app: Page) => app.evaluate(async () => (await (globalThis as Win).__b.mailList({ folder: 'inbox', accounts: [], unread: true, starred: false, files: false, plan: false, query: '', offset: 0, limit: 200 })).map((m) => ({ id: m.id, stack: m.stack })));
const listed = (app: Page) => app.evaluate(() => (globalThis as Win).__timestack.mail.list.map((m) => m.id));

test('in Newsletters it marks only newsletters', async ({ app }) => {
  await openMail(app);
  const before = await unread(app);
  const letters = before.filter((m) => m.stack === 'newsletters');
  expect(letters.length).toBeGreaterThan(0);
  expect(before.length).toBeGreaterThan(letters.length);
  await app.locator('.fold', { hasText: 'Newsletters' }).click();
  await expect(app.locator('.mlist .msg')).toHaveCount(letters.length);
  await button(app).click();
  await expect(toast(app)).toContainText(`Marked ${letters.length} email`);
  expect(await unread(app)).toEqual(before.filter((m) => m.stack !== 'newsletters'));
});

for (const chip of ['Starred', 'Attachments', 'Has a date']) {
  test(`with ${chip} on it marks only the emails listed`, async ({ app }) => {
    await openMail(app);
    const before = await unread(app);
    await app.locator('.chip', { hasText: chip }).click();
    await expect.poll(() => listed(app).then((l) => l.length)).toBeLessThan(before.length);
    const shown = await listed(app);
    expect(shown.length).toBeGreaterThan(0);
    await button(app).click();
    await expect(toast(app)).toContainText(`Marked ${shown.length} email`);
    expect(await unread(app)).toEqual(before.filter((m) => !shown.includes(m.id)));
  });
}

test('an empty list has nothing to mark', async ({ app }) => {
  await openMail(app);
  await app.locator('.fold', { hasText: 'Newsletters' }).click();
  await app.locator('.chip', { hasText: 'Starred' }).click();
  await expect(app.locator('.mlist .msg')).toHaveCount(0);
  await expect(button(app)).toHaveCount(0);
});

test('a search just typed waits for its list, then marks only its emails', async ({ app }) => {
  await openMail(app);
  const before = await unread(app);
  await app.getByLabel('Search mail').fill('lunch');
  await expect(button(app)).toBeDisabled({ timeout: 150 });
  await expect(button(app)).toBeEnabled();
  const shown = await listed(app);
  expect(shown.length).toBeGreaterThan(0);
  expect(shown.length).toBeLessThan(before.length);
  await button(app).click();
  await expect(toast(app)).toContainText(`Marked ${shown.length} email`);
  expect(await unread(app)).toEqual(before.filter((m) => !shown.includes(m.id)));
});

test('it runs in the background, once, with its progress, and mail stays usable', async ({ app }) => {
  await openMail(app);
  await app.evaluate(() => {
    const w = globalThis as Win;
    const run = w.__b.mailReadAll.bind(w.__b);
    w.__calls = 0;
    w.__b.mailReadAll = async (f) => { w.__calls += 1; await new Promise<void>((go) => { w.__go = go; }); return run(f); };
  });
  await button(app).click();
  const busy = app.getByRole('status').filter({ hasText: /^Marking/ });
  await expect(busy).toBeVisible();
  await expect(button(app)).toHaveCount(0);
  await app.evaluate(() => { (globalThis as Win).__timestack.mail.marking = { done: 1200, total: 4500 }; });
  await expect(busy).toHaveText('Marking 1,200 of 4,500…');
  // While it runs: another list, an email and its text open.
  await app.locator('.fold', { hasText: 'Receipts' }).click();
  await expect(app.locator('.mlist-h h2')).toHaveText('Receipts');
  await app.locator('.mlist .msg').first().click();
  await expect(app.locator('.convo-msg.cur')).toBeVisible();
  await expect(busy).toBeVisible();
  await expect(button(app)).toHaveCount(0);
  await app.evaluate(() => (globalThis as Win).__go());
  await expect(toast(app)).toContainText('as read.');
  await expect(busy).toHaveCount(0);
  expect(await app.evaluate(() => (globalThis as Win).__calls)).toBe(1);
  expect(await unread(app)).toEqual([]);
});

test('Undo marks unread again only what it changed', async ({ app }) => {
  await openMail(app);
  // One email is read already: Undo leaves it read.
  const all = await unread(app);
  await app.evaluate((id) => (globalThis as Win).__b.mailAction([id], 'read'), all[1].id);
  await app.getByRole('button', { name: 'Refresh' }).click();
  await expect(app.locator('.mlist .msg:not(.unread)')).toHaveCount(1);
  const before = await unread(app);
  await button(app).click();
  await expect(toast(app)).toContainText(`Marked ${before.length} emails as read.`);
  expect(await unread(app)).toEqual([]);
  await toast(app).getByRole('button', { name: 'Undo' }).click();
  await expect(toast(app)).toContainText(`${before.length} emails marked unread again.`);
  expect(await unread(app)).toEqual(before);
});

test('what could not be marked is said, stays unread, and Undo covers the rest', async ({ app }) => {
  await openMail(app);
  const before = await unread(app);
  await app.evaluate(() => {
    const w = globalThis as Win;
    const mark = w.__b.mailMark.bind(w.__b);
    w.__b.mailReadAll = async () => {
      const ids = w.__timestack.mail.list.map((m) => m.id);
      const part = await mark(ids.slice(2), true, true);
      return { ...part, failed: 2, error: 'Work: the server answered 503' };
    };
  });
  await button(app).click();
  await expect(toast(app)).toContainText('2 emails could not be marked. Work: the server answered 503');
  expect(await unread(app)).toHaveLength(2);
  await expect(app.locator('.mlist .msg.unread')).toHaveCount(2);
  await toast(app).getByRole('button', { name: 'Undo' }).click();
  await expect.poll(() => unread(app)).toEqual(before);
});

test('a failure reads the list again and lets you try again', async ({ app }) => {
  await openMail(app);
  await app.evaluate(() => { (globalThis as Win).__b.mailReadAll = async () => { throw new Error('Emails are still being marked as read.'); }; });
  await button(app).click();
  await expect(toast(app)).toContainText('Emails are still being marked as read.');
  await expect(button(app)).toBeEnabled();
});

test('opening an email does not wait for its server to mark it read', async ({ app }) => {
  await openMail(app);
  await app.evaluate(() => { (globalThis as Win).__b.mailAction = () => new Promise(() => {}); });
  const row = app.locator('.mlist .msg', { hasText: 'Lunch on Friday?' });
  await row.click();
  await expect(app.locator('.convo-msg.cur')).toBeVisible();
  await expect(row).not.toHaveClass(/unread/);
});

/** Turns AI on with Ollama, without asking before sending, and keeps the sample data in the page's storage. */
async function aiOn(app: Page) {
  await nav(app, 'Settings');
  await app.locator('.snav').getByRole('button', { name: 'AI', exact: true }).click();
  await app.getByLabel('AI features').check();
  await app.getByLabel('AI provider').selectOption('ollama');
  await app.getByLabel('Show what will be sent').uncheck();
  await app.clock.runFor(1000);
}

test('with "need you" on it marks only those, and the filter stays in the inbox', async ({ app }) => {
  await aiOn(app);
  await openMail(app);
  const before = await unread(app);
  await app.getByRole('button', { name: 'What needs me' }).click();
  const needs = app.getByRole('button', { name: /need(s)? you$/ });
  await needs.click();
  await expect(app.locator('.msg:not(:has(.pill.need))')).toHaveCount(0);
  const rows = await app.locator('.mlist .msg').count();
  expect(rows).toBeGreaterThan(0);
  expect(rows).toBeLessThan(before.length);
  // Another list is not narrowed by a filter that cannot be turned off there.
  await app.locator('.fold', { hasText: 'Newsletters' }).click();
  await expect(app.locator('.mlist .msg')).toHaveCount(before.filter((m) => m.stack === 'newsletters').length);
  await app.locator('.fold', { hasText: 'All inboxes' }).click();
  await expect(app.locator('.mlist .msg')).toHaveCount(rows);
  await button(app).click();
  await expect(toast(app)).toContainText(`Marked ${rows} email`);
  expect(await unread(app)).toHaveLength(before.length - rows);
});

test('Has a date finds emails beyond the first page', async ({ app }) => {
  await aiOn(app);
  await app.evaluate(() => {
    const key = 'timestack-sample-v5';
    const db = JSON.parse(localStorage.getItem(key) ?? 'null');
    if (!db) throw new Error('no sample data kept');
    const like = db.mail.find((m: { folder: string }) => m.folder === 'inbox');
    for (let i = 0; i < 80; i++) {
      db.mail.push({ ...like, id: `bulk${i}`, remote: `INBOX\nbulk${i}`, thread: `bulk${i}`, messageId: `bulk${i}@example.com`, subject: `Report ${i}`,
        date: Date.now() - i * 1000, unread: false, starred: false, pinned: false, needsReply: false, suggestion: null, attachments: [], stack: 'people' });
    }
    localStorage.setItem(key, JSON.stringify(db));
  });
  await app.reload();
  await nav(app, 'Mail');
  await expect(app.locator('.mlist .msg')).toHaveCount(50);
  await app.locator('.chip', { hasText: 'Has a date' }).click();
  await expect(app.locator('.mlist .msg', { hasText: 'Report' })).toHaveCount(0);
  await expect(app.locator('.mlist .msg').first()).toBeVisible();
  await expect(app.getByRole('button', { name: 'Show more' })).toHaveCount(0);
});
