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
