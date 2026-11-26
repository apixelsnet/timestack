import { test, expect, nav } from './fixtures';

test('quick add reads plain words and adds the event', async ({ app }) => {
  await app.keyboard.press('n');
  await app.locator('#pin').fill('Coffee with Ana fri 3pm 45m #life');
  await expect(app.locator('.pv')).toContainText('Coffee with Ana');
  await expect(app.locator('.pv')).toContainText('Fri, Nov 27 · 15:00–15:45');
  await expect(app.locator('.pv .pill')).toHaveText('Life');
  await app.keyboard.press('Enter');
  await expect(app.locator('.toast:not([inert])')).toContainText('Added “Coffee with Ana” on Fri, Nov 27');
  await app.locator('.toast:not([inert])').getByRole('button', { name: 'Show' }).click();
  await expect(app.locator('.detail h4')).toHaveText('Coffee with Ana');
});

test('quick add makes tasks and all-day events', async ({ app }) => {
  await app.locator('.nav.add').click();
  await app.locator('#pin').fill('task renew passport tomorrow');
  await expect(app.locator('.pv')).toContainText('Task: renew passport');
  await app.keyboard.press('Enter');
  await app.locator('#pin').waitFor({ state: 'detached' });
  await app.keyboard.press('n');
  await app.locator('#pin').fill('Offsite dec 3 all day');
  await expect(app.locator('.pv')).toContainText('Thu, Dec 3 · all day');
});

test('the command palette finds settings, events and actions', async ({ app }) => {
  await app.keyboard.press('Control+k');
  const q = app.locator('.palette.cmd input');
  await q.fill('space colors');
  await expect(app.locator('.ci')).toHaveCount(1);
  await app.keyboard.press('Enter');
  await expect(app.locator('.sbody h2')).toHaveText('Spaces');
  await app.keyboard.press('Control+k');
  await q.fill('dentist');
  await expect(app.locator('.ci', { hasText: 'Dentist' })).toBeVisible();
  await app.keyboard.press('Escape');
  await app.keyboard.press('Control+k');
  await q.fill('switch to work');
  await app.keyboard.press('Enter');
  await expect(app.locator('.spc', { hasText: 'Work' })).toHaveAttribute('aria-pressed', 'true');
});

test('mail shows the empty state until a mailbox exists', async ({ app }) => {
  await nav(app, 'Mail');
  await expect(app.locator('.v-mail')).toBeVisible();
});
