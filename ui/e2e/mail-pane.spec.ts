import { test, expect, nav, settled, type Page } from './fixtures';

// The folder pane of Mail (docs/features/14-mail-accounts-and-reading.md, 11-design.md).

const pane = (app: Page) => app.locator('.mnav');
const row = (app: Page, name: string) => pane(app).locator('#pane-space .fold', { hasText: name });

/** The contrast of a folder's icon with the pane behind it. */
async function iconContrast(app: Page, folder: string): Promise<number> {
  return row(app, folder).evaluate((el) => {
    const ctx = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!;
    const rgba = (color: string) => { ctx.clearRect(0, 0, 1, 1); ctx.fillStyle = color; ctx.fillRect(0, 0, 1, 1); return [...ctx.getImageData(0, 0, 1, 1).data]; };
    const light = (c: number[]) => { const [r, g, b] = c.map((v) => v / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
    const icon = getComputedStyle(el.querySelector('svg')!).color, back = getComputedStyle(el.closest('.mnav')!).backgroundColor;
    const [a, b] = [light(rgba(icon)), light(rgba(back))].sort((x, y) => y - x);
    return (a + 0.05) / (b + 0.05);
  });
}

for (const theme of ['light', 'dark', 'black']) {
  test(`folder colors can be seen and differ (${theme})`, async ({ app }) => {
    await app.evaluate((theme) => {
      document.documentElement.dataset.theme = theme === 'light' ? 'light' : 'dark';
      if (theme === 'black') document.documentElement.dataset.black = '';
    }, theme);
    await nav(app, 'Mail');
    await settled(app);
    const colored = ['All inboxes', 'Starred', 'Snoozed', 'Scheduled', 'Drafts', 'Sent', 'Archive', 'Spam'];
    const colors = new Set<string>();
    for (const name of colored) {
      expect(await iconContrast(app, name), `${name} against the pane`).toBeGreaterThanOrEqual(3);
      colors.add(await row(app, name).locator('svg').evaluate((el) => getComputedStyle(el).color));
    }
    expect(colors.size, 'each folder has its own color').toBe(colored.length);
  });
}

test('counts show unread and total, or unread only', async ({ app }) => {
  await nav(app, 'Mail');
  const inbox = row(app, 'All inboxes').locator('.n');
  await expect(inbox).toHaveText(/^\d+ \/ \d+$/);
  const [unread, total] = (await inbox.innerText()).split(' / ').map(Number);
  expect(total).toBeGreaterThanOrEqual(unread);
  await expect(row(app, 'All inboxes')).toHaveAccessibleName(`All inboxes ${unread} unread, ${total} in all`);
  // A folder with nothing unread shows its total alone.
  await expect(row(app, 'Archive').locator('.n')).toHaveText(/^\d+$/);

  await nav(app, 'Settings');
  await app.locator('.snav').getByRole('button', { name: 'Mail', exact: true }).click();
  await app.getByLabel('Folder counts').selectOption('unread');
  await nav(app, 'Mail');
  await expect(inbox).toHaveText(String(unread));
  await expect(row(app, 'Archive').locator('.n')).toHaveText('');
});

test('a folder is added to Favorites, moved, and removed', async ({ app }) => {
  await nav(app, 'Mail');
  await expect(pane(app).getByRole('button', { name: 'Favorites' })).toHaveCount(0);
  for (const name of ['Archive', 'Starred']) {
    await pane(app).locator('#pane-space .frow', { hasText: name }).hover();
    await pane(app).locator('#pane-space').getByRole('button', { name: `More for ${name}` }).click();
    await app.getByRole('menuitem', { name: 'Add to Favorites' }).click();
  }
  const favs = pane(app).locator('#pane-favorites .fold .fl');
  await expect(favs).toHaveText(['Archive', 'Starred']);
  await pane(app).locator('#pane-favorites .frow', { hasText: 'Starred' }).hover();
  await pane(app).locator('#pane-favorites').getByRole('button', { name: 'More for Starred' }).click();
  await expect(app.getByRole('menuitem', { name: 'Move down' })).toBeDisabled();
  await app.getByRole('menuitem', { name: 'Move up' }).click();
  await expect(favs).toHaveText(['Starred', 'Archive']);
  await pane(app).locator('#pane-favorites .fold', { hasText: 'Archive' }).click();
  await expect(app.locator('.mlist-h h2')).toHaveText('Archive');
  // The space's own row is the same list, so both show it chosen.
  await expect(row(app, 'Archive')).toHaveAttribute('aria-pressed', 'true');
  await pane(app).locator('#pane-favorites .frow', { hasText: 'Archive' }).hover();
  await pane(app).locator('#pane-favorites').getByRole('button', { name: 'More for Archive' }).click();
  await app.getByRole('menuitem', { name: 'Remove from Favorites' }).click();
  await expect(favs).toHaveText(['Starred']);
  // Kept with the settings.
  await app.reload();
  await nav(app, 'Mail');
  await expect(favs).toHaveText(['Starred']);
});

test('each account has a section of its own, folded until opened', async ({ app }) => {
  await nav(app, 'Mail');
  const head = pane(app).getByRole('button', { name: /^Contoso/ });
  await expect(head).toHaveAttribute('aria-expanded', 'false');
  await expect(pane(app).locator('[id="pane-acct:mb-work"] .fold')).toHaveCount(0);
  await head.click();
  await expect(head).toHaveAttribute('aria-expanded', 'true');
  const work = pane(app).locator('[id="pane-acct:mb-work"] .fold');
  await expect(work.locator('.fl')).toHaveText(['Inbox', 'Drafts', 'Sent', 'Archive', 'Spam', 'Trash']);
  await work.filter({ hasText: 'Archive' }).click();
  await expect(app.locator('.mlist-h h2')).toHaveText('Archive · Contoso');
  await expect(work.filter({ hasText: 'Archive' })).toHaveAttribute('aria-pressed', 'true');
  await expect(row(app, 'Archive')).toHaveAttribute('aria-pressed', 'false');
  // Only that mailbox's emails.
  const accounts = await app.evaluate(() => (globalThis as unknown as { __timestack: { mail: { list: { account: string }[] } } }).__timestack.mail.list.map((m) => m.account));
  expect(accounts.length).toBeGreaterThan(0);
  expect(new Set(accounts)).toEqual(new Set(['mb-work']));
  await row(app, 'Archive').click();
  await expect(app.locator('.mlist-h h2')).toHaveText('Archive');
  // A section opened by hand stays open; one folded by hand stays folded.
  await pane(app).getByRole('button', { name: 'All accounts' }).click();
  await expect(row(app, 'Archive')).toHaveCount(0);
  await app.reload();
  await nav(app, 'Mail');
  await expect(pane(app).getByRole('button', { name: /^Contoso/ })).toHaveAttribute('aria-expanded', 'true');
  await expect(pane(app).getByRole('button', { name: 'All accounts' })).toHaveAttribute('aria-expanded', 'false');
});

test('in a narrow window the folder pane opens from Folders and closes after a choice or Esc', async ({ app }) => {
  await app.setViewportSize({ width: 1000, height: 760 });
  await nav(app, 'Mail');
  await expect(pane(app)).toBeHidden();
  const folders = app.getByRole('button', { name: 'Folders' });
  await folders.click();
  await expect(pane(app)).toBeVisible();
  await row(app, 'Sent').click();
  await expect(pane(app)).toBeHidden();
  await expect(app.locator('.mlist-h h2')).toHaveText('Sent');
  await folders.click();
  await expect(pane(app)).toBeVisible();
  await app.keyboard.press('Escape');
  await expect(pane(app)).toBeHidden();
  await app.setViewportSize({ width: 1400, height: 760 });
  await expect(folders).toBeHidden();
  await expect(pane(app)).toBeVisible();
});
