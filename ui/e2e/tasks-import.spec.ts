import { test, expect, nav, settings } from './fixtures';

test('tasks are imported from Todoist once, then checked off from Today', async ({ app }) => {
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Import tasks', exact: true }).click();
  await app.getByLabel('Import from', { exact: true }).selectOption('todoist');
  await app.getByLabel('Todoist API token').fill('wrong');
  await app.getByLabel('Import into space').selectOption({ label: 'Work' });
  await app.getByRole('dialog').getByRole('button', { name: 'Import tasks' }).click();
  await expect(app.getByRole('dialog').getByRole('alert')).toContainText('Todoist did not accept that token.');
  await app.getByLabel('Todoist API token').fill('sample-token');
  await app.getByRole('dialog').getByRole('button', { name: 'Import tasks' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Imported 2 tasks into Work.');
  await expect(app.getByRole('dialog')).toHaveCount(0);
  await app.getByRole('button', { name: 'Import tasks', exact: true }).click();
  await app.getByLabel('Import into space').selectOption({ label: 'Work' });
  await app.getByLabel('Todoist API token').fill('sample-token');
  await app.getByRole('dialog').getByRole('button', { name: 'Import tasks' }).click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Imported 0 tasks into Work; 2 were here already.');
  await nav(app, 'Today');
  const task = app.locator('.task', { hasText: 'Mix the intro track' });
  await expect(task).toBeVisible();
  await task.click();
  await expect(task).toHaveClass(/done/);
});

test('Google Tasks are imported with the account and stay in step until stopped', async ({ app }) => {
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: /^Google/ }).click();
  await app.getByRole('button', { name: /^Sign in with/ }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Signed in to');
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Import tasks', exact: true }).click();
  await app.getByLabel('Import from', { exact: true }).selectOption({ label: 'Google Tasks (ana.sample@gmail.com)' });
  await expect(app.getByLabel('Todoist API token')).toHaveCount(0);
  await app.getByRole('dialog').getByRole('button', { name: 'Import tasks' }).click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Imported 2 tasks into');
  await expect(app.locator('.toast:not([inert])').last()).toContainText('They stay in step from now on.');
  await nav(app, 'Today');
  await expect(app.locator('.task', { hasText: 'Call the plumber' })).toBeVisible();

  // The account's menu stops it; the tasks stay.
  await settings(app, 'Accounts');
  const row = app.locator('.acct-row', { hasText: 'ana.sample@gmail.com' });
  await row.getByRole('button', { name: /^More/ }).click();
  await app.getByRole('menuitem', { name: 'Stop syncing tasks' }).click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText('are no longer kept in step. They stay here as they are.');
  await row.getByRole('button', { name: /^More/ }).click();
  await expect(app.getByRole('menuitem', { name: 'Stop syncing tasks' })).toHaveCount(0);
  await app.keyboard.press('Escape');
  await nav(app, 'Today');
  await expect(app.locator('.task', { hasText: 'Call the plumber' })).toBeVisible();
});
