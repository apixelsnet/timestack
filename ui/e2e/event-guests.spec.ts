import { test, expect, nav, settings } from './fixtures';
import type { Page } from '@playwright/test';

// Guests on events and when they are free (docs/features/45-guests.md).

async function signIn(app: Page, provider: RegExp) {
  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  await app.getByRole('button', { name: provider }).click();
  await app.getByRole('button', { name: /^Sign in with/ }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Signed in to');
}

test('guests only on a calendar that invites, with free/busy, Find a time and the server sending the invitations', async ({ app }) => {
  await signIn(app, /^Google/);
  await nav(app, 'Calendar');
  await app.getByRole('button', { name: 'New event' }).click();
  await app.locator('#ed-title').fill('Planning');

  // On this PC there is no one to send the invitations.
  await app.locator('#ed-cal').selectOption({ label: 'On this PC' });
  await expect(app.locator('#ed-guests')).toBeDisabled();
  await expect(app.locator('.modal')).toContainText('This calendar cannot send invitations. Use a Google, Outlook or Fastmail calendar.');

  await app.locator('#ed-cal').selectOption({ label: 'ana.sample@gmail.com (ana.sample@gmail.com)' });
  const guests = app.locator('#ed-guests');
  await guests.fill('sam');
  await expect(app.getByRole('listbox', { name: 'People to invite' }).getByRole('option').first()).toContainText('sam@example.com');
  await guests.press('Enter');
  await guests.fill('priya@contoso.com');
  await guests.press('Enter');
  const list = app.getByRole('list', { name: 'Guests' });
  await expect(list.getByRole('listitem')).toHaveCount(2);
  await expect(list.getByRole('listitem').first()).toContainText('Sam Lee');
  await expect(list.getByRole('listitem').first()).toContainText('No answer yet');

  // Sam shares free/busy; Priya does not.
  const fb = app.getByRole('group', { name: 'When guests are free' });
  await expect(fb.getByRole('img', { name: /^Sam Lee: busy/ })).toBeVisible();
  await expect(fb.getByRole('img', { name: 'Priya Shah: not shared' })).toBeVisible();
  await expect(fb).toContainText('Not counted, as they do not share when they are free: Priya Shah.');
  const find = app.getByRole('group', { name: 'Find a time' }).getByRole('button');
  await expect(find).toHaveCount(3);
  const first = (await find.first().textContent()) ?? '';
  await find.first().click();
  await expect(find.filter({ hasText: first }), 'the time picked is the event’s time now').toHaveCount(0);

  // Removing one, then saving: Google emails the invitations, not TimeStack.
  await list.getByRole('button', { name: 'Remove Priya Shah' }).click();
  await expect(list.getByRole('listitem')).toHaveCount(1);
  await app.getByRole('button', { name: 'Create event' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Added “Planning”. Google will email the invitations.');
  const saved = await app.evaluate(() => (JSON.parse(localStorage.getItem('timestack-sample-v6') ?? '{}').items as { title: string; guests?: { address: string }[] }[]).find((i) => i.title === 'Planning'));
  expect(saved?.guests?.map((g) => g.address)).toEqual(['sam@example.com']);
});

test('an Outlook event shows its guests and answers, and the person shows it under Upcoming events', async ({ app }) => {
  await signIn(app, /^Microsoft/);
  await nav(app, 'Calendar');
  await app.locator('button.ev', { hasText: 'Quarterly review (Outlook)' }).click();
  const detail = app.locator('.detail');
  await expect(detail).toContainText('Kim Park Accepted');
  await expect(detail).toContainText('Priya Shah No answer yet');
  await detail.getByRole('button', { name: 'Priya Shah' }).click();
  await expect(app.getByRole('heading', { name: 'Upcoming events' })).toBeVisible();
  await expect(app.locator('.pm', { hasText: 'Quarterly review (Outlook)' })).toBeVisible();
});
