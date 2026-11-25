import { test as base, expect, type Page } from '@playwright/test';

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
export async function settings(page: Page, section: string) {
  await nav(page, 'Settings');
  await page.locator('.snav button', { hasText: section }).first().click();
}
