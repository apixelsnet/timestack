import type { Page } from '@playwright/test';
import { test, expect, nav } from './fixtures';

// How often the window reads mail (docs/features/14-mail-accounts-and-reading.md):
// each load reads the counts once, so they count the loads.
type State = { accounts: { id: string; mail: boolean; synced: number }[]; spaces: { id: string }[]; space: string };
type Win = typeof globalThis & { __loads: number; __timestack: State };

async function countLoads(app: Page) {
  await app.waitForTimeout(500);
  await app.evaluate(async () => {
    const path = '/src/lib/backend/index.ts';
    const { backend } = (await import(/* @vite-ignore */ path)) as { backend: { mailFolderCounts: (a: string[]) => Promise<unknown> } };
    const read = backend.mailFolderCounts.bind(backend);
    (globalThis as Win).__loads = 0;
    backend.mailFolderCounts = (a) => { (globalThis as Win).__loads += 1; return read(a); };
  });
}
async function loads(app: Page) {
  await app.waitForTimeout(700);
  return app.evaluate(() => { const n = (globalThis as Win).__loads; (globalThis as Win).__loads = 0; return n; });
}

test('a sync that only moves the Synced times does not read mail again', async ({ app }) => {
  await countLoads(app);
  await app.evaluate(() => { const t = (globalThis as Win).__timestack; t.accounts = t.accounts.map((a) => ({ ...a, synced: a.synced + 1 })); });
  expect(await loads(app)).toBe(0);
});

test('typing in the mail search reads mail once, after the pause', async ({ app }) => {
  await nav(app, 'Mail');
  await countLoads(app);
  await app.getByLabel('Search mail').pressSequentially('hello', { delay: 30 });
  expect(await loads(app)).toBe(1);
});

test('mail is read again for another space, and when its mailboxes change', async ({ app }) => {
  await countLoads(app);
  await app.evaluate(() => { const t = (globalThis as Win).__timestack; t.space = t.spaces[0].id; });
  expect(await loads(app)).toBeGreaterThan(0);
  await app.evaluate(() => { const t = (globalThis as Win).__timestack; t.space = 'all'; });
  expect(await loads(app)).toBeGreaterThan(0);
  await app.evaluate(() => { const t = (globalThis as Win).__timestack; t.accounts = t.accounts.filter((a) => a !== t.accounts.find((x) => x.mail)); });
  expect(await loads(app)).toBeGreaterThan(0);
});
