import { test, expect, nav, settings, subpage, more } from './fixtures';

test('inbox, stacks, counts and reading', async ({ app }) => {
  await nav(app, 'Mail');
  await expect(app.locator('.mlist-h h2')).toHaveText('All inboxes');
  await expect(app.locator('.rail .nav .badge')).toBeVisible();
  // A new sender's first email goes straight to the inbox.
  await expect(app.locator('.msg', { hasText: 'Alex Rivera' })).toHaveCount(1);
  await app.locator('.fold.sub', { hasText: 'Newsletters' }).click();
  await expect(app.locator('.msg')).toHaveCount(1);
  await app.locator('.fold', { hasText: 'All inboxes' }).click();
  const lunch = app.locator('.msg', { hasText: 'Lunch on Friday?' });
  await expect(lunch).toHaveClass(/unread/);
  await lunch.click();
  await expect(app.locator('.mread h2')).toHaveText('Lunch on Friday?');
  await expect(lunch).not.toHaveClass(/unread/);
  await expect(app.locator('.paper iframe')).toBeVisible();
  // The earlier email, in Sent and not in this list, is part of the conversation and opens in place.
  await expect(app.locator('.convo-row')).toHaveCount(1);
  await expect(app.locator('.convo-row')).toContainText('YouSam, lunch next week?');
  await app.locator('.convo-row').click();
  const earlier = app.locator('.convo-msg:not(.cur)');
  await expect(earlier.locator('button.convo-who')).toHaveAttribute('aria-expanded', 'true');
  await expect(earlier.frameLocator('iframe').locator('body')).toContainText('Sam, lunch next week? Ana');
  await expect(app.locator('.mread h2')).toHaveText('Lunch on Friday?');
  await earlier.locator('button.convo-who').click();
  await expect(app.locator('.convo-msg:not(.cur)')).toHaveCount(0);
  await expect(app.locator('.convo-row')).toHaveCount(1);
});

test('a long conversation shows on one page: the first email, how many more, the latest in full, quotes folded', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.fold', { hasText: 'Archive' }).click();
  await app.locator('.msg', { hasText: 'Booked for March 12' }).click();
  await expect(app.locator('.convo-bar')).toContainText('6 emails in this conversation');
  // First email, "2 more emails", then the two before the open one.
  await expect(app.locator('.convo-stacked')).toBeVisible();
  await expect(app.locator('.convo-row')).toHaveCount(3);
  await expect(app.locator('.convo-row').first()).toContainText('can you look for a venue');
  await expect(app.locator('.convo-more')).toHaveText('2 more emails');
  // The open email shows its own words; the email it quotes waits behind Show quoted text.
  const body = app.locator('.convo-msg.cur .paper iframe').contentFrame().locator('body');
  await expect(body).toContainText('Booked for March 12 and 13.');
  await expect(body.locator('.gmail_quote_container')).toBeHidden();
  await app.getByRole('button', { name: 'Show quoted text' }).click();
  await expect(body.locator('.gmail_quote_container')).toBeVisible();
  await expect(body).toContainText('Great, please book those days.');
  await app.getByRole('button', { name: 'Hide quoted text' }).click();
  await expect(body.locator('.gmail_quote_container')).toBeHidden();

  await app.locator('.convo-more').click();
  await expect(app.locator('.convo-row')).toHaveCount(5);
  await app.getByRole('button', { name: 'Expand all' }).click();
  await expect(app.locator('button.convo-who[aria-expanded="true"]')).toHaveCount(5);
  const second = app.locator('.convo-msg').nth(1);
  await expect(second.frameLocator('iframe').locator('body')).toContainText('Lakeside Lodge or the Harbor Center');
  await expect(second.frameLocator('iframe').locator('.gmail_quote_container')).toBeHidden();
  // Reply from an earlier email quotes that email.
  await second.getByRole('button', { name: 'Reply', exact: true }).click();
  await expect(app.locator('.compose')).toBeVisible();
  await app.locator('.compose').getByRole('button', { name: 'Close' }).click();
  await app.getByRole('button', { name: 'Collapse all' }).click();
  await expect(app.locator('.convo-msg:not(.cur)')).toHaveCount(0);
});

test('Reading view: cards and chat show the same conversation; stacked follows the dark theme, designed email stays as sent', async ({ app }) => {
  // Cards: each email on a card with Reply, Reply all and Forward under it.
  await settings(app, 'Mail');
  await expect(app.getByLabel('Reading view')).toHaveValue('stacked');
  await app.getByLabel('Reading view').selectOption('cards');
  await nav(app, 'Mail');
  await app.locator('.fold', { hasText: 'Archive' }).click();
  await app.locator('.msg', { hasText: 'Booked for March 12' }).click();
  await expect(app.locator('.convo-cards .convo-row')).toHaveCount(3);
  await expect(app.locator('.convo-msg.cur .convo-foot').getByRole('button')).toHaveText(['Reply', 'Reply all', 'Forward']);
  // Chat: bubbles, the person's own on the right, without the quoted email.
  await settings(app, 'Mail');
  await app.getByLabel('Reading view').selectOption('chat');
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Booked for March 12' }).click();
  await expect(app.locator('.convo-chat .cv-bubble')).toHaveCount(4);
  await expect(app.locator('.cv-msg.me')).toHaveCount(2);
  await expect(app.locator('.cv-msg.cur .cv-bubble')).toHaveText('Booked for March 12 and 13. See you there.');
  await app.locator('.cv-msg.cur').getByRole('button', { name: 'Open as email' }).click();
  await expect(app.locator('.cv-msg.cur .paper iframe')).toBeVisible();
  await expect(app.locator('.convo-more')).toHaveText('2 more emails');

  // Stacked in the dark theme: a simple email takes the window's colors, and the sun button shows it on white.
  await settings(app, 'Mail');
  await app.getByLabel('Reading view').selectOption('stacked');
  await app.emulateMedia({ colorScheme: 'dark' });
  await nav(app, 'Mail');
  await app.locator('.fold', { hasText: 'All inboxes' }).click();
  await app.locator('.msg', { hasText: 'Lunch on Friday?' }).click();
  const cur = app.locator('.convo-msg.cur');
  await expect(cur.locator('.paper.plain')).toHaveCount(1);
  await cur.getByRole('button', { name: 'Show on white, as sent' }).click();
  await expect(cur.locator('.paper.plain')).toHaveCount(0);
  await expect(cur.locator('.paper')).toHaveCSS('background-color', 'rgb(255, 255, 255)');
  // A designed email (its own tables and colors) stays on white in the dark theme, with no sun button.
  await app.locator('.msg', { hasText: 'This week in Rust' }).click();
  await expect(cur.locator('.paper')).toHaveCount(1);
  await expect(cur.locator('.paper.plain')).toHaveCount(0);
  await expect(cur.locator('.paper')).toHaveCSS('background-color', 'rgb(255, 255, 255)');
  await expect(cur.getByRole('button', { name: 'Show on white, as sent' })).toHaveCount(0);
  await expect(cur.frameLocator('iframe').locator('td').first()).toHaveCSS('background-color', 'rgb(27, 58, 92)');
  // In the light theme every email is on white, as sent.
  await app.emulateMedia({ colorScheme: 'light' });
  await app.locator('.msg', { hasText: 'Lunch on Friday?' }).click();
  await expect(app.locator('.convo-msg.cur .paper')).toHaveCount(1);
  await expect(app.locator('.convo-msg.cur .paper.plain')).toHaveCount(0);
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
  await more(app, 'Pin to the top of the list');
  await expect(app.locator('.msg').first()).toContainText('Q4 numbers');
  await more(app, 'Mute this conversation');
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

test('attachments, suggestions and email to task', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.fold', { hasText: 'Attachments' }).click();
  await expect(app.locator('.msg.file')).toHaveCount(5);
  await app.locator('.fold', { hasText: 'All inboxes' }).click();
  await app.locator('.msg', { hasText: 'Your flight to Tokyo' }).click();
  await expect(app.locator('.banner')).toContainText('Flight SH123 to Tokyo Haneda');
  await app.getByRole('button', { name: 'Add to calendar' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Added “Flight SH123 to Tokyo Haneda” to your calendar');
  await app.locator('.msg', { hasText: 'Q4 numbers' }).click();
  await more(app, 'Make a task from this email');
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

test('send later at a date and time of your own', async ({ app }) => {
  await nav(app, 'Mail');
  await app.getByRole('button', { name: 'New mail' }).click();
  await app.locator('#cTo').fill('sam@example.com');
  await app.locator('#cSubj').fill('Quarterly figures');
  await app.getByRole('button', { name: 'Send later' }).click();
  await app.getByRole('menuitem', { name: 'Choose a date and time…' }).click();
  const pick = app.getByRole('group', { name: 'Send at a date and time' });
  // Starts an hour from now, rounded up to 15 minutes.
  await expect(pick.getByLabel('Send on')).toHaveValue('2026-11-24');
  await expect(pick.getByLabel('Send at time')).toHaveValue('11:45');
  await pick.getByLabel('Send at time').fill('09:00');
  await pick.getByRole('button', { name: 'Schedule' }).click();
  await expect(pick).toContainText('Choose a time at least a minute from now.');
  await pick.getByLabel('Send on').fill('2026-12-03');
  await pick.getByLabel('Send at time').fill('09:30');
  await pick.getByLabel('Send at time').press('Enter');
  await expect(app.locator('.toast:not([inert])')).toContainText('Scheduled for Thu, Dec 3, 09:30');
  // It waits in Scheduled, with its time, until it goes or Send now sends it; Sent does not list it.
  await app.clock.runFor(60_000);
  const scheduled = app.locator('.mnav .fold', { hasText: 'Scheduled' });
  await expect(scheduled.locator('.n')).toHaveText('1');
  await app.locator('.mnav .fold', { hasText: 'Sent' }).click();
  await expect(app.getByRole('region', { name: 'Waiting to send' })).toHaveCount(0);
  await scheduled.click();
  const waiting = app.getByRole('region', { name: 'Scheduled' });
  await expect(waiting).toContainText('Quarterly figures');
  await expect(waiting).toContainText('Scheduled for Thu, Dec 3, 09:30');
  await waiting.getByRole('button', { name: 'Send now' }).click();
  await expect(waiting).toHaveCount(0);
  await expect(app.locator('.mlist .empty')).toContainText('Nothing is scheduled.');
  await expect(scheduled.locator('.n')).toHaveText('');
  await app.locator('.mnav .fold', { hasText: 'Sent' }).click();
  await expect(app.locator('.msg', { hasText: 'Quarterly figures' })).toHaveCount(1);
});

test('an email the server refuses stays in Sent as not sent, with the reason, and can be changed', async ({ app }) => {
  await nav(app, 'Mail');
  await app.getByRole('button', { name: 'New mail' }).click();
  await app.locator('#cTo').fill('nobody@fail.example');
  await app.locator('#cSubj').fill('Invoice 42');
  await app.getByRole('button', { name: 'Send', exact: true }).click();
  await app.clock.runFor(11_000);
  await expect(app.locator('.toast:not([inert])')).toContainText('Not sent yet: The server refused the message');
  const notice = app.getByRole('alert').filter({ hasText: '1 email is not sent yet' });
  await expect(notice).toBeVisible();
  await notice.getByRole('button', { name: 'Show' }).click();
  const waiting = app.getByRole('region', { name: 'Waiting to send' });
  await expect(waiting).toContainText('Not sent: The server refused the message: 550 mailbox unavailable. Tries again at');
  await waiting.getByRole('button', { name: 'Edit' }).click();
  await expect(app.locator('#cTo')).toHaveValue('nobody@fail.example');
  await expect(app.locator('#cSubj')).toHaveValue('Invoice 42');
  await expect(waiting).toHaveCount(0);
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

test('an email opened from Today, or marked as read there, no longer needs you', async ({ app }) => {
  const needs = (subject: string) => app.locator('.fe', { hasText: subject });
  // Mail still shows a search that does not find it.
  await nav(app, 'Mail');
  await app.getByLabel('Search mail').fill('Tokyo');
  await expect(app.locator('.msg', { hasText: 'Q4 numbers' })).toHaveCount(0);
  await nav(app, 'Today');
  await needs('Q4 numbers').getByRole('button', { name: 'Open' }).click();
  await expect(app.locator('.mread h2')).toContainText('Q4 numbers');
  await nav(app, 'Today');
  await expect(needs('Lunch on Friday?')).toBeVisible();
  await expect(needs('Q4 numbers')).toHaveCount(0);
  await needs('Lunch on Friday?').getByRole('button', { name: 'Mark as read' }).click();
  await expect(needs('Lunch on Friday?')).toHaveCount(0);
  await app.locator('.toast:not([inert])', { hasText: 'Marked as read.' }).getByRole('button', { name: 'Undo' }).click();
  await expect(needs('Lunch on Friday?')).toBeVisible();
});

test('the notification of one email opens it, and of several the inbox', async ({ app }) => {
  await app.goto('/?cmd=mail:m1');
  await expect(app.locator('.mread h2')).toContainText('Lunch on Friday?');
  await expect(app.locator('.msg', { hasText: 'Lunch on Friday?' })).not.toHaveClass(/unread/);
  await app.goto('/?cmd=inbox');
  await expect(app.locator('.mlist-h h2')).toHaveText('All inboxes');
  await expect(app.locator('.msg', { hasText: 'Q4 numbers' })).toBeVisible();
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
  await expect(app.locator('.modal-h p')).toHaveText('The password is kept safe on this PC. Privacy policy');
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
  await row.getByRole('button', { name: /^More for/ }).click();
  await app.getByRole('menuitem', { name: 'Edit addresses' }).click();
  await expect(app.locator('#ad-list')).toHaveValue('hello@own-domain.example\nsales@own-domain.example');
  await app.locator('#ad-list').fill('hello@own-domain.example\nsales@own-domain.example\nbilling@own-domain.example; support@own-domain.example\nnot-an-address');
  await app.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await expect(app.locator('.modal [role=alert]')).toContainText('not-an-address');
  await app.locator('#ad-list').fill('hello@own-domain.example\nsales@own-domain.example\nbilling@own-domain.example; support@own-domain.example\npixels@own-domain.example');
  await app.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await expect(row).toContainText('4 other addresses');

  // A name to send with, and the Mail list names every address of the mailbox.
  await subpage(app, 'Mail', 'Names and signatures');
  await app.locator('.srow', { hasText: 'pixels@own-domain.example' }).getByLabel(/^Your name for/).fill('Pixel Team');
  await app.keyboard.press('Tab');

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
  await expect(app.locator('.mread')).toContainText('Pixel Team');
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

test('images can always show from one sender, and that is undone in Settings', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'This week in Rust' }).click();
  await app.locator('.imgbar').getByRole('button', { name: 'Always show from this sender' }).click();
  await expect(app.locator('.imgbar')).toHaveCount(0);
  // The quote in a reply keeps the images of a trusted sender.
  await app.locator('.mread-bar').getByRole('button', { name: 'Reply', exact: true }).click();
  await expect(app.locator('#cBody img')).toHaveCount(1);
  await app.getByRole('button', { name: 'Discard' }).click();
  await subpage(app, 'Mail', 'Trusted senders');
  await app.getByRole('button', { name: 'Block images from news@weekly.example again' }).click();
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'This week in Rust' }).click();
  await expect(app.locator('.imgbar')).toBeVisible();
});

test('a reply quotes the email without its blocked remote images', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'This week in Rust' }).click();
  await expect(app.locator('.imgbar')).toBeVisible();
  await app.locator('.mread-bar').getByRole('button', { name: 'Reply', exact: true }).click();
  const body = app.locator('#cBody');
  await expect(body).toContainText('Ten links you should read this week.');
  // The quote is in the window itself, so a remote image there would load: it is left out while images are blocked.
  await expect(body.locator('img')).toHaveCount(0);
  await expect(body).toContainText('The Weekly Rust wrote:');
});

test('copies of one email show once, and an email with no text shows only its attachment', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.fold', { hasText: 'Archive' }).click();
  await expect(app.locator('.msg', { hasText: 'Report domain: contoso.com' })).toHaveCount(1);
  await app.locator('.msg', { hasText: 'Report domain: contoso.com' }).click();
  await expect(app.locator('.convo-bar')).toHaveCount(0);
  await expect(app.locator('.convo-msg.cur .paper')).toHaveCount(0);
  await expect(app.locator('.convo-msg.cur .att')).toContainText('google.com!contoso.com!1795651200!1795737599.zip');
});

test('Mark all as read, and selecting emails to archive, delete or mark them', async ({ app }) => {
  await nav(app, 'Mail');
  await expect(app.locator('.msg.unread').first()).toBeVisible();
  await app.getByRole('button', { name: 'Mark all as read' }).click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText(/Marked \d+ emails as read\./);
  await expect(app.locator('.msg.unread')).toHaveCount(0);
  await expect(app.locator('.rail .nav .badge')).toHaveCount(0);
  await expect(app.getByRole('button', { name: 'Mark all as read' })).toHaveCount(0);

  const row = (text: string) => app.locator('.mrow', { hasText: text });
  await row('Q4 numbers').locator('.mpick').check();
  await row('Lunch on Friday?').locator('.mpick').check();
  await expect(app.locator('.bulk-n')).toHaveText('2 selected');
  await app.locator('.bulk').getByRole('button', { name: 'Mark unread' }).click();
  await expect(app.locator('.msg.unread')).toHaveCount(2);
  await expect(app.locator('.bulk')).toHaveCount(0);
  await row('Q4 numbers').locator('.mpick').check();
  await row('Lunch on Friday?').locator('.mpick').check();
  await app.locator('.bulk').getByRole('button', { name: 'Archive' }).click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Archived 2 emails.');
  await expect(row('Q4 numbers')).toHaveCount(0);
  await expect(row('Lunch on Friday?')).toHaveCount(0);
  await row('Your flight to Tokyo').locator('.mpick').check();
  await app.keyboard.press('Escape');
  await expect(app.locator('.bulk')).toHaveCount(0);
  await row('Your flight to Tokyo').locator('.mpick').check();
  await app.locator('.bulk').getByRole('button', { name: 'Delete' }).click();
  await expect(row('Your flight to Tokyo')).toHaveCount(0);
});

test('unsubscribe archives the newsletter', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'This week in Rust' }).click();
  await app.locator('.mread-bar').getByRole('button', { name: 'Unsubscribe' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Unsubscribed.');
  await expect(app.locator('.msg', { hasText: 'This week in Rust' })).toHaveCount(0);
});

test('Block sends the sender to Spam with a rule, and Undo takes both back', async ({ app }) => {
  await nav(app, 'Mail');
  const news = app.locator('.msg', { hasText: 'This week in Rust' });
  await news.click();
  await more(app, 'Block sender');
  await expect(app.locator('.toast:not([inert])')).toContainText('Blocked The Weekly Rust. Their email goes to Spam.');
  await expect(news).toHaveCount(0);
  await app.locator('.fold', { hasText: 'Spam' }).first().click();
  await expect(news).toHaveCount(1);
  // Spam has no Block: the sender is blocked already.
  await news.click();
  await app.locator('.mread-bar').getByRole('button', { name: /^More for/ }).click();
  await expect(app.locator('.mread-bar').getByRole('menuitem', { name: /^Print/ })).toBeVisible();
  await expect(app.locator('.mread-bar').getByRole('menuitem', { name: 'Block sender' })).toHaveCount(0);
  await app.keyboard.press('Escape');
  await subpage(app, 'Mail', 'Rules');
  await expect(app.locator('.srow', { hasText: 'Block The Weekly Rust' })).toContainText('Move to Spam');
  await nav(app, 'Mail');
  await app.locator('.fold', { hasText: 'All inboxes' }).click();
  // Undo: the email is back in the inbox and the rule is gone.
  await app.locator('.msg', { hasText: 'Your electricity bill' }).click();
  await more(app, 'Block sender');
  await app.locator('.toast:not([inert])').getByRole('button', { name: 'Undo' }).click();
  await expect(app.locator('.msg', { hasText: 'Your electricity bill' })).toHaveCount(1);
  await subpage(app, 'Mail', 'Rules');
  await expect(app.locator('.srow', { hasText: 'Block City Power' })).toHaveCount(0);
  await expect(app.locator('.srow', { hasText: 'Block The Weekly Rust' })).toHaveCount(1);
});

test('rules and automatic replies are kept in Settings › Mail', async ({ app }) => {
  await subpage(app, 'Mail', 'Rules');
  await app.getByRole('button', { name: 'New rule' }).click();
  await app.getByLabel('Rule words').fill('github.com');
  await app.getByRole('button', { name: 'Create rule' }).click();
  await expect(app.locator('.srow', { hasText: 'Sender contains “github.com”' })).toContainText('Move to Updates');
  await settings(app, 'Mail');
  await expect(app.locator('.provnote', { hasText: 'Away for Tokyo' })).toBeVisible();
  await app.getByRole('button', { name: 'Use those dates' }).click();
  await app.getByRole('button', { name: 'Edit automatic replies' }).click();
  const box = app.getByRole('dialog'), last = await box.getByLabel('Away until').inputValue();
  expect(last, 'the dates of the trip').not.toBe('');
  await box.getByLabel('Away until').fill('2026-01-01');
  await expect(box.getByRole('alert')).toContainText('before the first day');
  await expect(box.getByRole('button', { name: 'Save changes' })).toBeDisabled();
  await box.getByLabel('Away until').fill(last);
  await box.getByLabel('Automatic reply message').fill('Back soon.');
  await box.getByRole('button', { name: 'Save changes' }).click();
  await app.getByRole('switch', { name: 'Automatic replies' }).check();
  await expect(app.locator('.srow', { hasText: 'Automatic replies' }).first()).toContainText('Gmail and Outlook reply from their servers');
  await app.clock.runFor(1000);
  await app.reload();
  await settings(app, 'Mail');
  await expect(app.getByRole('switch', { name: 'Automatic replies' })).toBeChecked();
  await app.getByRole('button', { name: 'Edit automatic replies' }).click();
  await expect(app.getByLabel('Automatic reply message')).toHaveValue('Back soon.');
  await app.keyboard.press('Escape');
  await expect(app.getByRole('dialog')).toHaveCount(0);
  await subpage(app, 'Mail', 'Rules');
  await expect(app.locator('.srow', { hasText: 'github.com' })).toBeVisible();
});

test('an email being written is kept in Drafts, opens again from there, and goes when discarded', async ({ app }) => {
  await nav(app, 'Mail');
  await app.getByRole('button', { name: 'Refresh', exact: true }).click();
  await expect(app.getByRole('button', { name: 'Refresh', exact: true })).toBeEnabled();
  await app.getByRole('button', { name: 'New mail' }).click();
  await app.locator('#cTo').fill('sam@example.com');
  await app.locator('#cSubj').fill('Weekend plans');
  await app.locator('#cBody').click();
  await app.keyboard.type('Are you free on Saturday?');
  await app.locator('.compose').getByRole('button', { name: 'Close' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Saved to Drafts.');
  await app.locator('.fold', { hasText: 'Drafts' }).click();
  const row = app.locator('.msg', { hasText: 'Weekend plans' });
  await expect(row).toContainText('To: sam@example.com');
  await row.click();
  await expect(app.locator('#cSubj')).toHaveValue('Weekend plans');
  await expect(app.locator('#cBody')).toContainText('Are you free on Saturday?');
  await expect(app.locator('.compose')).toContainText('Saved to Drafts');
  await app.getByRole('button', { name: 'Discard' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Draft discarded.');
  await expect(app.locator('.msg', { hasText: 'Weekend plans' })).toHaveCount(0);
});

test('a draft started on another device opens in Compose, and the draft saved from it takes its place', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.fold', { hasText: 'Drafts' }).first().click();
  const elsewhere = app.locator('.msg', { hasText: 'Notes for the roadmap review' });
  await expect(elsewhere).toHaveCount(1);
  await elsewhere.click();
  await expect(app.locator('#cSubj')).toHaveValue('Notes for the roadmap review');
  await expect(app.locator('#cTo')).toHaveValue('Priya Shah <priya@contoso.com>');
  await expect(app.locator('#cBody')).toContainText('My notes so far');
  await app.locator('#cBody').click();
  await app.keyboard.press('Control+End');
  await app.keyboard.type(' Then the tray.');
  await app.locator('.compose').getByRole('button', { name: 'Close' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Saved to Drafts.');
  // One draft: the one written here, in place of the one from the server.
  await expect(elsewhere).toHaveCount(1);
  await elsewhere.click();
  await expect(app.locator('#cBody')).toContainText('Then the tray.');
  await expect(app.locator('.compose')).toContainText('Saved to Drafts');
});
