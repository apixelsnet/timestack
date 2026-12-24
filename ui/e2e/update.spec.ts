import { test, expect, settings } from './fixtures';

test('Check for updates shows Update available with what is new, and installs', async ({ app }) => {
  await settings(app, 'About');
  await app.getByRole('button', { name: 'Check for updates' }).click();
  const dlg = app.getByRole('dialog', { name: 'Update available' });
  await expect(dlg).toContainText('TimeStack 0.2.0 is ready.');
  await expect(dlg.locator('.notes b')).toHaveText(['Added', 'Fixed']);
  await expect(dlg).toContainText('And 3 more changes.');
  await dlg.getByRole('button', { name: 'Later' }).click();
  await expect(dlg).toHaveCount(0);
  await expect(app.locator('.srow', { hasText: 'Check for updates' })).toContainText('TimeStack 0.2.0 is available.');
  await app.getByRole('button', { name: 'Check for updates' }).click();
  await app.getByRole('button', { name: 'Download and install' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('TimeStack 0.2.0 is installed.');
});

test('the Microsoft Store copy leaves updates to the Store and asks for no donation', async ({ app }) => {
  await app.goto('/?store');
  await expect(app.locator('.app')).toBeVisible();
  await settings(app, 'About');
  await expect(app.locator('.abouthd')).toContainText('· Microsoft Store ·');
  await expect(app.locator('.srow', { hasText: 'Updates' })).toContainText('The Microsoft Store keeps TimeStack up to date.');
  await expect(app.getByRole('button', { name: 'Open the Store' })).toBeVisible();
  await expect(app.getByRole('button', { name: 'Check for updates' })).toHaveCount(0);
  await expect(app.getByLabel('Get preview builds')).toHaveCount(0);
  await expect(app.getByRole('button', { name: 'Support' })).toHaveCount(0);
  await expect(app.getByRole('button', { name: 'Star on GitHub' })).toBeVisible();
  await expect(app.getByRole('button', { name: 'View in Microsoft Store' }), 'it is not offered what it is').toHaveCount(0);
  await expect(app.getByText('Switch to the Microsoft Store version')).toHaveCount(0);
});

test('the Widgets card shows only in a Store copy on Windows 11, and About names Windows 10 and 11', async ({ app }) => {
  const card = app.locator('.srow', { hasText: 'Widgets card' });
  const note = app.getByText('A Widgets card (Win+W) comes with TimeStack from the Microsoft Store.');
  await settings(app, 'About');
  await expect(app.locator('.abouthd')).toContainText('Windows 10 and 11, 64-bit');
  await settings(app, 'General');
  await expect(note, 'a copy from GitHub').toBeVisible();
  await expect(card).toHaveCount(0);
  await app.goto('/?store');
  await settings(app, 'General');
  await expect(card, 'the Store copy on Windows 11').toContainText('Open Widgets (Win+W)');
  await expect(note).toHaveCount(0);
  await app.goto('/?store&win10');
  await settings(app, 'General');
  await expect(app.locator('.sbody > h2')).toHaveText('General');
  await expect(card, 'Windows 10 has no Widgets board').toHaveCount(0);
  await expect(note).toHaveCount(0);
});

test('a copy from GitHub points to the Microsoft Store, says it is a purchase, and how to switch', async ({ app }) => {
  // What each button opens.
  await app.evaluate(() => { window.open = (url) => { document.body.dataset.opened = String(url); return null; }; });
  const opened = () => app.evaluate(() => document.body.dataset.opened);
  await settings(app, 'About');
  const store = app.getByRole('group', { name: 'TimeStack in the Microsoft Store' });
  await expect(store).toContainText('New releases are available there first');
  await expect(store).toContainText('Your purchase supports its development.');
  await expect(app.locator('.sbody .btn.primary'), 'the only primary button of the page').toHaveText('View in Microsoft Store');
  await store.getByRole('button', { name: 'View in Microsoft Store' }).click();
  expect(await opened()).toBe('ms-windows-store://pdp/?ProductId=9N7JBBP5X65G');
  const row = app.locator('.srow', { hasText: 'Switch to the Microsoft Store version' });
  await expect(row).toContainText('It keeps its own data on this PC.');
  await expect(row).toContainText('The GitHub version remains free, and preview builds are available only there.');
  await row.getByRole('button', { name: 'View guide' }).click();
  expect(await opened()).toBe('https://github.com/apixelsnet/timestack/blob/main/docs/SETUP.md#switch-to-the-microsoft-store-version');
  // The last one is the smallest window.
  for (const [width, height] of [[1280, 800], [900, 700], [760, 520]]) {
    await app.setViewportSize({ width, height });
    expect(await app.locator('.sbody').evaluate((el) => el.scrollWidth <= el.clientWidth), `fits at ${width} px`).toBe(true);
    await store.getByRole('button').scrollIntoViewIfNeeded();
    // Not 1: a page scrolls by whole pixels, and with some fonts the button stands on half of one.
    await expect(store.getByRole('button')).toBeInViewport({ ratio: 0.95 });
  }
});

test('a copy from GitHub says which build it is', async ({ app }) => {
  await settings(app, 'About');
  await expect(app.locator('.abouthd')).not.toContainText('Microsoft Store');
  await expect(app.getByRole('button', { name: 'Support' })).toBeVisible();
});
