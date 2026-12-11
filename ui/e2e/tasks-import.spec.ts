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

test('an account that may only read its tasks asks to be signed in again, and keeps its email when it is', async ({ app }) => {
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: /^Google/ }).click();
  await app.getByRole('button', { name: /^Sign in with/ }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Signed in to');
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Import tasks', exact: true }).click();
  await app.getByLabel('Import from', { exact: true }).selectOption({ label: 'Google Tasks (ana.sample@gmail.com)' });
  await app.getByRole('dialog').getByRole('button', { name: 'Import tasks' }).click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText('They stay in step from now on.');

  // As an account added before 1.2, whose sign-in allows only reading tasks.
  const id = await app.evaluate(() => {
    const db = JSON.parse(localStorage.getItem('timestack-sample-v6') ?? '{}');
    const a = db.accounts.find((x: { user: string }) => x.user === 'ana.sample@gmail.com');
    db.taskRead = [a.id];
    localStorage.setItem('timestack-sample-v6', JSON.stringify(db));
    return a.id as string;
  });
  expect(id).toBeTruthy();
  await app.reload();
  await expect(app.locator('.app')).toBeVisible();

  // Today asks, and Not now waits until tomorrow.
  await nav(app, 'Today');
  const ask = app.locator('.hask.top', { hasText: 'ana.sample@gmail.com' });
  await expect(ask).toContainText('so the changes you make to tasks reach Google Tasks. Until then, they wait on this PC.');
  await ask.getByRole('button', { name: 'Not now: ana.sample@gmail.com' }).click();
  await expect(ask).toHaveCount(0);

  // Settings says so on the account and on the rail, and the account's menu has Sign in again.
  await settings(app, 'Accounts');
  await expect(app.locator('.rail .nav', { hasText: 'Settings' }).locator('.navmark')).toHaveAttribute('title', '1 account needs to be signed in again');
  const row = app.locator('.acct-row', { hasText: 'ana.sample@gmail.com' });
  await expect(row).toContainText('Sign in again to keep tasks in step with Google Tasks. Changes you make here wait on this PC until then.');
  await expect(row.locator('.stat')).toHaveText('Sign in again');
  await row.getByRole('button', { name: /^More/ }).click();
  await app.getByRole('menuitem', { name: 'Sign in again' }).click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Signed in again as ana.sample@gmail.com.');
  await expect(row).not.toContainText('Sign in again to keep tasks in step');
  await expect(app.locator('.acct-row', { hasText: 'ana.sample@gmail.com' })).toHaveCount(1);
  await expect(app.locator('.rail .nav', { hasText: 'Settings' }).locator('.navmark')).toHaveCount(0);
  await nav(app, 'Today');
  await expect(app.locator('.hask.top')).toHaveCount(0);
});
