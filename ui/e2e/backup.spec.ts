import { test, expect, nav, settings, subpage } from './fixtures';

test('a backup needs a password, is made, and restores with the right password', async ({ app }) => {
  await settings(app, 'Backup');
  await expect(app.getByRole('button', { name: 'Back up now' })).toBeDisabled();
  await app.getByRole('button', { name: 'Set password' }).click();
  const box = app.getByRole('dialog'), set = box.getByRole('button', { name: 'Set password' });
  await box.getByLabel('New backup password').fill('short');
  await box.getByLabel('Repeat the password').fill('short');
  await expect(set, 'at least 8 characters').toBeDisabled();
  await box.getByLabel('New backup password').fill('correct horse');
  await expect(set, 'typed twice').toBeDisabled();
  await box.getByLabel('Repeat the password').fill('correct horse');
  await set.click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Backup password set.');
  await app.getByRole('button', { name: 'Back up now' }).click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText(/Backed up to TimeStack backup 2026-11-24 \d{6}\.tsbackup\./);
  await subpage(app, 'Backup', 'Restore a backup');
  const row = app.locator('.bkrow').first();
  await expect(row).toContainText('.tsbackup');
  await row.getByRole('button', { name: /^Restore/ }).click();
  await expect(box).toContainText('replaces what has the same name');
  await box.getByLabel('Backup password').fill('wrong password');
  await box.getByRole('button', { name: 'Restore backup' }).click();
  await expect(box.getByRole('alert')).toContainText('The password is wrong');
  await expect(box.getByLabel('Backup password'), 'not kept').toHaveValue('');
  await box.getByLabel('Backup password').fill('correct horse');
  await box.getByRole('button', { name: 'Restore backup' }).click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText(/Restored \d+ events and tasks/);
});

test('Storage counts the mail kept on this PC', async ({ app }) => {
  await settings(app, 'Storage');
  await expect(app.locator('.srow', { hasText: 'Mail on this PC' })).toContainText(/\d+ emails, /);
  await app.getByRole('button', { name: 'Free up space' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Nothing to remove.');
});

test('email files and Thunderbird are imported into a mailbox Archive', async ({ app }) => {
  await settings(app, 'Import');
  const eml = 'From: Old Friend <old@friend.example>\r\nTo: ana@example.com\r\nSubject: Letter from 2019\r\n\r\nHello from the past.\r\n';
  await app.getByLabel('Email files').setInputFiles({ name: 'letter.eml', mimeType: 'message/rfc822', buffer: Buffer.from(eml) });
  await expect(app.locator('.toast:not([inert])')).toContainText('Imported 1 email.');
  await app.getByLabel('Email files').setInputFiles({ name: 'letter.eml', mimeType: 'message/rfc822', buffer: Buffer.from(eml) });
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Imported 0 emails; 1 were here already.');
  await expect(app.locator('.srow', { hasText: 'Fastmail' })).toContainText('ana@fastmail.example');
  await app.locator('.srow', { hasText: 'Local Folders › Inbox' }).getByRole('button', { name: 'Import' }).click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Imported 1 email.');
  await app.locator('.srow', { hasText: 'Fastmail' }).getByRole('button', { name: 'Add mailbox' }).click();
  await expect(app.locator('#m-imap')).toHaveValue('imaps://imap.fastmail.com:993');
  await expect(app.locator('#m-addr')).toHaveValue('ana@fastmail.example');
  await app.keyboard.press('Escape');
  await nav(app, 'Mail');
  await app.locator('.fold', { hasText: 'Archive' }).click();
  await expect(app.locator('.msg', { hasText: 'Letter from 2019' })).toHaveCount(1);
  await expect(app.locator('.msg', { hasText: 'Thunderbird letter' })).toHaveCount(1);
});
