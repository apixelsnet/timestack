import { test, expect, nav } from './fixtures';

// Search words and saved searches in Mail (docs/features/10-filters-and-lenses.md).

test('search words narrow the list, show as chips, and come out again', async ({ app }) => {
  await nav(app, 'Mail');
  const q = app.getByRole('combobox', { name: 'Search mail' });

  // The words offered while the box is empty.
  await q.focus();
  const help = app.getByRole('group', { name: 'Search words' });
  await expect(help).toContainText('has:file');
  await help.getByRole('button', { name: /^from:/ }).click();
  await expect(q).toHaveValue('from:');

  // People for from:, chosen with the keyboard.
  await q.pressSequentially('pri');
  const people = app.getByRole('listbox', { name: 'People' });
  await expect(people.getByRole('option').first()).toContainText('priya@contoso.com');
  await q.press('Enter');
  await expect(q).toHaveValue('from:priya@contoso.com ');
  await expect(app.locator('.msg', { hasText: 'Invitation: Roadmap review' })).toHaveCount(1);
  await expect(app.locator('.msg', { hasText: 'Q4 numbers' })).toHaveCount(0);
  await expect(app.locator('.qchips .chip', { hasText: 'From: priya@contoso.com' })).toBeVisible();

  // A chip takes its word out.
  await q.fill('from:kim is:unread lunch');
  await expect(app.locator('.qchips .chip')).toHaveText(['From: kim×', 'Unread×']);
  await expect(app.locator('.msg')).toHaveCount(0);
  await expect(app.getByRole('button', { name: 'Save search' }), 'only once a search finds email').toHaveCount(0);
  await app.getByRole('button', { name: 'Remove From: kim' }).click();
  await expect(q).toHaveValue('is:unread lunch');
  await expect(app.locator('.msg', { hasText: 'Lunch on Friday?' })).toHaveCount(1);

  // in: looks in a folder of your own, by name, from any list.
  await q.fill('is:lost');
  await expect(app.locator('.qchips .chip')).toHaveText(['Searched as text: is:lost×']);
  await q.fill('in:Office');
  await expect(app.locator('.qchips .chip')).toHaveText(['In: Office×']);
  await expect(app.locator('.msg', { hasText: 'Parking garage closed Monday' })).toHaveCount(1);
  await q.fill('in:archive from:jordan');
  await expect(app.locator('.msg', { hasText: 'Re: Venue for the team offsite' }).first()).toBeVisible();
});

test('a saved search shows in the folder pane and the palette, and is edited and deleted in Settings', async ({ app }) => {
  await nav(app, 'Mail');
  const q = app.getByRole('combobox', { name: 'Search mail' });
  await q.fill('from:priya');
  // People are offered for from:; Esc closes the list.
  await expect(app.getByRole('listbox', { name: 'People' })).toBeVisible();
  await q.press('Escape');
  await app.getByRole('button', { name: 'Save search' }).click();
  const dlg = app.getByRole('dialog', { name: 'Save search' });
  await expect(dlg.getByLabel('Search')).toHaveValue('from:priya');
  await expect(dlg.getByLabel('Name')).toHaveValue('From: priya');
  await dlg.getByLabel('Name').fill('From Priya');
  await dlg.getByRole('button', { name: 'Save search' }).click();
  await expect(dlg).toHaveCount(0);

  // In the pane, with its unread emails; it looks in every folder but Spam and Trash.
  await q.fill('');
  const saved = app.locator('#pane-searches .fold', { hasText: 'From Priya' });
  await expect(saved.locator('.n b')).toHaveText('1');
  await saved.click();
  await expect(app.locator('.mlist-h h2')).toHaveText('From Priya');
  await expect(app.locator('.msg', { hasText: 'Invitation: Roadmap review' })).toHaveCount(1);
  // Her encrypted email is in Archive.
  await expect(app.locator('.msg')).toHaveCount(2);

  // The palette opens it too.
  await app.locator('.mnav .fold', { hasText: 'Sent' }).first().click();
  await app.keyboard.press('Control+k');
  await app.locator('.palette.cmd input').fill('priya');
  await expect(app.locator('.ci', { hasText: 'From Priya' })).toBeVisible();
  await app.keyboard.press('Enter');
  await expect(app.locator('.mlist-h h2')).toHaveText('From Priya');

  // Settings › Mail › Saved searches: edit, then delete with Undo.
  await nav(app, 'Settings');
  await app.locator('.snav button', { hasText: 'Mail' }).click();
  await app.getByRole('button', { name: 'Manage: Saved searches' }).click();
  await app.getByRole('button', { name: 'Edit From Priya' }).click();
  const edit = app.getByRole('dialog', { name: 'Edit saved search' });
  await edit.getByLabel('Name').fill('Priya');
  await edit.getByRole('button', { name: 'Save changes' }).click();
  await expect(app.locator('.sbody .srow b', { hasText: 'Priya' }).first()).toHaveText('Priya');
  await app.getByRole('button', { name: 'More for Priya' }).click();
  await app.getByRole('menuitem', { name: 'Delete' }).click();
  await expect(app.getByText('No saved searches yet')).toBeVisible();
  await nav(app, 'Mail');
  await expect(app.locator('#pane-searches')).toHaveCount(0);
  await expect(app.locator('.mlist-h h2')).not.toHaveText('Priya');
});
