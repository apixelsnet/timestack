import { test, expect, nav, settings } from './fixtures';

// Feature doc: docs/features/11-design.md (status marks)
test('Check connection shows not checked, checking, not connected in red and connected in green', async ({ app }) => {
  await nav(app, 'Settings');
  await app.locator('.snav').getByRole('button', { name: 'AI', exact: true }).click();
  await app.getByLabel('AI features').check();
  const row = app.locator('.srow', { hasText: 'Check connection' });
  const mark = row.locator('.stat');
  await expect(mark).toHaveAttribute('data-tone', 'off');
  await expect(mark).toHaveText('Not checked');

  await app.getByRole('button', { name: 'Check connection' }).click();
  await expect(mark).toHaveAttribute('data-tone', 'wait');
  await expect(mark).toHaveText('Checking…');
  await app.clock.runFor(1000);
  await expect(mark).toHaveAttribute('data-tone', 'bad');
  await expect(mark).toHaveText('Not connected');
  await expect(row).toContainText('Add an API key in Settings › AI first.');
  await expect(row).toHaveClass(/\bbad\b/);
  // Red marks beside AI in Settings and on the rail's Settings button.
  await expect(app.locator('.snav').getByRole('button', { name: /^AI :/ }).locator('.navmark')).toHaveAttribute('title', 'AI is not connected');
  await expect(app.locator('.rail .nav', { hasText: 'Settings' }).locator('.navmark')).toBeVisible();
  const red = await app.evaluate(() => {
    const p = document.createElement('p');
    p.style.color = 'var(--danger)';
    document.body.append(p);
    const c = getComputedStyle(p).color;
    p.remove();
    return c;
  });
  // Red even on the selected section, whose own icon is in the accent color.
  await expect(app.locator('.snav .navmark svg')).toHaveCSS('color', red);
  await expect(app.locator('.rail .navmark svg')).toHaveCSS('color', red);

  await app.getByRole('button', { name: 'Add key' }).click();
  await app.getByLabel('API key', { exact: true }).fill('sk-ant-sample');
  await app.getByRole('button', { name: 'Save key' }).click();
  await expect(app.getByRole('dialog')).toHaveCount(0);
  // A new key means the last check no longer counts.
  await expect(mark).toHaveAttribute('data-tone', 'off');
  await expect(row).toContainText('Not checked since the provider, address, model or key changed.');
  await expect(app.locator('.rail .navmark')).toHaveCount(0);
  await app.getByRole('button', { name: 'Check connection' }).click();
  await app.clock.runFor(1000);
  await expect(mark).toHaveAttribute('data-tone', 'ok');
  await expect(mark).toHaveText('Connected');
  await expect(row).toContainText(/Claude Opus 5\.5 answers\. Checked at \d{1,2}:\d{2}/);
  const green = await app.evaluate(() => {
    const p = document.createElement('p');
    p.style.color = 'var(--free)';
    document.body.append(p);
    const c = getComputedStyle(p).color;
    p.remove();
    return c;
  });
  await expect(mark).toHaveCSS('color', green);
  await expect(app.getByRole('button', { name: 'Check again' })).toBeVisible();

  // The result stays when you leave Settings and come back, until the model changes.
  await nav(app, 'Today');
  await nav(app, 'Settings');
  await app.locator('.snav').getByRole('button', { name: 'AI', exact: true }).click();
  await expect(mark).toHaveAttribute('data-tone', 'ok');
  await app.getByLabel('Model', { exact: true }).fill('claude-sonnet-5-5');
  await app.getByLabel('Model', { exact: true }).press('Tab');
  await expect(mark).toHaveAttribute('data-tone', 'off');
});

test('Accounts shows each account as connected, and a problem in red with the reason', async ({ app }) => {
  await settings(app, 'Accounts');
  const status = app.locator('.srow', { has: app.locator('b', { hasText: /^Status$/ }) });
  await expect(status.locator('.stat')).toHaveAttribute('data-tone', 'ok');
  await expect(status.locator('.stat')).toHaveText('All connected');
  await expect(app.locator('.acct-row', { hasText: 'Personal' }).locator('.stat')).toHaveText('Connected');

  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: /A calendar link/ }).click();
  await app.locator('#a-link').fill('https://fail.example/cal.ics');
  await app.locator('#a-name').fill('Broken link');
  await app.getByRole('button', { name: 'Subscribe' }).click();
  const broken = app.locator('.acct-row', { hasText: 'Broken link' });
  await expect(broken).toBeVisible();
  await app.getByRole('button', { name: 'Sync now' }).click();
  await expect(broken.locator('.stat')).toHaveAttribute('data-tone', 'bad');
  await expect(broken.locator('.stat')).toHaveText('Problem');
  await expect(broken).toHaveClass(/\bbad\b/);
  await expect(broken.locator('.err-text')).toHaveText('The server did not answer.');
  await expect(broken).toContainText('Last synced');
  await expect(status.locator('.stat')).toHaveAttribute('data-tone', 'bad');
  await expect(status).toContainText('1 of 3 accounts have a problem.');
  await expect(app.locator('.snav button', { hasText: 'Accounts' }).locator('.navmark')).toHaveAttribute('title', '1 account has a problem');
  await expect(app.locator('.rail .nav', { hasText: 'Settings' })).toContainText('1 account has a problem');

  await broken.getByRole('button', { name: /^More for/ }).click();
  await app.getByRole('menuitem', { name: 'Remove' }).click();
  await app.getByRole('dialog').getByRole('button', { name: 'Remove account' }).click();
  await expect(status.locator('.stat')).toHaveAttribute('data-tone', 'ok');
  await expect(app.locator('.rail .navmark')).toHaveCount(0);
});

// Feature doc: docs/features/14-mail-accounts-and-reading.md (a stalled IMAP server)
test('an account still on its first sync shows Syncing…, and Sync now says so', async ({ app }) => {
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: /Any other mailbox/ }).click();
  await app.locator('#m-name').fill('Big mailbox');
  await app.locator('#m-addr').fill('me@slow.example');
  await app.locator('#m-pw').fill('app-password');
  await app.locator('#m-imap').fill('imaps://imap.slow.example:993');
  await app.getByRole('button', { name: 'Add mailbox' }).click();
  const big = app.locator('.acct-row', { hasText: 'Big mailbox' });
  await expect(big.locator('.stat')).toHaveText('Syncing…');
  await expect(big.locator('.stat')).toHaveAttribute('data-tone', 'wait');
  const status = app.locator('.srow', { has: app.locator('b', { hasText: /^Status$/ }) });
  await expect(status.locator('.stat')).toHaveText('Syncing…');
  await expect(status).toContainText('Syncing Big mailbox. A first sync of a large mailbox can take a few minutes.');

  await app.getByRole('button', { name: 'Sync now' }).click();
  await expect(app.locator('.toast', { hasText: 'Big mailbox is still syncing.' })).toBeVisible();
  await expect(app.locator('.toast', { hasText: 'Everything is up to date.' })).toHaveCount(0);
  await expect(big.locator('.stat')).toHaveText('Syncing…');
  await expect(app.locator('.acct-row', { hasText: 'Personal' }).locator('.stat')).toHaveText('Connected');
});

test('Backups, updates and encryption show their state as a mark', async ({ app }) => {
  await settings(app, 'Backup');
  const now = app.locator('.srow', { hasText: 'Back up now' });
  await expect(now.locator('.stat')).toHaveText('Not set up');
  await expect(now.locator('.stat')).toHaveAttribute('data-tone', 'wait');
  await app.getByRole('button', { name: 'Set password' }).click();
  await app.getByLabel('New backup password').fill('correct horse');
  await app.getByLabel('Repeat the password').fill('correct horse');
  await app.getByRole('dialog').getByRole('button', { name: 'Set password' }).click();
  await expect(now.locator('.stat')).toHaveText('No backup yet');
  await app.getByRole('button', { name: 'Back up now' }).click();
  await expect(now.locator('.stat')).toHaveText('Backed up');
  await expect(now.locator('.stat')).toHaveAttribute('data-tone', 'ok');

  await settings(app, 'About');
  const upd = app.locator('.srow', { hasText: 'Check for updates' });
  await expect(upd.locator('.stat')).toHaveText('Not checked');
  await app.getByRole('button', { name: 'Check for updates' }).click();
  await app.getByRole('dialog', { name: 'Update available' }).getByRole('button', { name: 'Later' }).click();
  await expect(upd.locator('.stat')).toHaveText('Update available');
  await expect(upd.locator('.stat')).toHaveAttribute('data-tone', 'new');

  await settings(app, 'Privacy and security');
  await expect(app.locator('.srow', { hasText: 'Encryption' }).locator('.stat')).toHaveAttribute('data-tone', 'ok');
});

test('an account can be synced alone, and set to sync only when asked', async ({ app }) => {
  await settings(app, 'Accounts');
  const row = app.locator('.acct-row', { hasText: 'Personal' });
  await row.getByRole('button', { name: /^More for/ }).click();
  await app.getByRole('menuitem', { name: 'Sync now' }).click();
  await expect(row.locator('.stat')).toHaveText('Syncing…');
  await expect(row.locator('.stat')).toHaveText('Connected');
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Personal is up to date.');

  await row.getByRole('button', { name: /^More for/ }).click();
  await app.getByRole('menuitem', { name: 'Turn off automatic sync' }).click();
  await expect(row).toContainText('Automatic sync is off');
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Automatic sync is off for Personal. Use Sync now to sync it.');
  await app.reload();
  await settings(app, 'Accounts');
  await expect(row, 'kept').toContainText('Automatic sync is off');
  await row.getByRole('button', { name: /^More for/ }).click();
  await app.getByRole('menuitem', { name: 'Turn on automatic sync' }).click();
  await expect(row).not.toContainText('Automatic sync is off');
});
