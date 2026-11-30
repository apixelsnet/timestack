// Undo of Archive, Trash and Spam (docs/features/16-mail-organizing.md): every email goes back
// to the folder it was in, also when moving it gave it another ID, and a failure is said.
import type { Page } from '@playwright/test';
import { test, expect, nav } from './fixtures';

type Mail = { id: string; folder: string; subject: string; messageId: string; account: string };
type Moved = { was: string; id: string; from: string };
type Backend = {
  mailList(q: object): Promise<Mail[]>;
  mailAction(ids: string[], action: string): Promise<Moved[]>;
  mailMoveBack(moved: Moved[]): Promise<void>;
};
type Win = typeof globalThis & { __b: Backend; __timestack: { mail: { sel: string | null; list: Mail[] } } };

const undo = (app: Page) => app.locator('.toast:not([inert])').last().getByRole('button', { name: 'Undo' });

async function openMail(app: Page) {
  await nav(app, 'Mail');
  await expect(app.locator('.mlist .msg').first()).toBeVisible();
  await app.evaluate(async () => {
    const path = '/src/lib/backend/index.ts';
    (globalThis as Win).__b = ((await import(/* @vite-ignore */ path)) as { backend: Backend }).backend;
  });
}
/** The emails of a folder, whatever the window shows. */
const inFolder = (app: Page, folder: string) => app.evaluate(async (f) => (await (globalThis as Win).__b.mailList({ folder: f, accounts: [], unread: false, starred: false, files: false, plan: false, query: '', offset: 0, limit: 200 })).map((m) => ({ id: m.id, subject: m.subject })), folder);
const subjects = async (app: Page, folder: string) => (await inFolder(app, folder)).map((m) => m.subject).sort();

for (const [name, folder, key] of [['Archive', 'archive', 'e'], ['Delete', 'trash', 'Delete']]) {
  test(`Undo of ${name} brings the email back under its new ID`, async ({ app }) => {
    await openMail(app);
    const before = await subjects(app, 'inbox');
    const there = await subjects(app, folder);
    await app.locator('.mlist .msg').first().click();
    const id = await app.evaluate(() => (globalThis as Win).__timestack.mail.sel);
    await app.keyboard.press(key);
    await expect(undo(app)).toBeVisible();
    expect((await subjects(app, 'inbox')).length).toBeLessThan(before.length);
    expect((await inFolder(app, folder)).map((m) => m.id)).not.toContain(id);
    await undo(app).click();
    await expect.poll(() => subjects(app, 'inbox')).toEqual(before);
    expect(await subjects(app, folder)).toEqual(there);
  });
}

test('Undo of Delete in Archive puts the email back in Archive, not in the inbox', async ({ app }) => {
  await openMail(app);
  await app.evaluate(async () => { const b = (globalThis as Win).__b; await b.mailAction([(globalThis as Win).__timestack.mail.list[0].id], 'archive'); });
  const [inbox, archive] = [await subjects(app, 'inbox'), await subjects(app, 'archive')];
  await app.locator('.fold', { hasText: 'Archive' }).click();
  await expect(app.locator('.mlist .msg')).not.toHaveCount(0);
  await app.locator('.mlist .msg').first().click();
  await app.keyboard.press('Delete');
  await undo(app).click();
  await expect.poll(() => subjects(app, 'archive')).toEqual(archive);
  expect(await subjects(app, 'inbox')).toEqual(inbox);
});

test('when Undo fails, it says why', async ({ app }) => {
  await openMail(app);
  await app.evaluate(() => { (globalThis as Win).__b.mailMoveBack = () => Promise.reject(new Error('The server refused.')); });
  await app.locator('.mlist .msg').first().click();
  await app.keyboard.press('e');
  await undo(app).click();
  await expect(app.locator('.toast', { hasText: 'The server refused.' })).toBeVisible();
});
