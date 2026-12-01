import { test, expect, nav, settings, subpage } from './fixtures';

test('live sync and busy holds are started and stopped in Settings › Accounts', async ({ app }) => {
  await subpage(app, 'Accounts', 'Copies in other calendars');
  await expect(app.locator('.notyet', { hasText: 'Add a Google, Microsoft or CalDAV account' })).toBeVisible();
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: /^Google/ }).click();
  await app.getByRole('button', { name: /^Sign in with/ }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Signed in to');
  await subpage(app, 'Accounts', 'Copies in other calendars');
  await app.getByRole('button', { name: 'New copy' }).click();
  await app.getByLabel('Copy space').selectOption({ label: 'Work' });
  await expect(app.getByLabel('Copy target')).toContainText('New “TimeStack · Work” at Google');
  await app.getByRole('button', { name: 'Create copy' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Work is copied to TimeStack · Work.');
  await expect(app.locator('.srow', { hasText: 'Live sync · Work' })).toContainText('Event details → TimeStack · Work (Google)');
  await expect(app.getByRole('dialog')).toHaveCount(0);
  await app.getByRole('button', { name: 'New copy' }).click();
  await app.getByRole('radio', { name: /^Busy times only/ }).check();
  await app.getByLabel('Copy space').selectOption({ label: 'Life' });
  await expect(app.getByLabel('Copy target').locator('option', { hasText: 'New “TimeStack' })).toHaveCount(0);
  await app.getByRole('button', { name: 'Create copy' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Life shows as busy in');
  await app.clock.runFor(1000);
  await app.reload();
  await subpage(app, 'Accounts', 'Copies in other calendars');
  await expect(app.locator('.srow', { hasText: 'Busy holds · Life' })).toBeVisible();
  await app.getByRole('button', { name: 'More for Live sync · Work' }).click();
  await app.getByRole('menuitem', { name: 'Stop copying' }).click();
  await expect(app.locator('.srow', { hasText: 'Live sync · Work' })).toHaveCount(0);
});

test('a space is exported as an .ics file', async ({ app }) => {
  await nav(app, 'Calendar');
  await app.getByRole('button', { name: 'Export .ics', exact: true }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText(/Saved TimeStack - .+\.ics to your Downloads folder\./);
});
