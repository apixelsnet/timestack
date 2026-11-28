import { test, expect, settings } from './fixtures';

test('Check for updates shows Update available with what is new, and installs', async ({ app }) => {
  await settings(app, 'About');
  await app.getByRole('button', { name: 'Check for updates' }).click();
  const dlg = app.getByRole('dialog', { name: 'Update available' });
  await expect(dlg).toContainText('TimeStack 0.2.0 is ready.');
  await expect(dlg.locator('.notes b')).toHaveText(['Added', 'Fixed']);
  await expect(dlg).toContainText('And 3 more changes.');
  await dlg.getByRole('button', { name: 'Later' }).click();
  await expect(dlg).toHaveCount(0);
  await expect(app.locator('.srow', { hasText: 'Check for updates' })).toContainText('TimeStack 0.2.0 is available.');
  await app.getByRole('button', { name: 'Check for updates' }).click();
  await app.getByRole('button', { name: 'Download and install' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('TimeStack 0.2.0 is installed.');
});

test('the Microsoft Store copy leaves updates to the Store and asks for no donation', async ({ app }) => {
  await app.goto('/?store');
  await expect(app.locator('.app')).toBeVisible();
  await settings(app, 'About');
  await expect(app.locator('.abouthd')).toContainText('· Microsoft Store ·');
  await expect(app.locator('.srow', { hasText: 'Updates' })).toContainText('The Microsoft Store keeps TimeStack up to date.');
  await expect(app.getByRole('button', { name: 'Open the Store' })).toBeVisible();
  await expect(app.getByRole('button', { name: 'Check for updates' })).toHaveCount(0);
  await expect(app.getByLabel('Get preview builds')).toHaveCount(0);
  await expect(app.getByRole('button', { name: 'Support' })).toHaveCount(0);
  await expect(app.getByRole('button', { name: 'Star on GitHub' })).toBeVisible();
});

test('a copy from GitHub says which build it is', async ({ app }) => {
  await settings(app, 'About');
  await expect(app.locator('.abouthd')).not.toContainText('Microsoft Store');
  await expect(app.getByRole('button', { name: 'Support' })).toBeVisible();
});
