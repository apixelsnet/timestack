import { test as base, expect } from '@playwright/test';
import { NOW, settings } from './fixtures';

// First-start setup (docs/features/35-first-start-setup.md). The sample shows it with ?welcome.
const test = base;

test.beforeEach(async ({ page }) => {
  await page.clock.install({ time: NOW });
  await page.goto('/?welcome');
  await expect(page.getByRole('heading', { name: 'Welcome to TimeStack' })).toBeVisible();
});

test('a new user goes through spaces, accounts, reminders and backups', async ({ page }) => {
  await page.getByRole('button', { name: 'Set up TimeStack' }).click();

  // Spaces: rename Work, delete Studio, add two, set a color, and drag Reading to the top.
  await expect(page.getByText('Step 1 of 4')).toBeVisible();
  const space = page.getByRole('dialog', { name: /^(New|Edit) space$/ }), rows = page.locator('.welcome .glist .srow');
  const menu = async (name: string, item: string) => {
    await page.getByRole('button', { name: `More for ${name}` }).click();
    await page.getByRole('menuitem', { name: item }).click();
  };
  await menu('Work', 'Edit');
  await space.getByLabel('Name').fill('Job');
  await space.getByRole('button', { name: 'Save changes' }).click();
  await expect(rows.filter({ hasText: 'Job' })).toBeVisible();
  await expect(space).toHaveCount(0);
  await menu('Studio', 'Delete');
  await page.getByRole('button', { name: 'New space' }).click();
  await space.getByRole('button', { name: 'Health' }).click();
  await space.getByRole('button', { name: 'Create space' }).click();
  await expect(rows.filter({ hasText: 'Health' })).toBeVisible();
  await expect(space).toHaveCount(0);
  await page.getByRole('button', { name: 'New space' }).click();
  await expect(space.getByRole('button', { name: 'Health' }), 'offered only once').toHaveCount(0);
  await space.getByLabel('Name').fill('Reading');
  await space.getByRole('button', { name: 'Color #498205' }).click();
  await expect(space.getByRole('button', { name: 'Color #498205' })).toHaveAttribute('aria-pressed', 'true');
  await space.getByRole('button', { name: 'Create space' }).click();
  await expect(rows.filter({ hasText: 'Reading' })).toBeVisible();
  await expect(space).toHaveCount(0);
  await page.getByRole('button', { name: 'Reorder Reading' }).scrollIntoViewIfNeeded();
  const from = await page.getByRole('button', { name: 'Reorder Reading' }).boundingBox();
  const to = await page.getByRole('button', { name: 'Reorder Life' }).boundingBox();
  if (!from || !to) throw new Error('no drag handles');
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width / 2, to.y + 4, { steps: 12 });
  await page.mouse.up();
  await expect(rows.first()).toContainText('Reading');
  await page.getByRole('button', { name: 'Next' }).click();

  // Accounts: a calendar link through the usual dialog.
  await expect(page.getByRole('heading', { name: 'Calendars and mail' })).toBeVisible();
  // Opened from the setup straight on a form: no Back to a second list, Cancel returns to the setup.
  await page.getByRole('button', { name: /^iCloud, Fastmail/ }).click();
  const dlg = page.getByRole('dialog', { name: 'Add a CalDAV account' });
  await expect(dlg).toBeVisible();
  await expect(dlg.getByRole('button', { name: 'Back', exact: true })).toHaveCount(0);
  await dlg.getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByRole('heading', { name: 'Add a CalDAV account' })).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Calendars and mail' })).toBeVisible();
  await page.getByRole('button', { name: /A calendar link/ }).click();
  await page.locator('#a-link').fill('https://example.com/holidays.ics');
  await page.locator('#a-name').fill('Holidays');
  await page.getByRole('button', { name: 'Subscribe' }).click();
  await expect(page.locator('.wacct', { hasText: 'Holidays' })).toBeVisible();
  await page.getByRole('button', { name: 'Next' }).click();

  // Reminders and startup.
  await expect(page.getByText('Step 3 of 4')).toBeVisible();
  await page.getByLabel('Start with Windows').uncheck();
  await expect(page.getByLabel('When Windows starts')).toHaveCount(0);
  await page.getByLabel('Event reminders').selectOption('15');
  await page.getByRole('button', { name: 'Next' }).click();

  // Backups: too short a password is refused, then backups turn on.
  const on = page.getByRole('button', { name: 'Turn on backups' });
  await page.getByLabel('Backup password', { exact: true }).fill('short');
  await page.getByLabel('Repeat the password').fill('short');
  await expect(on, 'at least 8 characters').toBeDisabled();
  await page.getByLabel('Backup password', { exact: true }).fill('a long backup password');
  await expect(on, 'typed twice').toBeDisabled();
  await page.getByLabel('Repeat the password').fill('a long backup password');
  await page.getByRole('button', { name: 'Turn on backups' }).click();
  await expect(page.getByText(/Backups are on/)).toBeVisible();
  await page.getByRole('button', { name: 'Next' }).click();

  await expect(page.getByRole('heading', { name: 'You are ready' })).toBeVisible();
  await page.getByRole('button', { name: 'Start using TimeStack' }).click();
  await expect(page.locator('.welcome')).toHaveCount(0);

  // What was chosen is in place.
  const spaces = page.locator('.titlebar .spaces');
  for (const name of ['Job', 'Health', 'Reading']) await expect(spaces).toContainText(name);
  await expect(spaces).not.toContainText('Studio');
  await settings(page, 'Spaces');
  await expect(page.locator('.sbody .glist .srow').first()).toContainText('Reading');
  await settings(page, 'General');
  await expect(page.getByLabel('Start with Windows')).not.toBeChecked();
  await settings(page, 'Notifications');
  await expect(page.getByLabel('Event reminders')).toHaveValue('15');

  // Settings › General › Run setup brings it back; Skip setup closes it.
  await settings(page, 'General');
  await page.getByRole('button', { name: 'Run setup' }).click();
  await expect(page.getByRole('heading', { name: 'Welcome to TimeStack' })).toBeVisible();
  await page.getByRole('button', { name: 'Skip setup' }).click();
  await expect(page.locator('.welcome')).toHaveCount(0);
});

test('the last space cannot be deleted', async ({ page }) => {
  await page.getByRole('button', { name: 'Set up TimeStack' }).click();
  for (const name of ['Life', 'Work', 'Studio']) {
    await page.getByRole('button', { name: `More for ${name}` }).click();
    await page.getByRole('menuitem', { name: 'Delete' }).click();
  }
  await expect(page.getByText('Keep at least one space.')).toBeVisible();
  await expect(page.locator('.welcome .glist .srow')).toHaveCount(1);
});

test('someone with another PC imports their settings, then signs in to accounts', async ({ page }) => {
  await page.getByRole('button', { name: 'I already use TimeStack' }).click();
  await expect(page.getByRole('heading', { name: 'Bring your things from another PC' })).toBeVisible();
  const file = { timestack: 'settings', version: 1, exported: '2026-11-24', settings: { theme: 'dark', appLock: true, autostart: false }, spaces: [{ id: 'health', name: 'Health', color: '#498205', schedule: [null, null, null, null, null, null, null], hold: false, goalHours: 3 }] };
  await page.getByLabel('Settings file').setInputFiles({ name: 'TimeStack settings 2026-11-24.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(file)) });
  await expect(page.getByRole('heading', { name: 'Calendars and mail' })).toBeVisible();
  await expect(page.locator('.toast:not([inert])')).toContainText('Now sign in to your accounts');
  await expect(page.locator('.titlebar .spaces')).toContainText('Health');
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
});

test('someone with another PC is sent to restore a backup', async ({ page }) => {
  await page.getByRole('button', { name: 'I already use TimeStack' }).click();
  await expect(page.getByRole('heading', { name: 'Bring your things from another PC' })).toBeVisible();
  await page.getByRole('button', { name: 'Restore a backup' }).click();
  await expect(page.getByRole('heading', { name: 'Backup and restore' })).toBeVisible();
  await expect(page.locator('.toast:not([inert])')).toContainText('Choose the folder with your backups');
});

test('shortcuts wait until setup is done', async ({ page }) => {
  await page.keyboard.press('Control+K');
  await expect(page.locator('.palette')).toHaveCount(0);
  await page.getByRole('button', { name: 'Skip setup' }).click();
  await page.keyboard.press('Control+K');
  await expect(page.locator('.palette')).toBeVisible();
});
