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
  await expect(work.locator('.fl')).toHaveText(['Inbox', 'Drafts', 'Sent', 'Archive', 'Spam', 'Trash', 'Projects', 'Office', 'Receipts']);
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

test('in a narrow window the folder pane is icons, and opens whole from Folders until a choice or Esc', async ({ app }) => {
  await app.setViewportSize({ width: 1000, height: 760 });
  await nav(app, 'Mail');
  const rail = app.locator('.mnav.folded');
  await expect(rail).toBeVisible();
  await expect(app.locator('#pane-space')).toHaveCount(0);
  // The icons have their names, and a dot with the number for unread.
  await expect(rail.getByRole('button', { name: /^People, \d+ unread$/ })).toHaveClass(/dot/);
  await rail.getByRole('button', { name: 'Archive', exact: true }).click();
  await expect(app.locator('.mlist-h h2')).toHaveText('Archive');
  const folders = app.getByRole('button', { name: 'Folders', exact: true });
  await folders.click();
  await expect(row(app, 'Sent')).toBeVisible();
  await row(app, 'Sent').click();
  await expect(rail).toBeVisible();
  await expect(app.locator('.mlist-h h2')).toHaveText('Sent');
  await rail.getByRole('button', { name: 'Show the folders' }).click();
  await expect(row(app, 'Sent')).toBeVisible();
  await app.keyboard.press('Escape');
  await expect(rail).toBeVisible();
  await app.setViewportSize({ width: 1400, height: 760 });
  await expect(folders).toBeHidden();
  await expect(row(app, 'Sent')).toBeVisible();
});

test('Ctrl+Shift+B folds the folder pane to icons and back, and it stays so', async ({ app }) => {
  await nav(app, 'Mail');
  await expect(row(app, 'Sent')).toBeVisible();
  await app.keyboard.press('Control+Shift+B');
  await expect(app.locator('.mnav.folded')).toBeVisible();
  await expect.poll(() => app.evaluate(() => JSON.parse(localStorage.getItem('timestack-sample-v5') ?? '{}').settings?.mailPaneNarrow)).toBe(true);
  await app.reload();
  await nav(app, 'Mail');
  await expect(app.locator('.mnav.folded')).toBeVisible();
  await app.locator('.mnav.folded').getByRole('button', { name: 'Show folder names' }).click();
  await expect(row(app, 'Sent')).toBeVisible();
});

test('folders of your own: listed under their mailbox, made, renamed, moved to and deleted', async ({ app }) => {
  await nav(app, 'Mail');
  await pane(app).getByRole('button', { name: /^Contoso/ }).click();
  const work = pane(app).locator('[id="pane-acct:mb-work"]');
  // A folder in another is indented under it.
  const office = work.locator('.fold', { hasText: 'Office' });
  const indent = async (l: ReturnType<Page['locator']>) => l.evaluate((el) => parseFloat(getComputedStyle(el).paddingLeft));
  expect(await indent(office)).toBeGreaterThan(await indent(work.locator('.fold', { hasText: 'Projects' })));
  await office.click();
  await expect(app.locator('.mlist-h h2')).toHaveText('Office · Contoso');
  await expect(app.locator('.msg', { hasText: 'Parking garage closed Monday' })).toHaveCount(1);

  // New folder at the top of the mailbox's folders.
  await work.getByRole('button', { name: 'New folder' }).click();
  const dlg = app.getByRole('dialog', { name: 'New folder' });
  await expect(dlg).toContainText('In Contoso');
  await expect(dlg.getByRole('button', { name: 'Create folder' })).toBeDisabled();
  await dlg.getByLabel('Name').fill('Travel/2027');
  await dlg.getByRole('button', { name: 'Create folder' }).click();
  await expect(dlg).toContainText('cannot have “/” in it');
  await dlg.getByLabel('Name').fill('Travel');
  await dlg.getByLabel('Name').press('Enter');
  await expect(dlg).toHaveCount(0);
  await expect(work.locator('.fold .fl')).toContainText(['Projects', 'Office', 'Receipts', 'Travel']);

  // Move to (V) from the open email, then Undo.
  await app.locator('.msg', { hasText: 'Parking garage closed Monday' }).click();
  await app.keyboard.press('v');
  const move = app.getByRole('dialog', { name: 'Move to' });
  await expect(move).toContainText('1 email from Contoso');
  await expect(move.getByRole('radio')).toHaveCount(7);
  await move.getByLabel('Travel').check();
  await move.getByRole('button', { name: 'Move' }).click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Moved 1 email to Travel.');
  await expect(app.locator('.msg', { hasText: 'Parking garage closed Monday' })).toHaveCount(0);
  await expect(work.locator('.frow', { hasText: 'Travel' }).locator('.n')).toHaveText('1');
  await app.locator('.toast:not([inert])').last().getByRole('button', { name: 'Undo' }).click();
  await expect(app.locator('.msg', { hasText: 'Parking garage closed Monday' })).toHaveCount(1);

  // Rename keeps the emails; Delete asks first.
  await work.locator('.frow', { hasText: 'Office' }).hover();
  await work.getByRole('button', { name: 'More for Office' }).click();
  await app.getByRole('menuitem', { name: 'Rename' }).click();
  const ren = app.getByRole('dialog', { name: 'Rename folder' });
  await expect(ren.getByLabel('Name')).toHaveValue('Office');
  await ren.getByLabel('Name').fill('Building');
  await ren.getByRole('button', { name: 'Save changes' }).click();
  await expect(app.locator('.mlist-h h2')).toHaveText('Building · Contoso');
  await expect(app.locator('.msg', { hasText: 'Parking garage closed Monday' })).toHaveCount(1);
  await work.locator('.frow', { hasText: 'Projects' }).first().hover();
  await work.getByRole('button', { name: 'More for Projects' }).click();
  await app.getByRole('menuitem', { name: 'Delete' }).click();
  const del = app.getByRole('dialog', { name: 'Delete “Projects”?' });
  await expect(del).toContainText('The server deletes “Projects”, the folders in it, and every email in it. This cannot be undone.');
  await del.getByRole('button', { name: 'Delete folder' }).click();
  await expect(work.locator('.fold .fl')).toHaveText(['Inbox', 'Drafts', 'Sent', 'Archive', 'Spam', 'Trash', 'Receipts', 'Travel']);
  // The folder showing is gone: back to the inbox.
  await expect(app.locator('.mlist-h h2')).toHaveText('All inboxes');
});

test('emails dragged onto a folder move there', async ({ app }) => {
  await nav(app, 'Mail');
  await pane(app).getByRole('button', { name: /^Contoso/ }).click();
  const work = pane(app).locator('[id="pane-acct:mb-work"]');
  const row = app.locator('.mrow', { hasText: 'Q4 numbers' });
  await row.dragTo(work.locator('.frow', { hasText: 'Receipts' }));
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Moved 1 email to Receipts.');
  await expect(app.locator('.msg', { hasText: 'Q4 numbers' })).toHaveCount(0);
  await expect(work.locator('.frow', { hasText: 'Receipts' }).locator('.n')).toHaveText('1 / 1');
  // An email of another mailbox cannot go into Contoso's folder.
  await app.locator('.mrow', { hasText: 'Lunch on Friday?' }).dragTo(work.locator('.frow', { hasText: 'Receipts' }));
  await expect(app.locator('.msg', { hasText: 'Lunch on Friday?' })).toHaveCount(1);
});
