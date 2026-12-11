// Downloading older email only when asked, after its cost (docs/features/29-storage-backup-and-import.md).
import { test, expect, settings, settled } from './fixtures';
import type { Page } from '@playwright/test';

const offline = (app: Page) => app.getByLabel('Offline mail', { exact: true });
const ask = (app: Page) => app.getByRole('dialog', { name: 'Download older email?' });
const toast = (app: Page) => app.locator('.toast:not([inert])').last();

test('a longer offline period asks first, and Cancel changes nothing', async ({ app }) => {
  await settings(app, 'Storage');
  await expect(offline(app)).toHaveValue('90');
  await offline(app).selectOption('all');
  await expect(ask(app)).toContainText('Offline mail: all mail.');
  await expect(offline(app), 'not set yet').toHaveValue('90');
  await expect(ask(app).getByRole('checkbox')).toHaveCount(2);
  for (const box of await ask(app).getByRole('checkbox').all()) await expect(box, 'nothing is chosen for you').not.toBeChecked();
  await expect(ask(app).getByRole('button', { name: 'Download', exact: true })).toBeDisabled();
  await ask(app).getByRole('button', { name: 'Cancel' }).click();
  await expect(ask(app)).toHaveCount(0);
  await expect(offline(app)).toHaveValue('90');
  await expect(app.getByRole('group', { name: /^Older email of/ })).toHaveCount(0);
});

test('the cost is of the mailboxes chosen, and only those are downloaded, until Stop', async ({ app }) => {
  await settings(app, 'Storage');
  await offline(app).selectOption('all');
  const cost = ask(app).locator('.cost');
  await expect(cost).toHaveCount(0);
  await ask(app).getByLabel('Personal').check();
  await expect(cost).toContainText('What this costs: 17,595 emails');
  await expect(cost).toContainText('about 2.0 GB on this PC');
  await expect(cost).toContainText('at least 3 days');
  await expect(cost).toContainText('block an account for up to 24 hours');
  await ask(app).getByLabel('Contoso').check();
  await expect(cost).toContainText('18,015 emails');
  await ask(app).getByLabel('Contoso').uncheck();
  await settled(app);
  const at = await ask(app).evaluate((el) => ({ bottom: el.getBoundingClientRect().bottom, inside: el.scrollWidth <= el.clientWidth }));
  expect(at.bottom, 'fits the window').toBeLessThanOrEqual(900);
  expect(at.inside, 'no sideways scrolling').toBe(true);
  await ask(app).getByRole('button', { name: 'Download', exact: true }).click();
  await expect(toast(app)).toContainText('downloading in the background');
  await expect(ask(app)).toHaveCount(0);
  await expect(offline(app)).toHaveValue('all');
  const downloads = app.getByRole('group', { name: /^Older email of/ });
  await expect(downloads).toHaveCount(1);
  await expect(downloads).toContainText('Downloading 1,200 of 17,595 emails…');
  await downloads.getByRole('button', { name: 'Stop downloading the older email of Personal' }).click();
  await expect(downloads).toHaveCount(0);
  await expect(toast(app)).toContainText('stays on this PC');
  await expect(offline(app), 'the period stays').toHaveValue('all');
});

test('the period can change without downloading, and a shorter one does not ask', async ({ app }) => {
  await settings(app, 'Storage');
  await offline(app).selectOption('365');
  await ask(app).getByRole('button', { name: 'Change without downloading' }).click();
  await expect(offline(app)).toHaveValue('365');
  await expect(app.getByRole('group', { name: /^Older email of/ })).toHaveCount(0);
  // Later, for the period that is set.
  await app.getByRole('button', { name: 'Download older email' }).click();
  await expect(ask(app)).toContainText('Offline mail: last year.');
  await expect(ask(app).getByLabel('Personal')).toBeEnabled();
  await expect(ask(app).getByRole('button', { name: 'Change without downloading' })).toHaveCount(0);
  await app.keyboard.press('Escape');
  await expect(ask(app)).toHaveCount(0);
  await offline(app).selectOption('30');
  await expect(ask(app)).toHaveCount(0);
  await expect(offline(app)).toHaveValue('30');
});

test('an Outlook mailbox can be chosen, and one that cannot be counted cannot and says why', async ({ app }) => {
  // A changed setting keeps the sample data in the page's storage.
  await settings(app, 'Storage');
  await app.getByLabel('Download attachments').selectOption('all');
  await app.clock.runFor(1000);
  await app.evaluate(() => {
    const key = 'timestack-sample-v6';
    const db = JSON.parse(localStorage.getItem(key) ?? 'null');
    db.accounts[0].kind = 'microsoft';
    db.accounts[1].error = 'The password is wrong.';
    db.settings.offlineMail = '365';
    localStorage.setItem(key, JSON.stringify(db));
  });
  await app.reload();
  await settings(app, 'Storage');
  await app.getByRole('button', { name: 'Download older email' }).click();
  await expect(ask(app)).toContainText('Could not be counted: The password is wrong.');
  await expect(ask(app)).toContainText('17,595 emails');
  const boxes = ask(app).getByRole('checkbox');
  await expect(boxes.nth(0), 'the Outlook mailbox').toBeEnabled();
  await expect(boxes.nth(1), 'the one that could not be counted').toBeDisabled();
  await expect(ask(app).getByRole('button', { name: 'Download', exact: true })).toBeDisabled();
  await boxes.nth(0).check();
  await expect(ask(app).getByRole('button', { name: 'Download', exact: true })).toBeEnabled();
});
