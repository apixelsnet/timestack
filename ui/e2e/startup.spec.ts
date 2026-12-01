// The first start after an update that rearranges the stored mail: the window shows the
// upgrade's progress, then opens (docs/features/03-window-shell.md).
import { test, expect, NOW } from './fixtures';

test('a long upgrade shows its progress, then the app opens', async ({ page }) => {
  // The clock stands still between the steps. Otherwise a slow moment moves it past a short one:
  // the indexes take 0.4 s. The window asks every 0.25 s, so each stop is at least that far into its step.
  await page.clock.install({ time: new Date(NOW.getTime() - 1000) });
  await page.clock.pauseAt(NOW);
  await page.goto('/?upgrade');
  await expect(page.getByRole('heading', { name: 'Getting your mail ready' })).toBeVisible();
  const bar = page.getByRole('progressbar', { name: 'Emails rearranged' });
  await expect(page.getByText(/ of 2,500 emails$/)).toBeVisible();
  const first = Number(await bar.getAttribute('aria-valuenow'));
  // 0.8 s of 1.6 s.
  await page.clock.runFor(800);
  await expect.poll(async () => Number(await bar.getAttribute('aria-valuenow'))).toBeGreaterThan(first);
  await expect(page.locator('.app')).toHaveCount(0);

  // 1.9 s: the indexes are built from 1.6 s to 2 s.
  await page.clock.runFor(1100);
  await expect(page.getByText('Building the indexes for lists and search')).toBeVisible();
  await expect(page.getByRole('progressbar', { name: 'Building indexes' })).toBeVisible();

  // 2.5 s: disk space is freed from 2 s to 2.8 s.
  await page.clock.runFor(600);
  await expect(page.getByRole('heading', { name: 'Freeing disk space' })).toBeVisible();
  await expect(page.getByRole('progressbar', { name: 'Freeing disk space' })).toBeVisible();

  // Nothing short follows: the clock runs again while the app opens.
  await page.clock.resume();
  await expect(page.locator('.app')).toBeVisible();
  await expect(page.getByRole('navigation', { name: 'Sections' })).toBeVisible();
  await expect(page.getByRole('progressbar')).toHaveCount(0);
});

test('a start with nothing to upgrade opens straight away', async ({ app }) => {
  await expect(app.getByRole('heading', { name: 'Getting your mail ready' })).toHaveCount(0);
  await expect(app.getByRole('navigation', { name: 'Sections' })).toBeVisible();
});
