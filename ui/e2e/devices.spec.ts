import { test, expect, nav } from './fixtures';

async function devices(app: import('@playwright/test').Page) {
  await nav(app, 'Settings');
  await app.locator('.snav').getByRole('button', { name: 'Devices and sharing' }).click();
}

test('an account is created, devices are listed, and sync runs', async ({ app }) => {
  await devices(app);
  await app.getByLabel('Sync server').fill('sync.example.com');
  await app.getByLabel('Account email').fill('ana@example.com');
  await app.getByLabel('Account password').fill('short');
  await app.getByRole('button', { name: 'Create account' }).click();
  await expect(app.locator('.toast')).toContainText('Type the server address, starting with https://.');
  await app.getByLabel('Sync server').fill('https://sync.example.com/');
  await app.getByRole('button', { name: 'Create account' }).click();
  await expect(app.locator('.toast').last()).toContainText('Use a password of at least 10 characters.');
  await app.getByLabel('Account password').fill('a long password');
  await app.getByRole('button', { name: 'Create account' }).click();
  await expect(app.locator('.toast').last()).toContainText('Your TimeStack account is ready.');
  await expect(app.locator('.srow', { hasText: 'Signed in as ana@example.com' })).toContainText('https://sync.example.com');
  await expect(app.locator('.srow', { hasText: 'LAPTOP' })).toBeVisible();
  await app.getByRole('button', { name: 'Sync now' }).click();
  await expect(app.locator('.toast').last()).toContainText('2 changes arrived.');
  await app.getByRole('button', { name: 'Sign out', exact: true }).first().click();
  await expect(app.getByLabel('Sync server')).toBeVisible();
});

test('subscribe links and the booking page are set up', async ({ app }) => {
  await devices(app);
  await app.getByLabel('Sync server').fill('https://sync.example.com');
  await app.getByLabel('Account email').fill('ana@example.com');
  await app.getByLabel('Account password').fill('a long password');
  await app.getByRole('button', { name: 'Create account' }).click();
  await app.getByLabel('Subscribe link for Life').check();
  await expect(app.locator('.srow', { hasText: 'Life' }).locator('.feedurl')).toHaveText('https://sync.example.com/feeds/life-sample.ics');
  await app.getByLabel('Booking page', { exact: true }).check();
  await expect(app.locator('.toast').last()).toContainText('Choose a link name for the booking page.');
  await app.getByLabel('Booking link name').fill('Ana-Lee');
  await app.getByLabel('Booking link name').press('Tab');
  await expect(app.locator('.srow', { hasText: 'Booking page' }).first()).toContainText('https://sync.example.com/book/ana-lee');
});
