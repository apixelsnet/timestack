import { test, expect, settings } from './fixtures';

// App lock (docs/features/36-app-lock.md). The sample confirms Windows Hello at once.
test('the app lock is off by default, turns on, locks and unlocks', async ({ app }) => {
  await settings(app, 'Privacy and security');
  const sw = app.getByLabel('Lock TimeStack');
  await expect(sw).not.toBeChecked();
  await expect(app.locator('.main, body')).toContainText('Encrypted');
  await sw.check();
  await expect(app.locator('.toast:not([inert])')).toContainText('App lock is on.');
  await expect(app.getByLabel('Lock after')).toHaveValue('15');
  await app.getByRole('button', { name: 'Lock now' }).click();
  await expect(app.getByRole('heading', { name: 'TimeStack is locked' })).toBeVisible();
  await expect(app.locator('.titlebar')).toHaveCount(0);
  await app.reload();
  await expect(app.getByRole('heading', { name: 'TimeStack is locked' })).toBeVisible();
  await app.getByRole('button', { name: 'Unlock' }).click();
  await expect(app.locator('.titlebar')).toBeVisible();
  await settings(app, 'Privacy and security');
  await app.getByLabel('Lock TimeStack').uncheck();
  await expect(app.getByRole('button', { name: 'Lock now' })).toHaveCount(0);
});
