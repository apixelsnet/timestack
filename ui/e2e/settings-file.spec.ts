import { test, expect, settings } from './fixtures';

// Export settings and Import settings (docs/features/29-storage-backup-and-import.md).
test('settings export to a file and import from one, keeping this PC\'s own', async ({ app }) => {
  await settings(app, 'Backup and restore');
  const download = app.waitForEvent('download');
  await app.getByRole('button', { name: 'Export settings' }).click();
  const file = await download;
  expect(file.suggestedFilename()).toMatch(/^TimeStack settings \d{4}-\d{2}-\d{2}\.json$/);
  const text = await (await file.createReadStream()).toArray().then((c) => Buffer.concat(c).toString());
  const doc = JSON.parse(text);
  expect(doc.timestack).toBe('settings');
  expect(doc.spaces.length).toBeGreaterThan(0);
  expect(Object.keys(doc.settings)).not.toContain('autostart');
  await expect(app.locator('.toast:not([inert])')).toContainText('in Downloads');

  doc.settings.theme = 'dark';
  doc.spaces.push({ id: 'family', name: 'Family', color: '#8764B8', schedule: [null, null, null, null, null, null, null], hold: false, goalHours: null });
  await app.getByLabel('Settings file').setInputFiles({ name: 'x.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(doc)) });
  await expect(app.locator('.toast:not([inert])')).toContainText('Sign in to your accounts');
  await expect(app.locator('.titlebar .spaces')).toContainText('Family');
  await expect(app.locator('html')).toHaveAttribute('data-theme', 'dark');

  await app.getByLabel('Settings file').setInputFiles({ name: 'y.json', mimeType: 'application/json', buffer: Buffer.from('{"not":"ours"}') });
  await expect(app.locator('.toast:not([inert])')).toContainText('not a TimeStack settings file');
});
