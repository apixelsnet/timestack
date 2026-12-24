import { test, expect, nav, settings } from './fixtures';
import type { Page } from '@playwright/test';

// Contacts in step with an account's address book (docs/features/38-contacts.md). The sample account has
// Sam Lee, who is in Contacts too, and Lena Novak.

const KEY = 'timestack-sample-v6';
const toast = (app: Page) => app.locator('.toast:not([inert])').last();
const account = (app: Page) => app.locator('.acct-row', { hasText: 'ana.sample@gmail.com' });

async function addGoogle(app: Page) {
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: /^Google/ }).click();
  await app.getByRole('button', { name: /^Sign in with/ }).click();
  await expect(toast(app)).toContainText('Signed in to');
  await settings(app, 'Accounts');
}
async function menu(app: Page, item: string) {
  await account(app).getByRole('button', { name: /^More/ }).click();
  await app.getByRole('menuitem', { name: item, exact: true }).click();
}
async function turnOn(app: Page) {
  await addGoogle(app);
  await menu(app, 'Sync contacts');
  await app.getByRole('dialog').getByRole('button', { name: 'Sync contacts' }).click();
  await expect(toast(app)).toContainText('2 people are in step with Google Contacts.');
}
const row = (app: Page, label: string) => app.locator('.pcard .row', { hasText: label });

test('contacts of an account come in, and someone on both sides becomes one person', async ({ app }) => {
  await addGoogle(app);
  await menu(app, 'Sync contacts');
  const dlg = app.getByRole('dialog', { name: 'Sync contacts' });
  await expect(dlg).toContainText('Encryption keys and favorites always stay on this PC.');
  await expect(dlg).toContainText('Your browser may open so you can sign in again');
  await app.keyboard.press('Escape');
  await expect(dlg).toHaveCount(0);
  await expect(account(app)).not.toContainText('Contacts synced');

  await menu(app, 'Sync contacts');
  await dlg.getByRole('button', { name: 'Sync contacts' }).click();
  await expect(toast(app)).toContainText('2 people are in step with Google Contacts.');
  await expect(dlg).toHaveCount(0);
  await expect(account(app)).toContainText('Contacts synced');

  await nav(app, 'Contacts');
  await expect(app.locator('.prow')).toHaveCount(3);
  await app.locator('.prow', { hasText: 'Sam Lee' }).click();
  await expect(row(app, 'Phone')).toHaveText([/\+1 555 0100/, /\+1 555 0199/]);
  await expect(row(app, 'Kept in')).toContainText('Google Contacts');
  await app.locator('.prow', { hasText: 'Priya Shah' }).click();
  await expect(row(app, 'Kept in')).toContainText('This PC only');
});

test('someone new goes to the account unless it says otherwise, and stays where they are kept', async ({ app }) => {
  await turnOn(app);
  await nav(app, 'Contacts');
  await app.getByRole('button', { name: 'New', exact: true }).click();
  await expect(app.getByLabel('Kept in')).toHaveValue(/.+/);
  await app.getByLabel('Name', { exact: true }).fill('Omar Haddad');
  await app.getByRole('button', { name: 'Create person' }).click();
  await expect(row(app, 'Kept in')).toContainText('Google Contacts');
  // Once in the account, they stay in it.
  await app.getByRole('button', { name: 'Edit', exact: true }).click();
  await expect(app.getByLabel('Kept in')).toHaveAttribute('readonly', '');
  await app.getByRole('button', { name: 'Cancel' }).click();

  await app.getByRole('button', { name: 'New', exact: true }).click();
  await app.getByLabel('Name', { exact: true }).fill('Only Here');
  await app.getByLabel('Kept in').selectOption({ label: 'This PC only' });
  await app.getByRole('button', { name: 'Create person' }).click();
  await expect(row(app, 'Kept in')).toContainText('This PC only');
  // And can be added to it later.
  await app.getByRole('button', { name: 'Edit', exact: true }).click();
  await app.getByLabel('Kept in').selectOption({ label: 'Google Contacts' });
  await app.getByRole('button', { name: 'Save changes' }).click();
  await expect(row(app, 'Kept in')).toContainText('Google Contacts');
});

test('deleting says where, and Undo takes it back', async ({ app }) => {
  await turnOn(app);
  await nav(app, 'Contacts');
  await app.locator('.prow', { hasText: 'Lena Novak' }).click();
  await app.locator('.pcard').getByRole('button', { name: 'Delete' }).click();
  await expect(toast(app)).toContainText('Deleted Lena Novak, here and in Google Contacts.');
  await expect(app.locator('.prow', { hasText: 'Lena Novak' })).toHaveCount(0);
  await toast(app).getByRole('button', { name: 'Undo' }).click();
  await expect(app.locator('.prow', { hasText: 'Lena Novak' })).toHaveCount(1);
  await expect(row(app, 'Kept in')).toContainText('Google Contacts');
});

test('stopping keeps everyone, and removing the account too', async ({ app }) => {
  await turnOn(app);
  await menu(app, 'Stop syncing contacts');
  await expect(toast(app)).toContainText('Contacts of Google are no longer synced. Everyone stays, here and there.');
  await expect(account(app)).not.toContainText('Contacts synced');
  await nav(app, 'Contacts');
  await expect(app.locator('.prow')).toHaveCount(3);
  await app.locator('.prow', { hasText: 'Lena Novak' }).click();
  await expect(row(app, 'Kept in')).toHaveCount(0);

  // Turned on again, nobody is there twice; removing the account leaves everyone here.
  await settings(app, 'Accounts');
  await menu(app, 'Sync contacts');
  await app.getByRole('dialog').getByRole('button', { name: 'Sync contacts' }).click();
  await expect(toast(app)).toContainText('2 people are in step');
  await menu(app, 'Remove');
  await app.getByRole('dialog').getByRole('button', { name: 'Remove account' }).click();
  await expect(account(app)).toHaveCount(0);
  await nav(app, 'Contacts');
  await expect(app.locator('.prow')).toHaveCount(3);
});

test('an account whose sign-in does not allow contacts asks for it', async ({ app }) => {
  await turnOn(app);
  await app.evaluate((key) => {
    const db = JSON.parse(localStorage.getItem(key) ?? '{}');
    db.contactRefused = db.contactSync;
    localStorage.setItem(key, JSON.stringify(db));
  }, KEY);
  await app.reload();
  await expect(app.locator('.app')).toBeVisible();
  await settings(app, 'Accounts');
  await expect(account(app)).toContainText('Sign in again to sync contacts with Google Contacts. Changes you make here wait on this PC until then.');
  await account(app).getByRole('button', { name: 'Sign in again' }).click();
  await expect(toast(app)).toContainText('Signed in again as ana.sample@gmail.com.');
  await expect(account(app)).not.toContainText('Sign in again to sync contacts');
});

test('Contacts offers the sync, and a mailbox alone has none', async ({ app }) => {
  await settings(app, 'Accounts');
  await app.locator('.acct-row', { hasText: 'ana@example.com' }).getByRole('button', { name: /^More/ }).click();
  await expect(app.getByRole('menuitem', { name: 'Sync now' })).toBeVisible();
  await expect(app.getByRole('menuitem', { name: 'Sync contacts' })).toHaveCount(0);
  await app.keyboard.press('Escape');
  await nav(app, 'Contacts');
  await expect(app.locator('.pempty')).not.toContainText('Sync contacts');
  await addGoogle(app);
  await nav(app, 'Contacts');
  await app.getByRole('button', { name: 'Sync contacts with Google Contacts' }).click();
  await expect(app.getByRole('dialog', { name: 'Sync contacts' })).toBeVisible();
});

test('a form’s Cancel button speaks the chosen language', async ({ app }) => {
  await settings(app, 'Language and time');
  await app.locator('.sbody').getByRole('combobox', { name: 'Language', exact: true }).selectOption('de');
  await expect(app.locator('html')).toHaveAttribute('lang', 'de');
  await app.locator('.snav button', { hasText: 'Konten' }).click();
  await app.getByRole('button', { name: 'Aufgaben importieren', exact: true }).click();
  await expect(app.getByRole('dialog').getByRole('button', { name: 'Abbrechen' })).toBeVisible();
});
