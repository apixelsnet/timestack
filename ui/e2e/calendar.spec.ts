import { test, expect, nav, settled } from './fixtures';

test('week view shows events, stacks, free time and load', async ({ app }) => {
  await nav(app, 'Calendar');
  await app.locator('.seg button', { hasText: 'Week' }).click();
  await expect(app.locator('.bar h2')).toContainText('November');
  await expect(app.locator('.dh')).toHaveCount(7);
  await expect(app.locator('.stackcard').first()).toContainText('Stack');
  await expect(app.locator('.freeblk').first()).toContainText('Free');
  await app.locator('.stackcard').first().click();
  await expect(app.locator('.collapse-btn')).toBeVisible();
});

test('views switch and move', async ({ app }) => {
  await nav(app, 'Calendar');
  for (const v of ['Day', 'Month', 'Agenda', 'Week']) {
    await app.locator('.bar .seg button', { hasText: v }).click();
    await expect(app.locator('.bar .seg button', { hasText: v })).toHaveAttribute('aria-pressed', 'true');
  }
  await app.locator('.bar .seg button', { hasText: 'Month' }).click();
  await app.getByRole('button', { name: 'Next' }).click();
  await expect(app.locator('.bar h2')).toContainText('December');
  await app.locator('.bar .btn', { hasText: 'Today' }).click();
  await expect(app.locator('.bar h2')).toContainText('November');
});

test('new event from the editor, edit and delete with undo', async ({ app }) => {
  await nav(app, 'Calendar');
  await app.getByRole('button', { name: 'New event' }).click();
  await app.locator('#ed-title').fill('Board meeting');
  await app.locator('#ed-from').selectOption({ label: '15:00' });
  await app.getByRole('button', { name: 'Save' }).click();
  const ev = app.locator('button.ev', { hasText: 'Board meeting' });
  await expect(ev).toContainText('15:00–15:30');
  await ev.click();
  await app.locator('.detail').getByRole('button', { name: 'Edit' }).click();
  await app.locator('#ed-title').fill('Board meeting (moved)');
  await app.getByRole('button', { name: 'Save' }).click();
  await expect(app.locator('.detail h4')).toHaveText('Board meeting (moved)');
  await app.locator('.detail').getByRole('button', { name: 'Delete' }).click();
  await expect(ev).toHaveCount(0);
  await app.locator('.toast:not([inert])').getByRole('button', { name: 'Undo' }).click();
  await expect(app.locator('button.ev', { hasText: 'Board meeting (moved)' })).toBeVisible();
});

test('dragging moves an event by a day and an hour', async ({ app }) => {
  await nav(app, 'Calendar');
  await settled(app);
  const ev = app.locator('button.ev', { hasText: 'Lunch with Sam' });
  const box = await ev.boundingBox();
  if (!box) throw new Error('no box');
  const col = await app.locator('.dcol').first().boundingBox();
  await app.mouse.move(box.x + 20, box.y + 8);
  await app.mouse.down();
  await app.mouse.move(box.x + 20 + (col?.width ?? 150), box.y + 8 + 46, { steps: 6 });
  await app.mouse.up();
  await expect(app.locator('.toast:not([inert])')).toContainText('Moved “Lunch with Sam” to Wed, Nov 25, 13:30');
});

test('type chips, lenses and search filter the calendar', async ({ app }) => {
  await nav(app, 'Calendar');
  await expect(app.locator('button.ev', { hasText: 'Standup' }).first()).toBeVisible();
  await app.locator('.search input').fill('dentist');
  await expect(app.locator('button.ev', { hasText: 'Standup' })).toHaveCount(0);
  await expect(app.locator('button.ev', { hasText: 'Dentist' })).toBeVisible();
  await app.locator('.search input').fill('');
  await app.locator('.lens', { hasText: 'Deep work' }).click();
  await expect(app.locator('button.ev', { hasText: 'Standup' })).toHaveCount(0);
  await app.locator('.lens', { hasText: 'Deep work' }).click();
  await app.locator('.chip', { hasText: 'Tasks' }).click();
  await expect(app.locator('.ad .ev', { hasText: 'Pay rent' })).toHaveCount(0);
});

test('other spaces show as busy inside a space', async ({ app }) => {
  await nav(app, 'Calendar');
  await app.locator('.spc', { hasText: 'Life' }).click();
  await expect(app.locator('.ev.busy').first()).toContainText('Busy');
  await expect(app.locator('button.ev', { hasText: 'Standup' })).toHaveCount(0);
});

test('dragging the bottom edge changes the end', async ({ app }) => {
  await nav(app, 'Calendar');
  await settled(app);
  const ev = app.locator('button.ev', { hasText: 'Lunch with Sam' });
  const box = await ev.boundingBox();
  if (!box) throw new Error('no box');
  await app.mouse.move(box.x + 20, box.y + box.height - 2);
  await app.mouse.down();
  await app.mouse.move(box.x + 20, box.y + box.height - 2 + 46, { steps: 5 });
  await app.mouse.up();
  await expect(app.locator('.toast:not([inert])')).toContainText('“Lunch with Sam” now ends at 14:30');
});
