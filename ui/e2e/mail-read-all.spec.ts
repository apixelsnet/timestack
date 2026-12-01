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
  // Seen: What needs me only added marks, so Mark all as read still meant the whole inbox.
  await expect(app.getByRole('button', { name: /need(s)? you$/ })).toHaveAttribute('aria-pressed', 'true');
  await expect(app.locator('.msg:not(:has(.pill.need))')).toHaveCount(0);
  const rows = await app.locator('.mlist .msg').count();
  expect(rows).toBeGreaterThan(0);
  expect(rows).toBeLessThan(before.length);
  // Another list is not narrowed by a filter that cannot be turned off there.
  await app.locator('.fold', { hasText: 'Newsletters' }).click();
  await expect(app.locator('.mlist .msg')).toHaveCount(before.filter((m) => m.stack === 'newsletters').length);
  await app.locator('.fold', { hasText: 'All inboxes' }).click();
  await expect(app.locator('.mlist .msg')).toHaveCount(rows);
  await expect(button(app)).toHaveCount(0);
  await app.getByRole('button', { name: `Mark ${rows} as read` }).click();
  await expect(toast(app)).toContainText(`Marked ${rows} email`);
  expect(await unread(app)).toHaveLength(before.length - rows);
});

test('"need you" stays on when its last email goes, until it is turned off', async ({ app }) => {
  await aiOn(app);
  await openMail(app);
  const all = (await unread(app)).length;
  await app.getByRole('button', { name: 'What needs me' }).click();
  const needs = app.getByRole('button', { name: /need(s)? you$/ });
  await expect(needs).toHaveText('2 need you');
  await expect(app.locator('.mlist .msg')).toHaveCount(2);
  await app.locator('.mlist .mpick').first().check();
  await app.getByRole('checkbox', { name: 'Select all' }).check();
  await app.getByRole('toolbar', { name: 'Selected emails' }).getByRole('button', { name: 'Archive' }).click();
  // The rest of the inbox does not take its place.
  await expect(needs).toHaveText('0 need you');
  await expect(app.locator('.mlist .msg')).toHaveCount(0);
  await expect(app.locator('.mlist')).toContainText('Nothing here needs you now.');
  await expect(app.getByRole('button', { name: /^Mark .+ as read$/ })).toHaveCount(0);
  await needs.click();
  await expect(app.locator('.mlist .msg')).toHaveCount(all - 2);
  await expect(button(app)).toBeVisible();
});

test('selected emails that "need you" hides are not changed', async ({ app }) => {
  await aiOn(app);
  await openMail(app);
  const before = await unread(app);
  await app.getByRole('button', { name: 'What needs me' }).click();
  const needs = app.getByRole('button', { name: /need(s)? you$/ });
  await needs.click();
  await expect(app.locator('.mlist .msg')).toHaveCount(before.length);
  const bar = app.getByRole('toolbar', { name: 'Selected emails' });
  await app.locator('.mrow:not(:has(.pill.need)) .mpick').first().check();
  await expect(bar).toContainText('1 selected');
  await needs.click();
  await expect(app.locator('.mlist .msg')).toHaveCount(2);
  await expect(bar).toHaveCount(0);
  await app.locator('.mlist .mpick').first().check();
  await expect(bar).toContainText('1 selected');
  await bar.getByRole('button', { name: 'Mark read' }).click();
  await expect.poll(async () => (await unread(app)).length).toBe(before.length - 1);
  await expect(app.locator('.mlist .msg.unread')).toHaveCount(1);
});

test('with "need you" on, the keys stay on the emails it shows', async ({ app }) => {
  await aiOn(app);
  await openMail(app);
  const before = await unread(app);
  await app.getByRole('button', { name: 'What needs me' }).click();
  await expect(app.locator('.mlist .msg')).toHaveCount(2);
  const marked = await app.locator('.mlist .msg .subj').allTextContents();
  const opened = app.locator('.mread h2');
  // Down past the last one goes back to the first. Opening an email marks it as read.
  for (const i of [0, 1, 0]) {
    await app.keyboard.press('j');
    await expect(opened).toContainText(marked[i]);
  }
  await expect.poll(async () => (await unread(app)).length).toBe(before.length - 2);
  // After Archive, the other one that needs you opens. After the last one, nothing does,
  // so the same key again changes no other email.
  await app.keyboard.press('e');
  await expect(app.locator('.mlist .msg')).toHaveCount(1);
  await expect(opened).toContainText(marked[1]);
  await app.keyboard.press('e');
  await expect(app.locator('.mlist .msg')).toHaveCount(0);
  await expect(opened).toHaveCount(0);
  await app.keyboard.press('e');
  await app.keyboard.press('Delete');
  await app.keyboard.press('j');
  await app.clock.runFor(1000);
  expect(await unread(app)).toHaveLength(before.length - 2);
  await app.getByRole('button', { name: '0 need you' }).click();
  await expect(app.locator('.mlist .msg')).toHaveCount(before.length - 2);
});

test('the keys change the selected emails, not the open one', async ({ app }) => {
  await openMail(app);
  const rows = app.locator('.mlist .mrow');
  const before = await unread(app);
  await rows.nth(0).locator('.msg').click();
  await expect(app.locator('.mread h2')).toBeVisible();
  const open = await app.locator('.mlist .msg[aria-current=true] .subj').textContent();
  await expect.poll(async () => (await unread(app)).length).toBe(before.length - 1);
  const bar = app.getByRole('toolbar', { name: 'Selected emails' });
  const select = async () => {
    for (const i of [1, 2]) await rows.nth(i).locator('.mpick').check();
    await expect(bar).toContainText('2 selected');
    // The keys do not type in a check box.
    await app.locator('.mread h2').click();
  };
  await select();
  await app.keyboard.press('u');
  await expect.poll(async () => (await unread(app)).length).toBe(before.length - 3);
  await expect(bar).toHaveCount(0);
  await select();
  await app.keyboard.press('e');
  await expect(rows).toHaveCount(before.length - 2);
  await expect(app.locator('.mlist .msg[aria-current=true] .subj')).toHaveText(open ?? '');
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
