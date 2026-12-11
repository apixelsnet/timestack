import { test, expect, nav } from './fixtures';

// @mentions in a new email (docs/features/15-mail-writing.md).

const outboxHtml = (app: import('@playwright/test').Page) =>
  app.evaluate(() => (JSON.parse(localStorage.getItem('timestack-sample-v6') ?? '{}').outbox ?? []).map((o: { draft: string }) => JSON.parse(o.draft).html as string));

test('@ and a name mentions someone, adds them to To with Undo, and sends a mailto: link', async ({ app }) => {
  await nav(app, 'Mail');
  await app.getByRole('button', { name: 'New mail' }).click();
  await app.locator('#cSubj').fill('Roadmap');
  await app.locator('#cBody').click();
  await app.keyboard.type('Thanks @pri');
  const people = app.getByRole('listbox', { name: 'People to mention' });
  await expect(people.getByRole('option').first()).toContainText('priya@contoso.com');
  await app.keyboard.press('Enter');
  await expect(people).toHaveCount(0);
  await expect(app.locator('#cBody .mention')).toHaveText('@Priya Shah');
  await expect(app.locator('#cTo')).toHaveValue('Priya Shah <priya@contoso.com>');
  // The first time, the message says what a mention does.
  const toast = app.locator('.toast:not([inert])');
  await expect(toast).toContainText('Added Priya Shah to To. Mentioning someone adds them to To');
  await toast.getByRole('button', { name: 'Undo' }).click();
  await expect(app.locator('#cTo')).toHaveValue('');
  await expect(app.locator('#cBody .mention'), 'Undo leaves the mention').toHaveCount(1);

  // Typing goes on after the chip; someone already in To is not added twice.
  await app.locator('#cBody').press('End');
  await app.keyboard.type('for the notes, @sam');
  await expect(people.getByRole('option').first()).toContainText('sam@example.com');
  await app.keyboard.press('Tab');
  await expect(app.locator('#cTo')).toHaveValue('Sam Lee <sam@example.com>');
  await expect(toast).toContainText('Added Sam Lee to To.');
  await expect(toast).not.toContainText('Mentioning someone');
  await app.keyboard.type('and @sa');
  await expect(people).toBeVisible();
  await app.keyboard.press('Enter');
  await expect(app.locator('#cBody .mention')).toHaveCount(3);
  await expect(app.locator('#cTo')).toHaveValue('Sam Lee <sam@example.com>');

  // Esc closes the list and keeps the text.
  await app.keyboard.type(' @pri');
  await expect(people).toBeVisible();
  await app.keyboard.press('Escape');
  await expect(people).toHaveCount(0);
  await expect(app.locator('#cBody')).toContainText('@pri');

  // Sent, a mention is bold with a mailto: link.
  await app.getByRole('button', { name: 'Send', exact: true }).click();
  await expect.poll(async () => (await outboxHtml(app)).join('')).toContain('<b><a href="mailto:priya@contoso.com">@Priya Shah</a></b>');
  expect((await outboxHtml(app)).join('')).not.toContain('class="mention"');
});
