import { test as base, expect, type Page } from '@playwright/test';
import type { FocusSession, Item } from '../src/lib/types';

/** Tuesday, November 24, 2026, 10:40 local time: the sample data's "now". */
export const NOW = new Date(2026, 10, 24, 10, 40);

export const test = base.extend<{ app: Page }>({
  app: async ({ page }, use) => {
    await page.clock.install({ time: NOW });
    await page.goto('/');
    await expect(page.locator('.app')).toBeVisible();
    await use(page);
  },
});
export { expect };

export async function nav(page: Page, name: 'Today' | 'Calendar' | 'Mail' | 'Insights' | 'Settings') {
  await page.locator('.rail .nav', { hasText: name }).click();
}
/** Runs one of the less used actions of the open email, behind its ⋯. */
export async function more(page: Page, name: string | RegExp) {
  await page.locator('.mread-bar').getByRole('button', { name: /^More for/ }).click();
  await page.locator('.mread-bar').getByRole('menuitem', { name }).click();
}
/** Waits until no finite animation runs (a section's entrance, a dialog opening), for tests that measure positions. */
export async function settled(page: Page) {
  await page.waitForFunction(() => !document.getAnimations().some((a) => a.playState === 'running' && a.effect?.getComputedTiming().iterations !== Infinity));
}
/** Opens a Settings page that is opened from another one. */
export async function subpage(page: Page, section: string, name: string) {
  await settings(page, section);
  await page.getByRole('button', { name: new RegExp(`^(Manage|View backups): ${name}$`) }).click();
  await expect(page.locator('.sbody > h2')).toHaveText(name);
}
export async function settings(page: Page, section: string) {
  await nav(page, 'Settings');
  await page.locator('.snav button', { hasText: section }).first().click();
}
/** Where the sample backend keeps its data. */
export const SAMPLE = 'timestack-sample-v6';
export type Db = { items: Item[]; focus: FocusSession[] };

/** Adds items to the sample data and loads the window again. `base` is a task or event to copy. */
export async function seed(app: Page, items: (Partial<Item> & { kind: 'task' | 'event' })[]) {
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
  }, [SAMPLE, items] as const);
  await app.reload();
  await expect(app.locator('.app')).toBeVisible();
}
