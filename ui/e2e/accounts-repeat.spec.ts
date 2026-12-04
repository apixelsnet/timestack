import { test, expect, nav, settings, subpage } from './fixtures';

test('a CalDAV account adds its calendars and events', async ({ app }) => {
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: /iCloud, Fastmail or another CalDAV server/ }).click();
  await expect(app.locator('#a-url')).toHaveValue('https://caldav.icloud.com/');
  await app.locator('#a-user').fill('ana@example.com');
  await app.locator('#a-pw').fill('wrong');
  await app.getByRole('button', { name: 'Add account' }).last().click();
  await expect(app.locator('.modal [role=alert]')).toContainText('did not accept');
  await app.locator('#a-pw').fill('app-password');
  await app.locator('#a-sp').selectOption('life');
  await app.getByRole('button', { name: 'Add account' }).last().click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Added iCloud');
  await expect(app.locator('.acct-row', { hasText: 'iCloud' })).toContainText('ana@example.com');
  await subpage(app, 'Accounts', 'Calendars and spaces');
  await expect(app.getByLabel('Space for Family')).toHaveValue('life');
  await nav(app, 'Calendar');
  await expect(app.locator('button.ev', { hasText: 'Plumber visit' })).toBeVisible();
  await app.locator('button.ev', { hasText: 'Plumber visit' }).click();
  await expect(app.locator('.detail .callout')).toContainText('Edits made here go back to ana@example.com');
});

test('a calendar link is read-only and can be removed', async ({ app }) => {
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: /A calendar link/ }).click();
  await app.locator('#a-link').fill('webcal://example.com/holidays.ics');
  await app.locator('#a-name').fill('US holidays');
  await app.getByRole('button', { name: 'Subscribe' }).click();
  await expect(app.locator('.acct-row', { hasText: 'US holidays' })).toBeVisible();
  await nav(app, 'Calendar');
  await app.locator('.bar .seg button', { hasText: 'Agenda' }).click();
  await app.locator('.ag-it', { hasText: 'Thanksgiving' }).click();
  await expect(app.locator('.detail .callout')).toContainText('subscribed calendar');
  await expect(app.locator('.detail').getByRole('button', { name: 'Edit' })).toHaveCount(0);
  await settings(app, 'Accounts');
  await app.locator('.acct-row', { hasText: 'US holidays' }).getByRole('button', { name: /^More for/ }).click();
  await app.getByRole('menuitem', { name: 'Remove' }).click();
  await app.getByRole('dialog').getByRole('button', { name: 'Remove account' }).click();
  await expect(app.locator('.acct-row', { hasText: 'US holidays' })).toHaveCount(0);
});

test('a calendar file is imported once', async ({ app }) => {
  const ics = 'BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:x1\r\nDTSTART:20261126T140000\r\nDTEND:20261126T150000\r\nSUMMARY:Imported review\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n';
  for (let i = 0; i < 2; i++) {
    await settings(app, 'Accounts');
    await app.getByRole('button', { name: 'Add account' }).click();
    await app.getByRole('button', { name: /A calendar file/ }).click();
    await app.locator('#a-file').setInputFiles({ name: 'export.ics', mimeType: 'text/calendar', buffer: Buffer.from(ics) });
    await expect(app.locator('.toast:not([inert])')).toContainText('Added 1 event from export.ics');
  }
  await nav(app, 'Calendar');
  await expect(app.locator('button.ev', { hasText: 'Imported review' })).toHaveCount(1);
});

test('repeating events show every time, and one time can be removed', async ({ app }) => {
  await nav(app, 'Calendar');
  await expect(app.locator('button.ev', { hasText: 'Piano lesson' })).toHaveCount(1);
  await app.locator('button.ev', { hasText: 'Piano lesson' }).click();
  await expect(app.locator('.detail')).toContainText('Every week on Thursday');
  await app.locator('.detail').getByRole('button', { name: 'Delete' }).click();
  await app.getByRole('button', { name: 'This time' }).click();
  await expect(app.locator('button.ev', { hasText: 'Piano lesson' })).toHaveCount(0);
  await app.getByRole('button', { name: 'Next' }).click();
  await expect(app.locator('button.ev', { hasText: 'Piano lesson' })).toHaveCount(1);
});

test('the editor makes an event repeat', async ({ app }) => {
  await nav(app, 'Calendar');
  await app.getByRole('button', { name: 'New event' }).click();
  await app.locator('#ed-title').fill('Team lunch');
  await app.locator('#ed-from').selectOption({ label: '12:00' });
  await app.locator('#ed-repeat').selectOption({ label: 'Every weekday' });
  await app.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await expect(app.locator('button.ev', { hasText: 'Team lunch' })).toHaveCount(4);
  await app.locator('button.ev', { hasText: 'Team lunch' }).first().click();
  await expect(app.locator('.detail')).toContainText('Every weekday');
});

test('Google and Microsoft sign-in add their calendars', async ({ app }) => {
  for (const [name, title] of [['Google', 'Dentist (Google)'], ['Microsoft 365 or Outlook.com', 'Quarterly review (Outlook)']]) {
    await settings(app, 'Accounts');
    await app.getByRole('button', { name: 'Add account' }).click();
    await app.getByRole('button', { name: new RegExp(`^${name.split(' ')[0]}`) }).click();
    await app.getByRole('button', { name: /^Sign in with/ }).click();
    await expect(app.locator('.toast:not([inert])')).toContainText('Signed in to');
    await nav(app, 'Calendar');
    await expect(app.locator('button.ev', { hasText: title })).toBeVisible();
  }
});

test('Gmail has an app-password preset, and private links are explained', async ({ app }) => {
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: /Any other mailbox \(IMAP\)/ }).click();
  await app.locator('#m-svc').selectOption('gmail');
  await expect(app.locator('#m-imap')).toHaveValue('imaps://imap.gmail.com:993');
  await expect(app.locator('#m-smtp')).toHaveValue('smtps://smtp.gmail.com:465');
  await expect(app.locator('.modal')).toContainText('2-Step Verification');
  await expect(app.locator('.modal')).toContainText('sent only over an encrypted connection');
  await app.locator('.modal').getByRole('button', { name: 'Back', exact: true }).click();
  await app.getByRole('button', { name: /A calendar link \(\.ics\)/ }).click();
  await expect(app.locator('.modal')).toContainText('works like a password');
});

test('one time of a Google series changes alone or with every time, and every time can be deleted', async ({ app }) => {
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: /^Google/ }).click();
  await app.getByRole('button', { name: /^Sign in with/ }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Signed in to');
  const titles = () => app.evaluate(() => (JSON.parse(localStorage.getItem('timestack-sample-v5') ?? '{}').items as { title: string; remote: { series?: string } | null; start: number }[])
    .filter((i) => i.remote?.series === 'w1').map((i) => `${i.title} ${i.start}`).sort());
  const save = () => app.getByRole('button', { name: 'Save changes' }).click();
  const edit = async (title: RegExp) => {
    await app.locator('button.ev', { hasText: title }).first().click();
    await app.locator('.detail').getByRole('button', { name: 'Edit' }).click();
  };
  await nav(app, 'Calendar');

  await edit(/^Team sync \(Google\)/);
  await expect(app.locator('.modal-h p')).toHaveText('This event repeats in ana.sample@gmail.com.');
  await expect(app.locator('#ed-repeat'), 'no Repeat for a time of a series').toHaveCount(0);
  await expect(app.getByRole('group', { name: 'Change' }).getByRole('button', { name: 'This event' })).toHaveAttribute('aria-pressed', 'true');
  await app.locator('#ed-title').fill('Team sync (moved)');
  await save();
  expect(await titles()).toEqual(['Team sync (Google) 540', 'Team sync (Google) 540', 'Team sync (moved) 540']);

  await edit(/Team sync \(moved\)/);
  await app.getByRole('group', { name: 'Change' }).getByRole('button', { name: 'All events' }).click();
  await app.locator('#ed-title').fill('Weekly sync');
  await app.locator('#ed-from').selectOption({ label: '10:00' });
  await save();
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Changed every “Weekly sync”.');
  expect(await titles()).toEqual(['Weekly sync 600', 'Weekly sync 600', 'Weekly sync 600']);

  await edit(/Weekly sync/);
  await app.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
  await expect(app.getByRole('dialog', { name: 'Delete a repeating event' })).toBeVisible();
  await app.getByRole('button', { name: 'Every time' }).click();
  await expect.poll(titles).toEqual([]);
  await expect(app.locator('button.ev', { hasText: 'Weekly sync' })).toHaveCount(0);
});
