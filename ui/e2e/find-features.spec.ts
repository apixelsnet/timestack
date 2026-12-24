// Finding features: the keyboard shortcuts, the fuller command palette, What's new, why an
// email is in its stack, first-visit tips and the quick add examples
// (docs/features/03-window-shell.md, 12-command-palette.md, 16-mail-organizing.md, 30-packaging-and-updates.md).
import { readFileSync } from 'node:fs';
import { test, expect, nav, settings } from './fixtures';

test('? and Ctrl+/ show the shortcuts, those of the page first, and lead to Keyboard', async ({ app }) => {
  await app.keyboard.press('?');
  const sheet = app.getByRole('dialog', { name: 'Keyboard shortcuts' });
  await expect(sheet).toBeVisible();
  await expect(sheet.locator('h4').first()).toHaveText('Everywhere');
  await app.keyboard.press('Escape');
  await expect(sheet).toBeHidden();
  await nav(app, 'Mail');
  await app.keyboard.press('Control+/');
  await expect(sheet.locator('h4').first()).toHaveText('Mail');
  await expect(sheet).toContainText('Move to Trash');
  await app.keyboard.press('Control+/');
  await expect(sheet).toBeHidden();
  await app.keyboard.press('?');
  await sheet.getByRole('button', { name: 'Change shortcuts' }).click();
  await expect(app.locator('.sbody h2')).toHaveText('Keyboard');
  // While writing an email: its keys first, and Esc closes the sheet, not the email.
  await nav(app, 'Mail');
  await app.keyboard.press('c');
  await expect(app.locator('#cBody')).toBeVisible();
  await app.keyboard.press('Control+/');
  await expect(sheet.locator('h4').first()).toHaveText('New email');
  await app.keyboard.press('Escape');
  await expect(sheet).toBeHidden();
  await expect(app.locator('#cBody')).toBeVisible();
});

test('the palette finds folders, people, emails and settings, shows shortcuts and lists recent commands first', async ({ app }) => {
  const palette = app.getByRole('dialog', { name: 'Search or run a command' });
  const input = palette.getByRole('combobox');
  await app.keyboard.press('Control+K');
  await expect(palette.getByRole('option', { name: /New event or task/ }).locator('.kbd')).toHaveText('N');
  await input.fill('arch');
  await palette.getByRole('option', { name: /^Archive Mail/ }).click();
  await expect(app.locator('.mlist-h h2')).toHaveText('Archive');
  await app.keyboard.press('Control+K');
  await input.fill('kim');
  await expect(palette.locator('.cg', { hasText: 'People' })).toBeVisible();
  await palette.getByRole('option', { name: /Kim Park/ }).first().click();
  // Not in Contacts yet: a new person with the name and address.
  await expect(app.locator('.cmain').getByLabel('Name', { exact: true })).toHaveValue('Kim Park');
  await app.keyboard.press('Control+K');
  await input.fill('Q4 numbers');
  await palette.locator('.cg', { hasText: 'Emails' }).waitFor();
  await palette.getByRole('option', { name: /^Q4 numbers/ }).click();
  await expect(app.locator('.mread')).toContainText('Q4 numbers');
  await app.keyboard.press('Control+K');
  await input.fill('show tips');
  await palette.getByRole('option', { name: /Show tips/ }).click();
  await expect(app.getByRole('switch', { name: 'Show tips' })).toBeVisible();
  // A command run is first the next time.
  await app.keyboard.press('Control+K');
  await input.fill('month view');
  await input.press('Enter');
  await expect(palette).toBeHidden();
  await app.keyboard.press('Control+K');
  await expect(palette.locator('.cg').first()).toHaveText('Recent');
  await expect(palette.getByRole('option').first()).toContainText('Month view');
});

test('What’s new lists highlights that are in the changelog, each with Show me', async ({ app }) => {
  await app.evaluate(() => { (globalThis as unknown as { __timestack: { version: string } }).__timestack.version = '1.2.0'; });
  await settings(app, 'About');
  await app.getByRole('button', { name: 'What’s new' }).click();
  const box = app.getByRole('dialog', { name: /What’s new in TimeStack 1\.2/ });
  await expect(box).toBeVisible();
  const tabs = box.getByRole('tab');
  const titles = (await tabs.allTextContents()).map((t) => t.trim());
  expect(titles.length).toBeGreaterThanOrEqual(3);
  const log = readFileSync(new URL('../../CHANGELOG.md', import.meta.url), 'utf8');
  const start = log.indexOf('## Unreleased'), unreleased = log.slice(start, log.indexOf('\n## ', start + 5));
  for (const t of titles) expect(unreleased, t).toContain(`- **${t}.**`);
  // The first is picked; the arrow keys move along the list, and the preview follows.
  const panel = box.getByRole('tabpanel');
  await expect(tabs.first()).toHaveAttribute('aria-selected', 'true');
  await expect(panel.getByRole('heading')).toHaveText(titles[0]);
  await tabs.first().focus();
  await app.keyboard.press('ArrowDown');
  await expect(tabs.nth(1)).toBeFocused();
  await expect(panel.getByRole('heading')).toHaveText(titles[1]);
  await app.keyboard.press('End');
  await expect(panel.getByRole('heading')).toHaveText('Keyboard shortcuts and tips');
  await box.getByRole('button', { name: 'Show me: Keyboard shortcuts and tips' }).click();
  await expect(app.getByRole('dialog', { name: 'Keyboard shortcuts' })).toBeVisible();
});

test('Show me leads to the page of the highlight', async ({ app }) => {
  await app.evaluate(() => { (globalThis as unknown as { __timestack: { version: string } }).__timestack.version = '1.2.0'; });
  for (const [title, heading] of [['Tasks have a page', 'Tasks'], ['Contacts in step with your accounts', 'Accounts'], ['Trends in Insights', 'Insights']]) {
    await settings(app, 'About');
    await app.getByRole('button', { name: 'What’s new' }).click();
    await app.getByRole('tab', { name: title }).click();
    await app.getByRole('button', { name: `Show me: ${title}` }).click();
    await expect(app.getByRole('dialog')).toHaveCount(0);
    await expect(app.getByRole('heading', { name: heading, exact: true }).first()).toBeVisible();
  }
});

test('an email in Updates says why, and Move to People moves it and the sender’s next ones, with Undo', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.mlist .msg', { hasText: 'New pull request #12' }).click();
  const why = app.getByRole('note', { name: 'Why is this here?' });
  await expect(why).toContainText('In Updates: sent by an automated sender.');
  await why.getByRole('button', { name: 'Move to People' }).click();
  await expect(app.locator('.toast').last()).toContainText('Moved to People. New email from GitHub goes there too.');
  await expect(why).toBeHidden();
  const rules = () => app.evaluate(() => JSON.parse(localStorage.getItem('timestack-sample-v6') ?? '{}').settings?.mailRules ?? []);
  await expect.poll(rules).toEqual([{ field: 'from', contains: 'noreply@github.com', then: 'stack:people', name: 'GitHub to People' }]);
  await app.locator('.toast').last().getByRole('button', { name: 'Undo' }).click();
  await expect(why).toContainText('In Updates');
  await expect.poll(rules).toEqual([]);
});

test('a tip shows once per page, closes, and Show tips turns them off', async ({ app }) => {
  const tip = app.getByRole('note', { name: 'Tip' });
  await expect(tip).toContainText('Press N to add an event or task');
  await tip.getByRole('button', { name: 'Close the tip' }).click();
  await expect(tip).toHaveCount(0);
  await nav(app, 'Calendar');
  await expect(tip).toContainText('Drag over empty time');
  await settings(app, 'General');
  await app.getByRole('button', { name: 'Show again' }).click();
  await app.getByRole('switch', { name: 'Show tips' }).uncheck();
  await nav(app, 'Today');
  await expect(tip).toHaveCount(0);
});

test('quick add has examples to put in the box', async ({ app }) => {
  await app.keyboard.press('n');
  const box = app.getByRole('dialog', { name: 'Quick add' });
  await box.getByRole('button', { name: 'Examples' }).click();
  await box.getByRole('group', { name: 'Examples' }).getByRole('button', { name: /task call the bank fri/ }).click();
  await expect(box.locator('#pin')).toHaveValue('task call the bank fri #life');
  await expect(box.locator('.pv')).toContainText('Task: call the bank');
});
