import { test, expect, nav, settings } from './fixtures';

test('inbox, stacks, counts and reading', async ({ app }) => {
  await nav(app, 'Mail');
  await expect(app.locator('.mlist-h h2')).toHaveText('All inboxes');
  await expect(app.locator('.rail .nav .badge')).toBeVisible();
  await expect(app.locator('.msg', { hasText: 'Alex Rivera' })).toHaveCount(0);
  await app.locator('.fold.sub', { hasText: 'Newsletters' }).click();
  await expect(app.locator('.msg')).toHaveCount(1);
  await app.locator('.fold', { hasText: 'All inboxes' }).click();
  const lunch = app.locator('.msg', { hasText: 'Lunch on Friday?' });
  await expect(lunch).toHaveClass(/unread/);
  await lunch.click();
  await expect(app.locator('.mread h2')).toHaveText('Lunch on Friday?');
  await expect(lunch).not.toHaveClass(/unread/);
  await expect(app.locator('.paper iframe')).toBeVisible();
  await expect(app.locator('.thread-old', { hasText: 'Sam, lunch next week?' })).toBeVisible();
});

test('archive with undo, star, pin and mute', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Q4 numbers' }).click();
  await app.locator('.mread-bar').getByRole('button', { name: 'Archive' }).click();
  await expect(app.locator('.msg', { hasText: 'Q4 numbers' })).toHaveCount(0);
  await app.locator('.toast:not([inert])').getByRole('button', { name: 'Undo' }).click();
  await expect(app.locator('.msg', { hasText: 'Q4 numbers' })).toHaveCount(1);
  await app.locator('.msg', { hasText: 'Q4 numbers' }).click();
  await app.locator('.mread-bar').getByRole('button', { name: /Star/ }).click();
  await expect(app.locator('.msg', { hasText: 'Q4 numbers' })).toContainText('Starred');
  await app.getByRole('button', { name: 'Pin', exact: true }).click();
  await expect(app.locator('.msg').first()).toContainText('Q4 numbers');
  await app.getByRole('button', { name: 'Mute', exact: true }).click();
  await expect(app.locator('.msg', { hasText: 'Q4 numbers' })).toContainText('Muted');
});

test('snooze puts the email on the calendar and hides it', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Lunch on Friday?' }).click();
  await app.locator('.mread-bar').getByRole('button', { name: 'Snooze' }).click();
  await app.getByRole('menuitem', { name: /Tomorrow morning/ }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Snoozed until');
  await expect(app.locator('.msg', { hasText: 'Lunch on Friday?' })).toHaveCount(0);
  await app.locator('.fold', { hasText: 'Snoozed' }).click();
  await expect(app.locator('.msg', { hasText: 'Lunch on Friday?' })).toHaveCount(1);
  await nav(app, 'Calendar');
  await expect(app.locator('.ev', { hasText: 'Email: Lunch on Friday?' })).toBeVisible();
});

test('the screener allows and blocks new senders', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.fold', { hasText: 'Screener' }).click();
  await app.locator('.msg', { hasText: 'Alex Rivera' }).click();
  await expect(app.locator('.banner')).toContainText('First email from alex.rivera@newmail.example');
  await app.getByRole('button', { name: 'Allow' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('can reach your inbox');
  await app.locator('.fold', { hasText: 'All inboxes' }).click();
  await expect(app.locator('.msg', { hasText: 'Alex Rivera' })).toHaveCount(1);
});

test('attachments, suggestions and email to task', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.fold', { hasText: 'Attachments' }).click();
  await expect(app.locator('.msg.file')).toHaveCount(3);
  await app.locator('.fold', { hasText: 'All inboxes' }).click();
  await app.locator('.msg', { hasText: 'Your flight to Tokyo' }).click();
  await expect(app.locator('.banner')).toContainText('Flight SH123 to Tokyo Haneda');
  await app.getByRole('button', { name: 'Add to calendar' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Added “Flight SH123 to Tokyo Haneda” to your calendar');
  await app.locator('.msg', { hasText: 'Q4 numbers' }).click();
  await app.locator('.mread-bar').getByRole('button', { name: 'Task' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Added “Reply: Q4 numbers” to today’s tasks');
  await nav(app, 'Today');
  await expect(app.locator('.task', { hasText: 'Reply: Q4 numbers' })).toBeVisible();
});

test('compose sends after Undo time, and Undo brings it back', async ({ app }) => {
  await nav(app, 'Mail');
  await app.getByRole('button', { name: 'New mail' }).click();
  await app.locator('#cTo').fill('sam@example.com');
  await app.locator('#cSubj').fill('Pictures');
  await app.locator('#cBody').click();
  await app.keyboard.type('Here they are.');
  await app.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Sending');
  await app.locator('.toast:not([inert])').getByRole('button', { name: 'Undo' }).click();
  await expect(app.locator('#cSubj')).toHaveValue('Pictures');
  await app.getByRole('button', { name: 'Send', exact: true }).click();
  await app.clock.runFor(11_000);
  await app.locator('.fold', { hasText: 'Sent' }).click();
  await expect(app.locator('.msg', { hasText: 'Pictures' })).toHaveCount(1);
});

test('reply, keyboard, search and images', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Lunch on Friday?' }).click();
  await app.keyboard.press('r');
  await expect(app.locator('#cTo')).toHaveValue('sam@example.com');
  await expect(app.locator('#cSubj')).toHaveValue('Re: Lunch on Friday?');
  await app.getByRole('button', { name: 'Discard' }).click();
  await app.locator('.search input').fill('slide');
  await expect(app.locator('.msg')).toHaveCount(1);
  await app.locator('.search input').fill('');
  await app.locator('.msg', { hasText: 'This week in Rust' }).click();
  await expect(app.locator('.imgbar')).toBeVisible();
  await app.getByRole('button', { name: 'Show images' }).click();
  await expect(app.locator('.imgbar')).toHaveCount(0);
  await app.locator('.mread h2').click();
  await app.keyboard.press('e');
  await expect(app.locator('.msg', { hasText: 'This week in Rust' })).toHaveCount(0);
});

test('Today lists email that needs you', async ({ app }) => {
  await expect(app.locator('.fe', { hasText: 'Lunch on Friday?' })).toBeVisible();
  await app.locator('.fe', { hasText: 'Lunch on Friday?' }).getByRole('button', { name: 'Reply' }).click();
  await expect(app.locator('#cSubj')).toHaveValue('Re: Lunch on Friday?');
});

test('a mailbox can be added', async ({ app }) => {
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: /Any other mailbox/ }).click();
  await expect(app.locator('#m-imap')).toHaveValue('imaps://imap.fastmail.com:993');
  await app.locator('#m-addr').fill('me@fastmail.example');
  await app.locator('#m-pw').fill('wrong');
  await app.getByRole('button', { name: 'Add mailbox' }).click();
  await expect(app.locator('.modal [role=alert]')).toContainText('did not accept');
  await app.locator('#m-pw').fill('app-password');
  await app.getByRole('button', { name: 'Add mailbox' }).click();
  await expect(app.locator('.acct-row', { hasText: 'me@fastmail.example' })).toContainText('Mailbox (IMAP)');
});

test('a click outside Add a mailbox keeps what was typed', async ({ app }) => {
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: /Any other mailbox/ }).click();
  await app.locator('#m-addr').fill('me@fastmail.example');
  await app.locator('.scrim').click({ position: { x: 8, y: 8 } });
  await expect(app.locator('#m-addr')).toHaveValue('me@fastmail.example');
  await app.keyboard.press('Escape');
  await expect(app.locator('.modal')).toHaveCount(0);
});

test('an address on your own domain signs in with another name', async ({ app }) => {
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: /Any other mailbox/ }).click();
  await app.locator('#m-svc').selectOption('icloud');
  await expect(app.locator('.modal')).toContainText('type your @icloud.com address as the sign-in name');
  await expect(app.locator('.modal-h p')).toHaveText('The password is kept in Windows Credential Manager.');
  await app.locator('#m-addr').fill('me@own-domain.example');
  await app.locator('#m-login').fill('me@icloud.com');
  await app.locator('#m-pw').fill('app-password');
  await app.getByRole('button', { name: 'Add mailbox' }).click();
  await expect(app.locator('.acct-row', { hasText: 'me@own-domain.example' })).toContainText('(signs in as me@icloud.com)');
});

test('a mailbox takes other addresses in bulk and sends from them', async ({ app }) => {
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: /Any other mailbox/ }).click();
  await app.locator('#m-svc').selectOption('icloud');
  await app.locator('#m-addr').fill('pixels@own-domain.example');
  await app.locator('#m-login').fill('me@icloud.com');
  await app.locator('#m-pw').fill('app-password');
  await app.locator('#m-aliases').fill('hello@own-domain.example, Sales@own-domain.example');
  await app.getByRole('button', { name: 'Add mailbox' }).click();
  const row = app.locator('.acct-row', { hasText: 'pixels@own-domain.example' });
  await expect(row).toContainText('2 other addresses');

  // Paste a longer list later; a mistake is named and nothing is saved.
  await row.getByRole('button', { name: 'Addresses' }).click();
  await expect(app.locator('#ad-list')).toHaveValue('hello@own-domain.example\nsales@own-domain.example');
  await app.locator('#ad-list').fill('hello@own-domain.example\nsales@own-domain.example\nbilling@own-domain.example; support@own-domain.example\nnot-an-address');
  await app.getByRole('button', { name: 'Save' }).click();
  await expect(app.locator('.modal [role=alert]')).toContainText('not-an-address');
  await app.locator('#ad-list').fill('hello@own-domain.example\nsales@own-domain.example\nbilling@own-domain.example; support@own-domain.example\npixels@own-domain.example');
  await app.getByRole('button', { name: 'Save' }).click();
  await expect(row).toContainText('4 other addresses');

  // New mail can send from any of them.
  await nav(app, 'Mail');
  await app.getByRole('button', { name: 'New mail' }).click();
  await expect(app.locator('#cFrom option', { hasText: 'billing@own-domain.example' })).toHaveCount(1);
  await app.locator('#cFrom').selectOption({ label: 'pixels@own-domain.example · support@own-domain.example' });
  await app.locator('#cTo').fill('friend@example.com');
  await app.locator('#cSubj').fill('From the support address');
  await app.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Sending');
  await app.clock.runFor(11_000);
  await app.locator('.fold', { hasText: 'Sent' }).click();
  await app.locator('.msg', { hasText: 'From the support address' }).click();
  await expect(app.locator('.mread')).toContainText('support@own-domain.example');
});

test('an invitation is accepted, then shows as on the calendar', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Invitation: Roadmap review' }).click();
  await app.locator('.banner').getByRole('button', { name: 'Accept' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Accepted “Roadmap review”. It is on your calendar.');
  await expect(app.locator('.banner')).toContainText('On your calendar');
  await app.locator('.banner').getByRole('button', { name: 'Show' }).click();
  await expect(app.locator('.detail h4')).toHaveText('Roadmap review');
});

test('unsubscribe archives the newsletter', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'This week in Rust' }).click();
  await app.locator('.mread-bar').getByRole('button', { name: 'Unsubscribe' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Unsubscribed.');
  await expect(app.locator('.msg', { hasText: 'This week in Rust' })).toHaveCount(0);
});

test('rules and automatic replies are kept in Settings › Mail', async ({ app }) => {
  await settings(app, 'Mail');
  await app.getByLabel('Rule words').fill('github.com');
  await app.getByLabel('Rule action').selectOption('stack:updates');
  await app.getByRole('button', { name: 'Add rule' }).click();
  await expect(app.locator('.srow', { hasText: 'When the sender contains “github.com”' })).toContainText('Put it in Updates');
  await expect(app.locator('.provnote', { hasText: 'Away for Tokyo' })).toBeVisible();
  await app.getByRole('button', { name: 'Use those dates' }).click();
  await app.getByLabel('Automatic replies').check();
  await expect(app.locator('.srow', { hasText: 'Automatic replies' }).first()).toContainText('Gmail and Outlook answer on their servers');
  await app.clock.runFor(1000);
  await app.reload();
  await settings(app, 'Mail');
  await expect(app.getByLabel('Automatic replies')).toBeChecked();
  await expect(app.locator('.srow', { hasText: 'github.com' })).toBeVisible();
});
