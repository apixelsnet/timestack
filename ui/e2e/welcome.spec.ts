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

  // Spaces: rename Work, drop Studio, Life on evenings and weekends.
  await expect(page.getByText('Step 1 of 4')).toBeVisible();
  await page.getByLabel('Name of Work').fill('Job');
  await page.getByLabel('Keep Studio').uncheck();
  await page.getByLabel('Active hours for Life').selectOption('evenings');
  await page.getByRole('button', { name: 'Next' }).click();

  // Accounts: a calendar link through the usual dialog.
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
  await page.getByLabel('Reminder time').selectOption('15');
  await page.getByRole('button', { name: 'Next' }).click();

  // Backups: too short a password is refused, then backups turn on.
  await page.getByLabel('Backup password').fill('short');
  await page.getByRole('button', { name: 'Turn on backups' }).click();
  await expect(page.locator('.toast')).toContainText('at least 8 characters');
  await page.getByLabel('Backup password').fill('a long backup password');
  await page.getByRole('button', { name: 'Turn on backups' }).click();
  await expect(page.getByText(/Backups are on/)).toBeVisible();
  await page.getByRole('button', { name: 'Next' }).click();

  await expect(page.getByRole('heading', { name: 'You are ready' })).toBeVisible();
  await page.getByRole('button', { name: 'Start using TimeStack' }).click();
  await expect(page.locator('.welcome')).toHaveCount(0);

  // What was chosen is in place.
  const spaces = page.locator('.titlebar .spaces');
  await expect(spaces).toContainText('Job');
  await expect(spaces).not.toContainText('Studio');
  await settings(page, 'General');
  await expect(page.getByLabel('Start with Windows')).not.toBeChecked();
  await settings(page, 'Notifications');
  await expect(page.getByLabel('Reminder time')).toHaveValue('15');

  // Settings › General › Run setup brings it back; Skip setup closes it.
  await settings(page, 'General');
  await page.getByRole('button', { name: 'Run setup' }).click();
  await expect(page.getByRole('heading', { name: 'Welcome to TimeStack' })).toBeVisible();
  await page.getByRole('button', { name: 'Skip setup' }).click();
  await expect(page.locator('.welcome')).toHaveCount(0);
});

test('keeping no space is not allowed', async ({ page }) => {
  await page.getByRole('button', { name: 'Set up TimeStack' }).click();
  for (const name of ['Life', 'Work', 'Studio']) await page.getByLabel(`Keep ${name}`).uncheck();
  await expect(page.getByText('Keep at least one space.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Next' })).toBeDisabled();
});

test('someone with another PC is sent to restore a backup', async ({ page }) => {
  await page.getByRole('button', { name: 'I already use TimeStack' }).click();
  await expect(page.getByRole('heading', { name: 'Bring your things from another PC' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Sign in', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: 'Restore a backup' }).click();
  await expect(page.getByRole('heading', { name: 'Backup and restore' })).toBeVisible();
  await expect(page.locator('.toast')).toContainText('Choose the folder with your backups');
});

test('shortcuts wait until setup is done', async ({ page }) => {
  await page.keyboard.press('Control+K');
  await expect(page.locator('.palette')).toHaveCount(0);
  await page.getByRole('button', { name: 'Skip setup' }).click();
  await page.keyboard.press('Control+K');
  await expect(page.locator('.palette')).toBeVisible();
});
