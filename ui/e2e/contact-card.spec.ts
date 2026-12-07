import { test, expect, nav } from './fixtures';

// A person's email and files: the card in Contacts, and the card from an email (docs/features/38-contacts.md).

test('a contact shows their recent email, which opens in Mail, and Show all searches it', async ({ app }) => {
  await app.locator('.rail .nav', { hasText: 'Contacts' }).click();
  await app.locator('.prow', { hasText: 'Priya Shah' }).click();
  const recent = app.getByRole('region', { name: 'Recent email' });
  await expect(recent.getByRole('button', { name: /Invitation: Roadmap review/ })).toBeVisible();
  await expect(recent.getByRole('button', { name: /Encrypted email/ })).toBeVisible();
  await recent.getByRole('button', { name: /Invitation: Roadmap review/ }).click();
  await expect(app.locator('.mlist-h h2')).toHaveText('All mail');
  await expect(app.getByRole('combobox', { name: 'Search mail' })).toHaveValue('with:priya@contoso.com');
  await expect(app.locator('h2', { hasText: 'Invitation: Roadmap review' })).toBeVisible();

  await app.locator('.rail .nav', { hasText: 'Contacts' }).click();
  await app.locator('.prow', { hasText: 'Sam Lee' }).click();
  await app.getByRole('region', { name: 'Recent email' }).getByRole('button', { name: 'Show all' }).click();
  await expect(app.getByRole('combobox', { name: 'Search mail' })).toHaveValue('with:sam@example.com');
  await expect(app.locator('.qchips .chip')).toHaveText(['With: sam@example.com×']);
  await expect(app.locator('.msg', { hasText: 'Lunch on Friday?' })).toHaveCount(1);
});

test('the sender of an email opens their card, which closes with Esc and offers Contacts', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Q4 numbers' }).click();
  const name = app.getByRole('button', { name: 'Kim Park', exact: true });
  await name.click();
  const card = app.getByRole('dialog', { name: 'Kim Park' });
  await expect(card).toBeFocused();
  await expect(card).toContainText('kim@contoso.com');
  await expect(card.getByRole('region', { name: 'Recent email' })).toContainText('Q4 numbers');
  await expect(card.getByRole('button', { name: 'Add to Contacts' })).toBeVisible();
  await app.keyboard.press('Escape');
  await expect(card).toHaveCount(0);
  await expect(name).toBeFocused();

  // Search their email.
  await name.click();
  await card.getByRole('button', { name: 'Search their email' }).click();
  await expect(card).toHaveCount(0);
  await expect(app.getByRole('combobox', { name: 'Search mail' })).toHaveValue('with:kim@contoso.com');

  // Add to Contacts opens a new person with their name and address.
  await app.locator('.msg', { hasText: 'Q4 numbers' }).click();
  await app.getByRole('button', { name: 'Kim Park', exact: true }).click();
  await app.getByRole('dialog', { name: 'Kim Park' }).getByRole('button', { name: 'Add to Contacts' }).click();
  await expect(app.getByLabel('Name', { exact: true })).toHaveValue('Kim Park');
  await expect(app.getByLabel('Email 1')).toHaveValue('kim@contoso.com');
});
