// Settings pages opened from a page, long lists with a wildcard search, and the progress of downloads
// (docs/features/03-window-shell.md, 14-mail-accounts-and-reading.md, 29-storage-backup-and-import.md).
import { test, expect, nav, settings, subpage } from './fixtures';
import type { Page } from '@playwright/test';

const KEY = 'timestack-sample-v5';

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
  await expect(app.locator('.srow', { hasText: 'Senders whose images always show' })).toContainText('122 senders');
  await expect(app.getByText('sender000@example.com'), 'not on the Mail page').toHaveCount(0);
  await app.getByRole('button', { name: 'Show all: Senders whose images always show' }).click();
  await expect(app.getByRole('heading', { name: 'Senders whose images always show' })).toBeVisible();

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
  const open = app.getByRole('button', { name: 'Open: Rules' });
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
  await expect(app.locator('.sres').first()).toContainText('Mail › Senders whose images always show');
  await app.locator('.sres').first().click();
  await expect(app.locator('.sbody > h2')).toHaveText('Senders whose images always show');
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
    ['Mail', 'Senders whose images always show', 'ImageSenders'], ['Mail', 'Rules', 'MailRules'], ['Mail', 'Names and signatures', 'MailNames'],
    ['Mail', 'Templates', 'MailTemplates'], ['Mail', 'Encryption', 'EncryptionKeys'], ['Calendar', 'World clock', 'WorldClock'],
    ['Accounts', 'Calendars and spaces', 'CalendarSpaces'], ['Accounts', 'Copies in other calendars', 'CalendarCopies'], ['Backup and restore', 'Restore a backup', 'RestoreBackup'],
  ]) {
    expect(has(file), `${name} is not loaded before`).toBe(false);
    await subpage(app, section, name);
    await expect(app.locator('.sbody > .sgroup').first(), name).toBeVisible();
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
  const rule = app.locator('.sbody .srow', { hasText: 'contains “word7”' });
  await expect(rule).toBeVisible();
  await rule.getByRole('button', { name: 'Remove' }).click();
  await app.getByLabel('Search rules').fill('');
  await expect(app.locator('.slist [role=status]')).toHaveText('59 rules');
  await app.getByLabel('Search rules').fill('word8');
  await expect(app.locator('.sbody .srow', { hasText: 'contains “word8”' }), 'only the one removed is gone').toBeVisible();

  await subpage(app, 'Mail', 'Templates');
  await app.getByRole('button', { name: 'New template' }).click();
  await expect(app.locator('.tedit'), 'a new one is shown, also past the first 50').toHaveCount(1);
  await app.locator('.tedit').getByLabel('Name').fill('Zebra');
  await app.locator('.tedit').getByLabel('Name').blur();
  await app.getByLabel('Search templates').fill('Reply 5?');
  await expect(app.locator('.slist [role=status]')).toHaveText('10 of 61 templates');
  await expect(app.locator('.tedit').getByLabel('Name')).toHaveValue('Zebra');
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
