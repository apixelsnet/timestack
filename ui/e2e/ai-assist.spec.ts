import { test, expect, nav } from './fixtures';

/** AI on with Ollama (no key); what is sent is not shown first unless `preview`. */
async function aiOn(app: import('@playwright/test').Page, opts: { suggest?: boolean; preview?: boolean } = {}) {
  await nav(app, 'Settings');
  await app.locator('.snav').getByRole('button', { name: 'AI', exact: true }).click();
  await app.getByLabel('AI features').check();
  await app.getByLabel('AI provider').selectOption('ollama');
  if (!opts.preview) await app.getByLabel('Show what will be sent').uncheck();
  if (opts.suggest) await app.getByLabel('Suggest as I write', { exact: true }).check();
  await app.clock.runFor(1000);
}

test('selected text in an email shows changes; Shorter rewrites it in place', async ({ app }) => {
  await aiOn(app);
  await nav(app, 'Mail');
  await app.getByRole('button', { name: 'New mail' }).click();
  await app.locator('#cBody').click();
  await app.keyboard.type('Friday works for me, I think, if that is fine.');
  await app.keyboard.press('Control+a');
  const bar = app.getByRole('group', { name: 'Change the selected text' });
  await expect(bar).toBeVisible();
  await bar.getByRole('button', { name: 'Shorter' }).click();
  await expect(app.locator('#cBody')).toHaveText('Friday works.');
  await expect(app.locator('.toast:not([inert])')).toContainText('Changed by AI. Ctrl+Z puts it back.');
  await expect(bar).toHaveCount(0);
});

test('reply ideas, a reply that offers free times, and a reply drafted from an instruction', async ({ app }) => {
  await aiOn(app);
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Lunch on Friday?' }).click();
  const row = app.getByRole('group', { name: 'Reply', exact: true });
  await row.getByRole('button', { name: 'Reply ideas' }).click();
  await row.getByRole('button', { name: 'Friday works for me.' }).click();
  await expect(app.locator('#qr')).toHaveValue('Friday works for me.');
  await row.getByRole('button', { name: 'Offer my free times' }).click();
  await expect(app.locator('#cBody')).toContainText('I could do Thursday, November 26, 14:00–15:00');
  await app.getByRole('button', { name: 'Discard' }).click();
  await row.getByRole('button', { name: 'Tell AI what to reply' }).click();
  await row.getByLabel('What to reply').fill('say no politely');
  await row.getByLabel('What to reply').press('Enter');
  await expect(app.locator('#cSubj')).toHaveValue('Re: Lunch on Friday?');
  await expect(app.locator('#cBody')).toContainText("I can't make Friday, but next week works");
});

test('with Suggest as I write, reply ideas and what needs you come without a click, after what is sent was shown once', async ({ app }) => {
  await aiOn(app, { suggest: true, preview: true });
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Lunch on Friday?' }).click();
  const row = app.getByRole('group', { name: 'Reply', exact: true });
  await expect(row.getByRole('button', { name: 'Reply ideas' })).toBeVisible();
  await row.getByRole('button', { name: 'Reply ideas' }).click();
  await app.getByRole('dialog', { name: 'What “Reply ideas” sends' }).getByRole('button', { name: 'Send' }).click();
  await expect(row.getByRole('button', { name: 'What time suits you?' })).toBeVisible();
  // The quick reply box shows once asked for; the first idea waits in gray in it, and Tab puts it in.
  await expect(app.locator('#qr')).toHaveCount(0);
  await row.getByRole('button', { name: 'Quick reply' }).click();
  await expect(app.locator('#qr')).toHaveAttribute('placeholder', 'Friday works for me.');
  await app.locator('#qr').focus();
  await app.keyboard.press('Tab');
  await expect(app.locator('#qr')).toHaveValue('Friday works for me.');
  await app.locator('#qr').fill('');
  // Shown once: the next email gets its ideas on its own.
  await app.locator('.msg').nth(1).click();
  await expect(row.getByRole('button', { name: 'What time suits you?' })).toBeVisible();

  await app.getByRole('button', { name: 'What needs me' }).click();
  await app.getByRole('dialog', { name: 'What “What needs me” sends' }).getByRole('button', { name: 'Send' }).click();
  await expect(app.locator('.msg .pill.need').first()).toContainText('Needs a reply');
  const needs = app.getByRole('button', { name: /need(s)? you$/ });
  await needs.click();
  await expect(needs).toHaveAttribute('aria-pressed', 'true');
  await expect(app.locator('.msg:not(:has(.pill.need))')).toHaveCount(0);
});

test('a question in the search box is answered from your email, with the emails it used', async ({ app }) => {
  await aiOn(app);
  await nav(app, 'Mail');
  await app.getByPlaceholder('Search all mail, or ask a question').fill('When is lunch on Friday?');
  await expect(app.getByRole('button', { name: /Ask AI: When is lunch on Friday\?/ })).toBeVisible();
  await app.getByPlaceholder('Search all mail, or ask a question').press('Enter');
  await expect(app.locator('.askmail')).toContainText('wrote about “Lunch on Friday?”');
  await app.locator('.askmail .aisrc').first().click();
  await expect(app.locator('.mread h2')).toHaveText('Lunch on Friday?');
});

test('quick add hands repeats and places to the AI, and adds what it read', async ({ app }) => {
  await aiOn(app);
  await nav(app, 'Today');
  await app.keyboard.press('n');
  await app.locator('#pin').fill('lunch with Sam every other Friday at Café Luna');
  await expect(app.locator('.pv')).toContainText('AI reads this when you press Enter');
  await app.keyboard.press('Enter');
  await expect(app.locator('.toast:not([inert])')).toContainText('Added “Lunch with Sam” on Fri, Nov 27, repeating.');
  await app.locator('.toast:not([inert])').getByRole('button', { name: 'Show' }).click();
  await expect(app.locator('.detail')).toContainText('Café Luna');
  await expect(app.locator('.detail')).toContainText('Every 2 weeks');
});

test('plan my day suggests times for open tasks; nothing moves until Plan these', async ({ app }) => {
  await aiOn(app);
  await nav(app, 'Today');
  await app.getByRole('button', { name: 'Plan my day' }).click();
  const plan = app.getByRole('region', { name: 'Suggested plan' });
  await expect(plan).toContainText('15:00–15:30');
  await expect(plan).toContainText('Pay rent');
  await plan.getByRole('button', { name: 'Plan these' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Planned 2 tasks into today.');
  await expect(app.locator('.task', { hasText: 'Pay rent' })).toContainText('15:00');
});

test('Prepare sums up an event with the email about it; the weekly review is written on request', async ({ app }) => {
  await aiOn(app);
  await nav(app, 'Calendar');
  await app.locator('button.ev', { hasText: 'Sprint planning' }).first().click();
  await app.locator('.detail').getByRole('button', { name: 'Prepare' }).click();
  await expect(app.locator('.detail .aibox')).toContainText('Sam asked to see the mockups first');
  await expect(app.locator('.detail .aisrc')).toHaveCount(1);
  await nav(app, 'Insights');
  await app.getByRole('button', { name: 'Write it with AI' }).click();
  await expect(app.locator('.aireview')).toContainText('Most of your time went to Work');
});

test('Send AI requests directly skips what is sent from then on, and says where to turn it back on', async ({ app }) => {
  await aiOn(app, { preview: true });
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Lunch on Friday?' }).click();
  const row = app.getByRole('group', { name: 'Reply', exact: true });
  await row.getByRole('button', { name: 'Reply ideas' }).click();
  const sends = app.getByRole('dialog', { name: 'What “Reply ideas” sends' });
  await expect(sends).toContainText('Settings › AI › Show what will be sent');
  await sends.getByLabel('Send AI requests directly from now on').check();
  await sends.getByRole('button', { name: 'Send' }).click();
  await expect(row.getByRole('button', { name: 'Friday works for me.' })).toBeVisible();
  await expect(app.locator('.toast:not([inert])')).toContainText('AI requests now send directly.');
  // Another kind of request goes straight out.
  await app.getByRole('button', { name: 'What needs me' }).click();
  await expect(app.locator('.msg .pill.need').first()).toContainText('Needs a reply');
  await expect(app.getByRole('dialog')).toHaveCount(0);
  await nav(app, 'Settings');
  await app.locator('.snav').getByRole('button', { name: 'AI', exact: true }).click();
  await expect(app.getByLabel('Show what will be sent')).not.toBeChecked();
});
