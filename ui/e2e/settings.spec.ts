import { test, expect, settings } from './fixtures';

test('settings search finds a page', async ({ app }) => {
  await settings(app, 'General');
  await app.getByPlaceholder('Find a setting').fill('quiet');
  await app.locator('.sres').first().click();
  await expect(app.locator('.sbody h2')).toHaveText('Notifications');
});

test('theme and accent apply right away and persist', async ({ app }) => {
  await settings(app, 'Appearance');
  await app.locator('.sbody .seg button', { hasText: 'Dark' }).click();
  await expect(app.locator('html')).toHaveAttribute('data-theme', 'dark');
  await app.clock.runFor(1000);
  await app.reload();
  await expect(app.locator('html')).toHaveAttribute('data-theme', 'dark');
});

test('spaces: rename, color, add, reorder, delete and undo', async ({ app }) => {
  await settings(app, 'Spaces');
  const rows = app.locator('.sbody .glist .srow'), box = app.getByRole('dialog');
  const menu = async (name: string, item: string) => {
    await app.getByRole('button', { name: `More for ${name}` }).click();
    await app.getByRole('menuitem', { name: item }).click();
  };
  await menu('Studio', 'Edit');
  await box.getByLabel('Name').fill('work');
  await expect(box.getByRole('alert')).toContainText('There is already a space called work.');
  await expect(box.getByRole('button', { name: 'Save changes' })).toBeDisabled();
  await box.getByLabel('Name').fill('Music');
  await box.getByRole('button', { name: 'Color #498205' }).click();
  await box.getByRole('button', { name: 'Save changes' }).click();
  await expect(app.locator('.spc', { hasText: 'Music' })).toBeVisible();
  await expect(rows.nth(2).locator('.spcolor')).toHaveCSS('background-color', 'rgb(73, 130, 5)');
  await expect(box).toHaveCount(0);
  await app.getByRole('button', { name: 'New space' }).click();
  await box.getByRole('button', { name: 'Health' }).click();
  await expect(box.getByLabel('Name')).toHaveValue('Health');
  await box.getByRole('button', { name: 'Create space' }).click();
  await expect(app.locator('.spc', { hasText: 'Health' })).toBeVisible();
  await expect(box).toHaveCount(0);
  await app.getByRole('button', { name: 'Reorder Health' }).press('ArrowUp');
  await expect(rows.nth(2)).toContainText('Health');
  await expect(app.getByRole('button', { name: 'Reorder Health' })).toBeFocused();
  await menu('Health', 'Delete');
  await expect(app.locator('.spc', { hasText: 'Health' })).toHaveCount(0);
  await app.locator('.toast:not([inert])').last().getByRole('button', { name: 'Undo' }).click();
  await expect(rows.nth(2)).toContainText('Health');
  await menu('Health', 'Delete');
  await expect(app.locator('.spc', { hasText: 'Health' })).toHaveCount(0);
});

test('a shortcut can be recorded, conflicts are refused, and reset', async ({ app }) => {
  await settings(app, 'Keyboard');
  const row = app.locator('.srow', { hasText: 'Command palette' });
  await row.getByRole('button', { name: 'Change' }).click();
  await app.keyboard.press('n');
  await expect(row).toContainText('already the shortcut for Quick add');
  await app.keyboard.press('Control+p');
  await expect(row.locator('.kbds')).toContainText('P');
  await app.keyboard.press('Control+p');
  await expect(app.locator('.palette.cmd')).toBeVisible();
  await app.keyboard.press('Escape');
  await app.getByRole('button', { name: 'Reset' }).first().click();
  await expect(row.locator('.kbds')).toContainText('K');
});

test('text size and 12-hour time apply', async ({ app }) => {
  await settings(app, 'Language and time');
  await app.locator('.sbody .seg button', { hasText: '12-hour' }).click();
  await settings(app, 'Accessibility');
  await app.getByLabel('Text size').selectOption('125');
  await expect(app.locator('html')).toHaveAttribute('style', /zoom: 1.25/);
  await app.locator('.rail .nav', { hasText: 'Today' }).click();
  await expect(app.locator('.next .w')).toContainText('AM');
});

test('a test reminder can be sent', async ({ app }) => {
  await settings(app, 'Notifications');
  await app.getByRole('button', { name: 'Send a test reminder' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Sent a test reminder');
});

test('event reminders and the morning digest turn off from their own dropdown', async ({ app }) => {
  await settings(app, 'Notifications');
  await expect(app.getByLabel('Event reminders')).toHaveValue('10');
  await expect(app.getByLabel('Morning digest')).toHaveValue('07:30');
  await app.getByLabel('Event reminders').selectOption({ label: 'Never' });
  await app.getByLabel('Morning digest').selectOption({ label: 'Off' });
  await app.clock.runFor(1000);
  await app.reload();
  await settings(app, 'Notifications');
  await expect(app.getByLabel('Event reminders')).toHaveValue('-1');
  await expect(app.getByLabel('Morning digest')).toHaveValue('off');
  await app.getByLabel('Event reminders').selectOption('15');
  await expect(app.getByLabel('Event reminders')).toHaveValue('15');
  await app.clock.runFor(1000);
  await app.reload();
  await settings(app, 'Notifications');
  await expect(app.getByLabel('Event reminders')).toHaveValue('15');
  await expect(app.getByLabel('Morning digest')).toHaveValue('off');
});

test('spaces have no active hours to set', async ({ app }) => {
  await settings(app, 'Spaces');
  await expect(app.getByRole('button', { name: /^Active hours/ })).toHaveCount(0);
  await expect(app.getByText('Switch spaces on a schedule')).toHaveCount(0);
  await expect(app.getByLabel('Show other spaces as busy')).toBeVisible();
});
