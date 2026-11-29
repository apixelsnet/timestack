// The first start after an update that rearranges the stored mail: the window shows the
// upgrade's progress, then opens (docs/features/03-window-shell.md).
import { test, expect, NOW } from './fixtures';

test('a long upgrade shows its progress, then the app opens', async ({ page }) => {
  await page.clock.install({ time: NOW });
  await page.goto('/?upgrade');
  await expect(page.getByRole('heading', { name: 'Getting your mail ready' })).toBeVisible();
  const bar = page.getByRole('progressbar', { name: 'Emails rearranged' });
  await expect(page.getByText(/ of 2,500 emails$/)).toBeVisible();
  const first = Number(await bar.getAttribute('aria-valuenow'));
  await page.clock.runFor(800);
  await expect.poll(async () => Number(await bar.getAttribute('aria-valuenow'))).toBeGreaterThan(first);
  await expect(page.locator('.app')).toHaveCount(0);

  await page.clock.runFor(1000);
  await expect(page.getByText('Building the indexes for lists and search')).toBeVisible();
  await expect(page.getByRole('progressbar', { name: 'Building indexes' })).toBeVisible();

  await page.clock.runFor(500);
  await expect(page.getByRole('heading', { name: 'Freeing disk space' })).toBeVisible();
  await expect(page.getByRole('progressbar', { name: 'Freeing disk space' })).toBeVisible();

  await page.clock.runFor(1000);
  await expect(page.locator('.app')).toBeVisible();
  await expect(page.getByRole('navigation', { name: 'Sections' })).toBeVisible();
  await expect(page.getByRole('progressbar')).toHaveCount(0);
});

test('a start with nothing to upgrade opens straight away', async ({ app }) => {
  await expect(app.getByRole('heading', { name: 'Getting your mail ready' })).toHaveCount(0);
  await expect(app.getByRole('navigation', { name: 'Sections' })).toBeVisible();
});
