// Settings pages opened from a page, long lists with a wildcard search, and the progress of downloads
// (docs/features/03-window-shell.md, 14-mail-accounts-and-reading.md, 29-storage-backup-and-import.md).
import { test, expect, nav, settings, subpage } from './fixtures';
import type { Page } from '@playwright/test';

const KEY = 'timestack-sample-v6';

/** Changes the sample's settings and reloads. */
async function withSettings(app: Page, more: Record<string, unknown>) {
  // A changed setting keeps the sample data in the page's storage.
  await settings(app, 'Storage');
  await app.getByLabel('Download attachments').selectOption('all');
  await app.clock.runFor(1000);
  await app.evaluate(([key, more]) => {
    const db = JSON.parse(localStorage.getItem(key) ?? 'null');
    Object.assign(db.settings, JSON.parse(more));
    localStorage.setItem(key, JSON.stringify(db));
  }, [KEY, JSON.stringify(more)]);
  await app.reload();
  await expect(app.locator('.app')).toBeVisible();
}

test('senders whose images show are on a page of their own, with a wildcard search, 50 at a time', async ({ app }) => {
  const many = Array.from({ length: 120 }, (_, i) => `sender${String(i).padStart(3, '0')}@example.com`);
  await withSettings(app, { imagesFrom: [...many, 'news@weekly.example', 'alerts@news.example'] });
  await settings(app, 'Mail');
  await expect(app.locator('.srow', { hasText: 'Trusted senders' })).toContainText('122 senders');
  await expect(app.getByText('sender000@example.com'), 'not on the Mail page').toHaveCount(0);
  await app.getByRole('button', { name: 'Manage: Trusted senders' }).click();
  await expect(app.getByRole('heading', { name: 'Trusted senders' })).toBeVisible();

  const rows = app.locator('.sbody .srow');
  const said = app.locator('.slist [role=status]');
  await expect(rows).toHaveCount(50);
  await expect(said).toHaveText('122 senders');
  await app.getByRole('button', { name: 'Show more' }).click();
  await expect(rows).toHaveCount(100);

  const search = app.getByLabel('Search senders');
  for (const [q, n] of [['NEWS', 2], ['news*', 1], ['*@news.example', 1], ['sender00?@example.com', 10], ['*00*@*.com', 11], ['?ews@weekly.example', 1], ['sender001', 1], ['sender0*9', 0], ['*', 122]] as const) {
    await search.fill(q);
    await expect(said, q).toHaveText(`${n} of 122 senders`);
    await expect(rows, q).toHaveCount(Math.min(n, 50));
  }
  // Text that means something in a regular expression is only text, and no search is slow.
  await search.fill('.*(');
  await expect(app.getByText('Nothing matches “.*(”.')).toBeVisible();
  const at = Date.now();
  await search.fill(`${'*a'.repeat(200)}*b`);
  await expect(said).toHaveText('0 of 122 senders');
  expect(Date.now() - at, 'milliseconds').toBeLessThan(2000);

  await search.fill('*@news.example');
  await app.getByRole('button', { name: 'Block images from alerts@news.example again' }).click();
  await expect(said).toHaveText('0 of 121 senders');
  await app.locator('.toast:not([inert])').last().getByRole('button', { name: 'Undo' }).click();
  await expect(said).toHaveText('1 of 122 senders');
});

test('Back returns to the button that opened the page, and its page stays marked in the list of pages', async ({ app }) => {
  await settings(app, 'Mail');
  const open = app.getByRole('button', { name: 'Manage: Rules' });
  await open.click();
  const back = app.getByRole('button', { name: 'Back to Mail' });
  await expect(back).toBeFocused();
  await expect(app.locator('.snav button[aria-current=true]')).toHaveText('Mail');
  await back.click();
  await expect(app.locator('.sbody > h2')).toHaveText('Mail');
  await expect(open).toBeFocused();
  // Kept through a reload, and found by the search.
  await open.click();
  await app.reload();
  await nav(app, 'Settings');
  await expect(app.locator('.sbody > h2')).toHaveText('Rules');
  await app.getByPlaceholder('Find a setting').fill('images from a sender');
  await expect(app.locator('.sres').first()).toContainText('Mail › Trusted senders');
  await app.locator('.sres').first().click();
  await expect(app.locator('.sbody > h2')).toHaveText('Trusted senders');
});

test('every page opened from a page shows, and its code loads only then', async ({ app }) => {
  const asked: string[] = [];
  app.on('request', (r) => { if (/\.svelte(\?|$)/.test(r.url())) asked.push(new URL(r.url()).pathname); });
  await app.reload();
  await expect(app.locator('.app')).toBeVisible();
  const has = (file: string) => asked.some((p) => p.endsWith(`/${file}.svelte`));
  expect(has('App'), 'requests are seen').toBe(true);
  expect(has('Settings'), 'Settings is not loaded at the start').toBe(false);
  await settings(app, 'Mail');
  await expect(app.locator('.sbody > h2')).toHaveText('Mail');
  expect(has('Settings')).toBe(true);
  for (const [section, name, file] of [
    ['Mail', 'Trusted senders', 'ImageSenders'], ['Mail', 'Rules', 'MailRules'], ['Mail', 'Names and signatures', 'MailNames'],
    ['Mail', 'Templates', 'MailTemplates'], ['Mail', 'Encryption', 'EncryptionKeys'], ['Calendar', 'World clock', 'WorldClock'],
    ['Accounts', 'Calendars and spaces', 'CalendarSpaces'], ['Accounts', 'Copies in other calendars', 'CalendarCopies'], ['Backup and restore', 'Restore a backup', 'RestoreBackup'],
  ]) {
    expect(has(file), `${name} is not loaded before`).toBe(false);
    await subpage(app, section, name);
    await expect(app.locator('.sbody').locator('.sgroup, .pagebar, .emptylist, .glist').first(), name).toBeVisible();
    expect(has(file), name).toBe(true);
  }
});

test('links into Settings open a page, also after a page that is no longer there', async ({ app }) => {
  await withSettings(app, { clocks: [{ zone: 'Asia/Tokyo', label: 'Tokyo office' }] });
  await nav(app, 'Today');
  await app.locator('.card', { hasText: 'World clock' }).getByRole('button', { name: 'Change' }).click();
  await expect(app.locator('.sbody > h2')).toHaveText('World clock');
  await expect(app.locator('.sbody .srow', { hasText: 'Tokyo office' })).toBeVisible();

  await app.addInitScript(() => localStorage.setItem('timestack-ui', JSON.stringify({ section: 'not-a-page' })));
  await app.reload();
  await nav(app, 'Settings');
  await expect(app.locator('.sbody > h2')).toHaveText('General');
});

test('rules and templates are searched too, and one being edited stays', async ({ app }) => {
  const mailRules = Array.from({ length: 60 }, (_, i) => ({ field: i % 2 ? 'from' : 'subject', contains: `word${i}`, then: i === 7 ? 'trash' : 'archive' }));
  const templates = Array.from({ length: 60 }, (_, i) => ({ id: `t${i}`, name: `Reply ${i}`, subject: '', body: 'Hi' }));
  await withSettings(app, { mailRules, templates });
  await subpage(app, 'Mail', 'Rules');
  await app.getByLabel('Search rules').fill('delete*');
  await app.getByRole('button', { name: 'More for Sender contains “word7”' }).click();
  await app.getByRole('menuitem', { name: 'Delete' }).click();
  await app.getByLabel('Search rules').fill('');
  await expect(app.locator('.slist [role=status]')).toHaveText('59 rules');
  await app.getByLabel('Search rules').fill('word8');
  await expect(app.locator('.sbody .srow', { hasText: 'contains “word8”' }), 'only the one removed is gone').toBeVisible();

  await subpage(app, 'Mail', 'Templates');
  await app.getByRole('button', { name: 'New template' }).click();
  const box = app.getByRole('dialog'), count = app.locator('.slist [role=status]');
  await expect(box.getByRole('button', { name: 'Create template' }), 'needs a name').toBeDisabled();
  await app.keyboard.press('Escape');
  await expect(box).toHaveCount(0);
  await expect(count, 'Cancel adds nothing').toHaveText('60 templates');
  await app.getByRole('button', { name: 'New template' }).click();
  await box.getByLabel('Name').fill('Zebra');
  await box.getByRole('button', { name: 'Create template' }).click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Created “Zebra”.');
  await app.getByLabel('Search templates').fill('Reply 5?');
  await expect(count).toHaveText('10 of 61 templates');
  await app.getByLabel('Search templates').fill('zebra');
  await app.getByRole('button', { name: 'More for Zebra' }).click();
  await app.getByRole('menuitem', { name: 'Edit' }).click();
  await box.getByLabel('Name').fill('Zebra 2');
  await box.getByRole('button', { name: 'Save changes' }).click();
  await app.getByRole('button', { name: 'More for Zebra 2' }).click();
  await app.getByRole('menuitem', { name: 'Delete' }).click();
  await expect(count).toHaveText('0 of 60 templates');
  await app.locator('.toast:not([inert])').last().getByRole('button', { name: 'Undo' }).click();
  await expect(count).toHaveText('1 of 61 templates');
});

test('a rule is created with a preview, edited, turned off, moved and deleted with Undo', async ({ app }) => {
  const saved = () => app.evaluate((key) => JSON.parse(localStorage.getItem(key) ?? '{}').settings.mailRules, KEY);
  await subpage(app, 'Mail', 'Rules');
  await expect(app.locator('.emptylist')).toContainText('No rules yet');
  const add = app.getByRole('button', { name: 'New rule' }), box = app.getByRole('dialog');
  await add.click();
  await expect(box.getByLabel('Name'), 'the first field').toBeFocused();
  await expect(box.getByRole('button', { name: 'Create rule' }), 'needs words').toBeDisabled();
  await box.getByLabel('Rule words').fill('WEEKLY RUST');
  await expect(box.getByRole('status')).toContainText('1 email in your inbox would match');
  await expect(box.getByRole('status')).toContainText('This week in Rust');
  // In a low window the fields scroll, and the buttons still show.
  await app.setViewportSize({ width: 900, height: 560 });
  await expect(box.getByRole('button', { name: 'Create rule' })).toBeInViewport({ ratio: 1 });
  await app.setViewportSize({ width: 1440, height: 900 });
  const right = async (l: ReturnType<Page['locator']>) => { const b = (await l.boundingBox())!; return Math.round(b.x + b.width); };
  expect(await right(add), 'the button ends where the list does').toBe(await right(app.locator('.emptylist')));
  // The keyboard stays in the window, and goes back to the button.
  await box.getByRole('button', { name: 'Create rule' }).focus();
  await app.keyboard.press('Tab');
  await expect(box.getByLabel('Name')).toBeFocused();
  await app.keyboard.press('Escape');
  await expect(box).toHaveCount(0);
  await expect(add).toBeFocused();

  for (const [name, words] of [['Rust', 'rust'], ['', 'shop']]) {
    await add.click();
    await box.getByLabel('Name').fill(name);
    await box.getByLabel('Rule words').fill(words);
    await app.keyboard.press('Enter');
    await expect(box).toHaveCount(0);
  }
  const rows = app.locator('.glist .srow');
  await expect(rows).toHaveText([/Rust\s*Sender contains “rust” → Move to Updates/, /Sender contains “shop”\s*Move to Updates/]);
  await app.getByRole('button', { name: 'More for Rust' }).click();
  await expect(app.getByRole('menuitem', { name: 'Edit' })).toBeFocused();
  await app.keyboard.press('Enter');
  await box.getByLabel('Delete').check();
  await box.getByRole('button', { name: 'Save changes' }).click();
  await expect(rows.first()).toContainText('Delete');
  await app.getByRole('switch', { name: 'Use Rust' }).uncheck();
  await app.getByRole('button', { name: 'Reorder Rust' }).press('ArrowDown');
  await expect(app.getByRole('button', { name: 'Reorder Rust' })).toBeFocused();
  await app.clock.runFor(1000);
  expect(await saved(), 'off, and in its new place').toEqual([{ field: 'from', contains: 'shop', then: 'stack:updates' }, { field: 'from', contains: 'rust', then: 'off:trash', name: 'Rust' }]);
  // A change to a rule that is off leaves it off.
  await app.getByRole('button', { name: 'More for Rust' }).click();
  await app.getByRole('menuitem', { name: 'Edit' }).click();
  await box.getByLabel('Archive').check();
  await box.getByRole('button', { name: 'Save changes' }).click();
  await expect(app.getByRole('switch', { name: 'Use Rust' })).not.toBeChecked();
  // Dragged to the top.
  const from = (await app.getByRole('button', { name: 'Reorder Rust' }).boundingBox())!;
  await app.mouse.move(from.x + 8, from.y + 16);
  await app.mouse.down();
  await app.mouse.move(from.x + 8, from.y - 30, { steps: 5 });
  await app.mouse.move(from.x + 8, from.y - 60, { steps: 5 });
  await app.mouse.up();
  await expect(rows.first()).toContainText('Rust');
  await app.getByRole('button', { name: 'More for Rust' }).click();
  await app.getByRole('menuitem', { name: 'Delete' }).click();
  await expect(rows).toHaveCount(1);
  await app.locator('.toast:not([inert])').last().getByRole('button', { name: 'Undo' }).click();
  await expect(rows.first()).toContainText('Rust');
});

test('a key is deleted only after a question, and a wrong one says why in the window', async ({ app }) => {
  await subpage(app, 'Mail', 'Encryption');
  const box = app.getByRole('dialog'), more = app.getByRole('button', { name: /^More for the key for/ });
  await app.getByRole('button', { name: 'Import key' }).click();
  await expect(box.getByLabel('Private key')).toBeFocused();
  await box.getByLabel('Private key').fill('not a key');
  await box.getByLabel('Passphrase of the key').fill('secret');
  await box.getByRole('button', { name: 'Import key' }).click();
  await expect(box.getByRole('alert')).toBeVisible();
  await expect(box.getByLabel('Private key')).toHaveValue('not a key');
  await expect(box.getByLabel('Passphrase of the key'), 'not kept').toHaveValue('');
  await app.keyboard.press('Escape');
  await expect(box).toHaveCount(0);
  await app.getByRole('button', { name: 'Create key' }).click();
  await box.getByRole('button', { name: 'Create key' }).click();
  await expect(box).toHaveCount(0);
  for (const sure of [false, true]) {
    await more.click();
    await app.getByRole('menuitem', { name: 'Delete' }).click();
    await expect(box).toContainText('can no longer be read here');
    await expect(box.getByRole('button', { name: 'Cancel' }), 'Enter deletes nothing').toBeFocused();
    await box.getByRole('button', { name: sure ? 'Delete key' : 'Cancel' }).click();
    await expect(box).toHaveCount(0);
    await expect(more).toHaveCount(sure ? 0 : 1);
  }
  await expect(app.locator('.emptylist')).toContainText('No keys yet');
});

test('an account and an AI key are removed only after a question, and older windows keep the keyboard', async ({ app }) => {
  const box = app.getByRole('dialog');
  await settings(app, 'Accounts');
  const row = app.locator('.acct-row', { hasText: 'Contoso' }), more = row.getByRole('button', { name: /^More for/ });
  for (const sure of [false, true]) {
    await more.click();
    await app.getByRole('menuitem', { name: 'Remove' }).click();
    await expect(box).toContainText('Nothing is deleted from the account itself.');
    await expect(box.getByRole('button', { name: 'Cancel' }), 'Enter removes nothing').toBeFocused();
    await box.getByRole('button', { name: sure ? 'Remove account' : 'Cancel' }).click();
    await expect(box).toHaveCount(0);
    await expect(row).toHaveCount(sure ? 0 : 1);
  }
  await app.locator('.snav').getByRole('button', { name: 'AI', exact: true }).click();
  await app.getByRole('button', { name: 'Add key' }).click();
  await box.getByLabel('API key').fill('sk-ant-sample');
  await app.keyboard.press('Enter');
  await expect(box).toHaveCount(0);
  await app.getByRole('button', { name: 'More for the API key' }).click();
  await app.getByRole('menuitem', { name: 'Remove' }).click();
  await box.getByRole('button', { name: 'Remove key' }).click();
  await expect(app.getByRole('button', { name: 'Add key' })).toBeVisible();

  // A window made before: Tab stays in it, also after its list of choices goes, and the focus goes back.
  await settings(app, 'Accounts');
  const add = app.locator('.pagebar').getByRole('button', { name: 'Add account' });
  await add.focus();
  await app.keyboard.press('Enter');
  await box.getByRole('button', { name: /^Google/ }).press('Enter');
  for (let i = 0; i < 12; i++) {
    await app.keyboard.press('Tab');
    expect(await app.evaluate(() => !!document.activeElement?.closest('[role=dialog]')), `Tab ${i + 1}`).toBe(true);
  }
  await app.keyboard.press('Escape');
  await expect(box).toHaveCount(0);
  await expect(add).toBeFocused();
});

test('the plain-text signature and the backup folder are changed in a window', async ({ app }) => {
  const box = app.getByRole('dialog');
  await subpage(app, 'Mail', 'Names and signatures');
  const edit = app.getByRole('button', { name: /^Edit the plain-text signature for/ }).first();
  await edit.click();
  await box.getByLabel('Signature').fill('Ana\nContoso');
  await box.getByRole('button', { name: 'Save changes' }).click();
  await expect(app.locator('.srow', { has: app.getByRole('button', { name: /^Edit the plain-text signature for/ }) }).first()).toContainText('Ana');
  await expect(box).toHaveCount(0);
  await settings(app, 'Backup');
  const folder = app.locator('.srow', { has: app.getByRole('button', { name: 'Change the backup folder' }) });
  await app.getByRole('button', { name: 'Change the backup folder' }).click();
  await box.getByLabel('Backup folder').fill('D:\\Backups\\TimeStack');
  await box.getByRole('button', { name: 'Save changes' }).click();
  await expect(folder).toContainText('D:\\Backups\\TimeStack');
  // A signature page with nothing to edit, as after a restart, shows the list.
  await app.evaluate(() => localStorage.setItem('timestack-ui', JSON.stringify({ section: 'mail-signature' })));
  await app.addInitScript(() => localStorage.setItem('timestack-ui', JSON.stringify({ section: 'mail-signature' })));
  await app.reload();
  await nav(app, 'Settings');
  await expect(app.locator('.sbody > h2')).toHaveText('Names and signatures');
});

test('the title bar shows a download on every page, and opens its progress', async ({ app }) => {
  const bar = app.locator('.titlebar').getByRole('button', { name: /^(Downloading|Counting|Email download)/ });
  await expect(bar).toHaveCount(0);
  await settings(app, 'Storage');
  await app.getByLabel('Offline mail', { exact: true }).selectOption('all');
  const ask = app.getByRole('dialog', { name: 'Download older email?' });
  await ask.getByLabel('Personal').check();
  await ask.getByRole('button', { name: 'Download', exact: true }).click();
  // 1,200 of 17,595 emails.
  for (const page of ['Today', 'Calendar', 'Mail'] as const) {
    await nav(app, page);
    await expect(bar, page).toHaveText('Downloading email 6%');
  }
  await bar.click();
  await expect(app.locator('.sbody > h2')).toHaveText('Storage');
  const progress = app.getByRole('progressbar', { name: 'Download of the older email of Personal' });
  await expect(progress).toHaveAttribute('aria-valuenow', '1200');
  await expect(progress).toHaveAttribute('aria-valuemax', '17595');
  await app.getByRole('button', { name: 'Stop downloading the older email of Personal' }).click();
  await expect(bar).toHaveCount(0);
});

test('the message at the start of a download opens its progress', async ({ app }) => {
  await settings(app, 'Storage');
  await app.getByLabel('Offline mail', { exact: true }).selectOption('365');
  const ask = app.getByRole('dialog', { name: 'Download older email?' });
  await ask.getByLabel('Personal').check();
  await ask.getByRole('button', { name: 'Download', exact: true }).click();
  await nav(app, 'Today');
  await app.locator('.toast:not([inert])').last().getByRole('button', { name: 'Show progress' }).click();
  await expect(app.getByRole('progressbar', { name: 'Download of the older email of Personal' })).toBeVisible();
});

test('how often new email notifies, and which email does in each space', async ({ app }) => {
  await settings(app, 'Notifications');
  const often = app.getByLabel('New email', { exact: true });
  await expect(often).toHaveValue('5');
  await often.selectOption({ label: 'Every 30 minutes at most' });
  await subpage(app, 'Notifications', 'Email by space');
  // Only spaces with a mailbox.
  await expect(app.locator('.sbody .glist .srow')).toHaveCount(2);
  const work = app.getByLabel('Email notifications for Work');
  await expect(work).toHaveValue('All email');
  await work.selectOption({ label: 'People only' });
  await app.clock.runFor(1000);
  await app.reload();
  await settings(app, 'Notifications');
  await expect(often).toHaveValue('30');
  await subpage(app, 'Notifications', 'Email by space');
  await expect(work).toHaveValue('Important people only');
  await expect(app.getByLabel('Email notifications for Life')).toHaveValue('All email');
});

test('each kind of notification has its sound, from Windows or a file', async ({ app }) => {
  await subpage(app, 'Notifications', 'Sounds');
  const row = (name: string) => app.locator('.sbody .glist .srow', { hasText: name });
  await expect(app.locator('.sbody .glist .srow')).toHaveCount(5);
  await expect(app.locator('.sbody .glist .srow', { hasText: 'Windows default' })).toHaveCount(5);
  const dialog = app.getByRole('dialog', { name: 'Change sound' });
  const change = row('New email').getByRole('button', { name: 'Change: New email' });
  await change.click();
  await dialog.getByLabel('Windows message').check();
  await dialog.getByRole('button', { name: 'Save changes' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(row('New email')).toContainText('Windows message');
  await expect(change).toBeFocused();

  // A file: needed, refused when it is not a sound, then kept.
  await change.click();
  await dialog.getByLabel('Your own sound').check();
  const save = dialog.getByRole('button', { name: 'Save changes' });
  await expect(save).toBeDisabled();
  await dialog.locator('input[type=file]').setInputFiles({ name: 'song.wav', mimeType: 'audio/wav', buffer: Buffer.from('ID3 song') });
  await save.click();
  await expect(dialog.getByRole('alert')).toContainText('not a complete .wav file');
  await expect(save).toBeDisabled();
  await dialog.locator('input[type=file]').setInputFiles({ name: 'long.wav', mimeType: 'audio/wav', buffer: Buffer.alloc(4 * 1024 * 1024 + 1) });
  await expect(dialog.getByRole('alert')).toContainText('larger than 4 MB');
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(row('New email')).toContainText('Windows message');
  await change.click();
  await dialog.getByLabel('Your own sound').check();
  await dialog.locator('input[type=file]').setInputFiles({ name: 'ding.wav', mimeType: 'audio/wav', buffer: Buffer.from('RIFF....WAVE') });
  await expect(dialog).toContainText('ding.wav');
  await save.click();
  await expect(dialog).toHaveCount(0);
  await expect(row('New email')).toContainText('ding.wav');
  await row('New email').getByRole('button', { name: 'Test: New email' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Sent a test notification.');

  // The file is only on the PC it was chosen on (here, until a reload).
  await app.clock.runFor(1000);
  await app.reload();
  await subpage(app, 'Notifications', 'Sounds');
  await expect(row('New email')).toContainText('The file is not on this PC. The Windows default plays.');
  await change.click();
  await dialog.getByLabel('No sound').check();
  await save.click();
  await expect(row('New email')).toContainText('No sound');
  await expect(row('New email')).not.toContainText('ding.wav');
  await expect(row('Morning digest')).toContainText('Windows default');

  await settings(app, 'Notifications');
  await app.getByLabel('Notification sounds').uncheck();
  await subpage(app, 'Notifications', 'Sounds');
  await expect(app.locator('.sbody')).toContainText('Notification sounds are off.');
});
